//! The only part of Tori that changes the disk. It creates folders and moves
//! files into them, one at a time.
//!
//! The order is what makes a crash harmless:
//!
//! 1. The whole run goes in the journal as `pending`, in one commit that is on
//!    the disk before the first move.
//! 2. Files move, with a rename that cannot replace anything.
//! 3. The folders that changed are synced.
//! 4. Only then are those moves marked `done`.
//!
//! Whatever is still `pending` after a crash is settled by [`recover`], which
//! looks at where each file really is.

mod disk;
pub(crate) mod own_files;
#[cfg(test)]
mod sim;

use crate::error::{At, Op, Result};
use crate::events::{Bus, Control, Moved, Problem};
use crate::fail_point;
use crate::journal::{Entry, Item, Journal, MoveId, RunId, Settled, Status};
use crate::model::{Fingerprint, SkipReason};
use crate::platform::{self, Stat};
pub(crate) use disk::Disk;
use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};

/// Moves between two syncs. A crash leaves at most this many to look up.
const BATCH: usize = 256;

/// The calls the executor makes. A trait only so that tests can use a disk that
/// fails on cue and forgets what was not synced.
pub(crate) trait Fs {
    /// Keeps the file that was looked at from being swapped for another.
    type Held;
    fn open_to_check(&self, path: &Path) -> io::Result<(Self::Held, Stat)>;
    fn stat(&self, path: &Path) -> io::Result<Stat>;
    fn create_dir(&self, path: &Path) -> io::Result<()>;
    fn rename_noreplace(&self, src: &Path, dst: &Path) -> io::Result<()>;
    fn sync_dir(&self, dir: &Path) -> io::Result<()>;
    fn has_stable_ids(&self, path: &Path) -> bool;
    /// Another program using the file, as a reason to leave it.
    fn user_of(&self, path: &Path, stat: &Stat) -> Option<SkipReason>;
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Outcome {
    pub moved: u64,
    pub failed: u64,
    pub cancelled: bool,
}

/// Why one file did not move. The run goes on without it.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
enum MoveError {
    #[error("destination exists: {}", dst.display())]
    DestinationExists { dst: PathBuf },
    #[error("no atomic no-replace rename on the volume holding {}", path.display())]
    NoReplaceUnsupported { path: PathBuf },
    #[error("source changed since scan: {}", path.display())]
    SourceChanged { path: PathBuf },
    #[error("left {}: {reason}", path.display())]
    Refused { path: PathBuf, reason: SkipReason },
    #[error("could not {op} {}: {source}", path.display())]
    Io {
        op: Op,
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}

impl MoveError {
    fn io(op: Op, path: &Path, source: io::Error) -> Self {
        MoveError::Io {
            op,
            path: path.into(),
            source,
        }
    }

    fn reason(&self) -> SkipReason {
        match self {
            MoveError::DestinationExists { .. } => SkipReason::NameTaken,
            MoveError::NoReplaceUnsupported { .. } => SkipReason::UnsupportedDrive,
            MoveError::SourceChanged { .. } => SkipReason::Changed,
            MoveError::Refused { reason, .. } => reason.clone(),
            MoveError::Io { source, .. } => platform::explain(source),
        }
    }
}

/// Folders whose lists of names changed and are not yet safe from a power cut.
type Touched = BTreeSet<PathBuf>;

/// Carry out the moves of a run. An error here ends the run: either the journal
/// cannot be written, or the disk could not promise to keep what was done. The
/// moves it leaves `pending` are for [`recover`] to look up.
pub(crate) fn execute<F: Fs>(
    fs: &F,
    journal: &mut Journal,
    run: RunId,
    items: &[Item],
    control: &Control,
    bus: &Bus,
) -> Result<Outcome> {
    let mut outcome = Outcome::default();
    let ids = journal.begin(run, items)?;
    fail_point!("after_journal_begin");
    let rows: Vec<(MoveId, &Item)> = ids.into_iter().zip(items).collect();
    for batch in rows.chunks(BATCH) {
        let mut results = Vec::with_capacity(batch.len());
        let mut touched = Touched::new();
        for (id, item) in batch {
            if !control.proceed() {
                outcome.cancelled = true;
                break;
            }
            fail_point!("before_move");
            let result = move_one(fs, item, &mut touched);
            fail_point!("after_move");
            results.push(report(*id, item, result, &mut outcome, bus));
        }
        sync_all(fs, &touched)?;
        fail_point!("after_sync");
        journal.settle(&results)?;
        fail_point!("after_settle");
        if outcome.cancelled {
            journal.clear_pending(run)?;
            break;
        }
    }
    Ok(outcome)
}

fn report(
    id: MoveId,
    item: &Item,
    result: std::result::Result<(), MoveError>,
    outcome: &mut Outcome,
    bus: &Bus,
) -> Settled {
    let name = platform_name(&item.src);
    let (from, to) = (item.from.clone(), item.to.clone());
    match result {
        Ok(()) => {
            outcome.moved += 1;
            tracing::trace!(id = id.0, "moved");
            bus.moved(Moved {
                name,
                from,
                to,
                kind: item.kind,
                reason: item.reason.clone(),
                is_dir: item.is_dir,
            });
            Settled::new(id, Status::Done, None)
        }
        Err(e) => {
            let reason = e.reason();
            outcome.failed += 1;
            tracing::debug!(id = id.0, reason = reason.code(), "not moved");
            bus.problem(Problem {
                name,
                from,
                to,
                reason: reason.clone(),
            });
            Settled::new(id, Status::Failed, Some(reason))
        }
    }
}

fn platform_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

fn move_one<F: Fs>(
    fs: &F,
    item: &Item,
    touched: &mut Touched,
) -> std::result::Result<(), MoveError> {
    let refused = |reason| MoveError::Refused {
        path: item.src.clone(),
        reason,
    };
    // Held until the move is over, so what was checked is what moves.
    let (_held, now) = fs
        .open_to_check(&item.src)
        .map_err(|e| MoveError::io(Op::Look, &item.src, e))?;
    let same_drive = item.dev.is_none_or(|dev| dev == now.dev);
    if now.is_dir() != item.is_dir || !same_drive || !same_file(fs, &item.src, &item.fp, &now) {
        return Err(MoveError::SourceChanged {
            path: item.src.clone(),
        });
    }
    if now.cloud_only {
        return Err(refused(SkipReason::CloudOnly));
    }
    if let Some(reason) = fs.user_of(&item.src, &now) {
        return Err(refused(reason));
    }
    let folder = item.dst.parent().unwrap_or(&item.base);
    make_folder(fs, &item.base, folder, touched)?;
    if let Err(e) = fs.rename_noreplace(&item.src, &item.dst) {
        // On a network drive the move can happen and the answer get lost.
        let happened = fs.stat(&item.src).is_err() && is_at(fs, item, &item.dst);
        if !happened {
            return Err(match e.kind() {
                io::ErrorKind::AlreadyExists => MoveError::DestinationExists {
                    dst: item.dst.clone(),
                },
                io::ErrorKind::Unsupported => MoveError::NoReplaceUnsupported {
                    path: item.src.clone(),
                },
                _ => MoveError::io(Op::Move, &item.src, e),
            });
        }
    }
    touch(touched, item);
    Ok(())
}

fn touch(touched: &mut Touched, item: &Item) {
    for dir in [item.src.parent(), item.dst.parent()].into_iter().flatten() {
        if !touched.contains(dir) {
            touched.insert(dir.into());
        }
    }
}

/// Create `dir`, one level at a time below `base`. Refuses to go through a
/// link, which could lead outside the folders the user chose.
fn make_folder<F: Fs>(
    fs: &F,
    base: &Path,
    dir: &Path,
    touched: &mut Touched,
) -> std::result::Result<(), MoveError> {
    let blocked = |path: &Path| MoveError::Refused {
        path: path.into(),
        reason: SkipReason::BlockedDestination,
    };
    let below = dir.strip_prefix(base).map_err(|_outside| blocked(dir))?;
    let found = fs
        .stat(base)
        .map_err(|e| MoveError::io(Op::Look, base, e))?;
    if !found.is_dir() {
        return Err(blocked(base));
    }
    let mut at = base.to_path_buf();
    for part in below {
        let parent = at.clone();
        at.push(part);
        match fs.create_dir(&at) {
            Ok(()) => {
                touched.insert(parent);
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                if !fs.stat(&at).is_ok_and(|s| s.is_dir()) {
                    return Err(blocked(&at));
                }
            }
            Err(e) => return Err(MoveError::io(Op::Create, &at, e)),
        }
    }
    Ok(())
}

/// Never retried: after a failed sync the system may report success for data it
/// has already dropped.
fn sync_all<F: Fs>(fs: &F, touched: &Touched) -> Result<()> {
    for dir in touched {
        match fs.sync_dir(dir) {
            // The folder went away or cannot be opened, so nothing was tried.
            // Recovery and undo both look at where files really are.
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::PermissionDenied
                ) =>
            {
                tracing::warn!(kind = ?e.kind(), "could not open a folder to sync it");
            }
            other => other.at(Op::Save, dir)?,
        }
    }
    Ok(())
}

/// Settle moves that were written down when Tori last stopped without warning.
pub(crate) fn recover<F: Fs>(fs: &F, journal: &mut Journal) -> Result<usize> {
    let mut touched = Touched::new();
    let mut results = Vec::new();
    for Entry { id, item, .. } in journal.pending()? {
        results.push(if is_at(fs, &item, &item.dst) {
            touch(&mut touched, &item);
            Settled::new(id, Status::Done, None)
        } else if is_at(fs, &item, &item.src) {
            Settled::new(id, Status::Cleared, None)
        } else {
            Settled::new(id, Status::Failed, Some(SkipReason::Missing))
        });
    }
    sync_all(fs, &touched)?;
    fail_point!("before_recovery_settles");
    journal.settle(&results)?;
    journal.interrupted_runs()?;
    if !results.is_empty() {
        tracing::info!(count = results.len(), "settled moves after a sudden stop");
    }
    Ok(results.len())
}

/// Whether the file a move describes is at `path`.
pub(crate) fn is_at<F: Fs>(fs: &F, item: &Item, path: &Path) -> bool {
    fs.stat(path)
        .is_ok_and(|now| now.is_dir() == item.is_dir && same_file(fs, path, &item.fp, &now))
}

/// Whether `now` is still the thing `was` described.
///
/// File IDs on FAT and exFAT are made up by the OS and change when the drive is
/// reconnected, and times there are only good to two seconds, so on those
/// drives size and time have to do.
fn same_file<F: Fs>(fs: &F, path: &Path, was: &Fingerprint, now: &Stat) -> bool {
    if now.is_dir() {
        // Its own contents may have changed since; it is still the same folder.
        return now.fp.id == was.id;
    }
    if now.fp == *was {
        return true;
    }
    now.fp.size == was.size
        && now.fp.mtime_ns.abs_diff(was.mtime_ns) <= 2_000_000_000
        && !fs.has_stable_ids(path)
}
