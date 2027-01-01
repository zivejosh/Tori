//! The executor on a disk that is worse than any real one: it can fail at any
//! call, and a power cut takes back everything that was not synced.

use super::{Fs, execute, recover, same_file};
use crate::events::{Bus, Control};
use crate::journal::{Item, Journal, RunId};
use crate::model::{Fingerprint, Kind, Reason, SkipReason};
use crate::platform::Stat;
use crate::undo::{self, UndoScope};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};
use tori_sys::What;

/// What is at a path: a folder, or a file with an ID that stands for its contents.
type Tree = BTreeMap<PathBuf, Option<u128>>;

#[derive(Clone)]
enum Change {
    Folder(PathBuf),
    Move(PathBuf, PathBuf),
}

impl Change {
    /// The folders that must be synced before it is safe.
    fn needs(&self) -> BTreeSet<PathBuf> {
        let paths = match self {
            Change::Folder(path) => vec![path],
            Change::Move(src, dst) => vec![src, dst],
        };
        paths.iter().map(|p| p.parent().unwrap().into()).collect()
    }

    fn apply(&self, tree: &mut Tree) {
        match self {
            Change::Folder(path) => {
                tree.insert(path.clone(), None);
            }
            Change::Move(src, dst) => {
                let file = tree.remove(src).unwrap();
                tree.insert(dst.clone(), file);
            }
        }
    }
}

#[derive(Default)]
struct SimFs {
    /// What a power cut leaves.
    safe: RefCell<Tree>,
    now: RefCell<Tree>,
    /// Changes since, each with the folders it still needs synced.
    unsafe_changes: RefCell<Vec<(Change, BTreeSet<PathBuf>)>>,
    calls: Cell<u32>,
    /// Which call fails, and how.
    fail: Cell<Option<(u32, io::ErrorKind)>>,
    /// The failing rename happens anyway, as it can on a network drive.
    lies: Cell<bool>,
    /// File IDs change when the drive is reconnected, as on FAT.
    loose_ids: Cell<bool>,
}

impl SimFs {
    fn new(files: &[&str]) -> Self {
        let mut tree = Tree::from([("/r".into(), None)]);
        for (id, name) in (1..).zip(files) {
            tree.insert(Path::new("/r").join(name), Some(id));
        }
        SimFs {
            safe: RefCell::new(tree.clone()),
            now: RefCell::new(tree),
            ..SimFs::default()
        }
    }

    fn call(&self) -> io::Result<()> {
        self.calls.set(self.calls.get() + 1);
        match self.fail.get() {
            Some((at, kind)) if at == self.calls.get() => Err(kind.into()),
            _ => Ok(()),
        }
    }

    fn change(&self, change: Change) {
        change.apply(&mut self.now.borrow_mut());
        let needs = change.needs();
        self.unsafe_changes.borrow_mut().push((change, needs));
    }

    fn cut_the_power(&self) {
        self.unsafe_changes.borrow_mut().clear();
        *self.now.borrow_mut() = self.safe.borrow().clone();
        self.fail.set(None);
    }

    fn files(&self) -> BTreeMap<PathBuf, u128> {
        let now = self.now.borrow();
        now.iter()
            .filter_map(|(p, f)| Some((p.clone(), (*f)?)))
            .collect()
    }

    fn contents(&self) -> Vec<u128> {
        let mut all: Vec<_> = self.files().into_values().collect();
        all.sort_unstable();
        all
    }
}

impl Fs for SimFs {
    type Held = ();

    fn open_to_check(&self, path: &Path) -> io::Result<((), Stat)> {
        self.stat(path).map(|s| ((), s))
    }

    fn stat(&self, path: &Path) -> io::Result<Stat> {
        self.call()?;
        let now = self.now.borrow();
        let file = now.get(path).ok_or(io::ErrorKind::NotFound)?;
        Ok(Stat {
            what: if file.is_some() {
                What::File
            } else {
                What::Dir
            },
            fp: fingerprint(file.unwrap_or(0)),
            added_ns: 0,
            dev: 7,
            hidden: false,
            cloud_only: false,
        })
    }

    fn create_dir(&self, path: &Path) -> io::Result<()> {
        self.call()?;
        if self.now.borrow().contains_key(path) {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        self.change(Change::Folder(path.into()));
        Ok(())
    }

    fn rename_noreplace(&self, src: &Path, dst: &Path) -> io::Result<()> {
        let answer = self.call();
        if answer.is_err() && !self.lies.get() {
            return answer;
        }
        if self.now.borrow().contains_key(dst) {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        self.change(Change::Move(src.into(), dst.into()));
        answer
    }

    fn sync_dir(&self, dir: &Path) -> io::Result<()> {
        self.call()?;
        let mut safe = self.safe.borrow_mut();
        self.unsafe_changes
            .borrow_mut()
            .retain_mut(|(change, needs)| {
                needs.remove(dir);
                if needs.is_empty() {
                    change.apply(&mut safe);
                }
                !needs.is_empty()
            });
        Ok(())
    }

    fn has_stable_ids(&self, _path: &Path) -> bool {
        !self.loose_ids.get()
    }

    fn user_of(&self, _path: &Path, _stat: &Stat) -> Option<SkipReason> {
        None
    }
}

fn fingerprint(id: u128) -> Fingerprint {
    Fingerprint {
        size: 1,
        mtime_ns: 1,
        id,
    }
}

const FILES: [&str; 4] = ["a.pdf", "b.jpg", "c.pdf", "d.zip"];
const PLACES: [&str; 4] = ["Documents", "Images/2026", "Documents", "Other"];

fn items() -> Vec<Item> {
    (1..)
        .zip(FILES.into_iter().zip(PLACES))
        .map(|(id, (name, to))| Item {
            src: Path::new("/r").join(name),
            dst: Path::new("/r").join(to).join(name),
            base: "/r".into(),
            is_dir: false,
            fp: fingerprint(id),
            dev: Some(7),
            kind: Kind::Document,
            reason: Reason::CatchAll,
            from: "r".into(),
            to: to.into(),
            undoes: None,
        })
        .collect()
}

struct Bench {
    fs: SimFs,
    journal: Journal,
    run: RunId,
    _dir: tempfile::TempDir,
}

fn bench() -> Bench {
    let dir = tempfile::tempdir().unwrap();
    let journal = Journal::open(&dir.path().join("history.db")).unwrap();
    let run = journal.start_run("x", None).unwrap();
    Bench {
        fs: SimFs::new(&FILES),
        journal,
        run,
        _dir: dir,
    }
}

impl Bench {
    fn go(&mut self, items: &[Item], run: RunId) -> crate::Result<super::Outcome> {
        let (control, bus) = (Control::default(), Bus::default());
        execute(&self.fs, &mut self.journal, run, items, &control, &bus)
    }

    /// Settle what is left, undo everything, and expect the disk as it began.
    fn put_right(&mut self, case: &str) {
        self.fs.fail.set(None);
        recover(&self.fs, &mut self.journal).unwrap();
        assert!(self.journal.pending().unwrap().is_empty(), "{case}");
        assert_eq!(self.fs.contents(), [1, 2, 3, 4], "{case}: a file was lost");
        let back = undo::items(&self.fs, &self.journal, self.run, &UndoScope::All).unwrap();
        let undo = self.journal.start_run("x", Some(self.run)).unwrap();
        assert_eq!(self.go(&back, undo).unwrap().failed, 0, "{case}");
        // What undo leaves must survive a power cut as well.
        self.fs.cut_the_power();
        assert_eq!(self.fs.files(), SimFs::new(&FILES).files(), "{case}");
    }
}

fn calls_in_a_run() -> u32 {
    let mut b = bench();
    let run = b.run;
    assert_eq!(b.go(&items(), run).unwrap().moved, 4);
    b.fs.calls.get()
}

#[test]
fn any_call_can_fail_and_nothing_is_lost() {
    let kinds = [
        io::ErrorKind::PermissionDenied,
        io::ErrorKind::StorageFull,
        io::ErrorKind::CrossesDevices,
        io::ErrorKind::ResourceBusy,
        io::ErrorKind::Unsupported,
        io::ErrorKind::Other,
    ];
    for kind in kinds {
        for at in 1..=calls_in_a_run() {
            for lies in [false, true] {
                let case = format!("{kind:?} at call {at}, lies: {lies}");
                let mut b = bench();
                b.fs.fail.set(Some((at, kind)));
                b.fs.lies.set(lies);
                let run = b.run;
                // An error ends the run; anything else is reported file by file.
                if let Ok(outcome) = b.go(&items(), run) {
                    assert_eq!(outcome.moved + outcome.failed, 4, "{case}");
                }
                b.put_right(&case);
            }
        }
    }
}

#[test]
fn a_power_cut_at_any_call_loses_nothing() {
    for at in 1..=calls_in_a_run() {
        let case = format!("power cut at call {at}");
        let mut b = bench();
        // The process dies here: a panic is as sudden as this test can be.
        b.fs.fail.set(Some((at, io::ErrorKind::Other)));
        let run = b.run;
        let ended = b.go(&items(), run);
        b.fs.cut_the_power();
        if ended.is_ok() {
            // It ran on after the failed call, so everything it says it did
            // must have been synced.
            let done = b.journal.undoable(run).unwrap();
            for e in &done {
                assert!(b.fs.files().contains_key(&e.item.dst), "{case}");
            }
        }
        b.put_right(&case);
    }
}

#[test]
fn what_the_journal_calls_done_survives_a_power_cut() {
    let mut b = bench();
    let run = b.run;
    b.go(&items(), run).unwrap();
    let before = b.fs.files();
    b.fs.cut_the_power();
    assert_eq!(b.fs.files(), before);
    b.put_right("after a finished run");
}

#[test]
fn a_failed_sync_ends_the_run_and_is_not_retried() {
    let mut b = bench();
    let run = b.run;
    let total = calls_in_a_run();
    // The syncs are the last calls of a run: /r and three folders in it, plus
    // the one that holds "2026".
    b.fs.fail.set(Some((total - 4, io::ErrorKind::Other)));
    assert!(matches!(
        b.go(&items(), run),
        Err(crate::Error::Io {
            op: crate::Op::Save,
            ..
        })
    ));
    assert_eq!(
        b.fs.calls.get(),
        total - 4,
        "it went on after a failed sync"
    );
    assert_eq!(b.journal.pending().unwrap().len(), 4);
    b.put_right("after a failed sync");
}

#[test]
fn a_full_history_disk_stops_the_run_before_anything_moves() {
    let mut b = bench();
    b.journal.limit_size(0).unwrap();
    let run = b.run;
    let many: Vec<Item> = items().into_iter().cycle().take(4000).collect();
    assert!(matches!(b.go(&many, run), Err(crate::Error::Journal(_))));
    assert_eq!(b.fs.calls.get(), 0, "the disk was used");
}

#[test]
fn a_file_on_another_drive_than_before_is_not_the_same_file() {
    let mut b = bench();
    let run = b.run;
    let mut moved_drive = items();
    moved_drive[0].dev = Some(8);
    let outcome = b.go(&moved_drive, run).unwrap();
    assert_eq!((outcome.moved, outcome.failed), (3, 1));
}

/// The run, and why each file that stayed did.
fn problems(b: &mut Bench, items: &[Item]) -> (u64, Vec<SkipReason>) {
    let run = b.run;
    let moved = b.go(items, run).unwrap().moved;
    let why = b.journal.skip_counts(run).unwrap();
    (moved, why.into_iter().map(|(reason, _)| reason).collect())
}

#[test]
fn a_second_name_for_the_same_file_is_not_taken_for_a_move() {
    let mut b = bench();
    // A hard link: the same file is already where this one should go.
    let there = Path::new("/r/Documents");
    let mut now = b.fs.now.borrow().clone();
    now.insert(there.into(), None);
    now.insert(there.join("a.pdf"), Some(1));
    b.fs.now.replace(now);
    assert_eq!(problems(&mut b, &items()), (3, vec![SkipReason::NameTaken]));
}

#[test]
fn a_folder_that_cannot_be_made_is_explained() {
    let mut b = bench();
    // Calls: look at the file, look at the base, make the folder.
    b.fs.fail.set(Some((3, io::ErrorKind::PermissionDenied)));
    assert_eq!(problems(&mut b, &items()), (3, vec![SkipReason::NoAccess]));
}

#[test]
fn a_folder_that_went_away_does_not_stop_the_run_at_its_sync() {
    let mut b = bench();
    b.fs.fail
        .set(Some((calls_in_a_run(), io::ErrorKind::NotFound)));
    assert_eq!(problems(&mut b, &items()), (4, vec![]));
}

#[test]
fn recovery_does_not_mistake_another_file_for_the_one_it_moved() {
    let mut b = bench();
    let item = &items()[..1];
    b.journal.begin(b.run, item).unwrap();
    // It died before the move, and something else has the new name.
    b.fs.now.borrow_mut().insert(item[0].dst.clone(), Some(99));
    assert_eq!(recover(&b.fs, &mut b.journal).unwrap(), 1);
    assert!(b.journal.undoable(b.run).unwrap().is_empty());
}

#[test]
fn undo_builds_on_the_folder_that_is_still_there() {
    let mut b = bench();
    let run = b.run;
    // From one chosen folder to another, which is not above the first.
    let mut item = items().remove(0);
    b.fs.now.borrow_mut().insert("/r/out".into(), None);
    item.base = "/r/out".into();
    item.dst = "/r/out/Documents/a.pdf".into();
    b.go(&[item], run).unwrap();
    let back = undo::items(&b.fs, &b.journal, run, &UndoScope::All).unwrap();
    assert_eq!(back[0].base, Path::new("/r"));
    assert_eq!(b.go(&back, run).unwrap().moved, 1);
}

#[test]
fn a_file_is_known_by_its_id_or_by_size_and_time_where_ids_change() {
    let fs = SimFs::new(&["a.pdf"]);
    let path = Path::new("/r/a.pdf");
    let now = fs.stat(path).unwrap();
    let was = |size, mtime_ns, id| Fingerprint { size, mtime_ns, id };
    // The fingerprint, and whether it matches where IDs last and where not.
    let cases = [
        (was(1, 1, 1), true, true),
        (was(1, 1, 5), false, true),
        (was(1, 2_000_000_001, 5), false, true),
        (was(1, 2_000_000_002, 5), false, false),
        (was(2, 1, 5), false, false),
        (was(2, 1, 1), false, false),
    ];
    for (was, stable, loose) in cases {
        fs.loose_ids.set(false);
        assert_eq!(same_file(&fs, path, &was, &now), stable, "{was:?}");
        fs.loose_ids.set(true);
        assert_eq!(same_file(&fs, path, &was, &now), loose, "{was:?}");
    }
}

#[test]
fn a_cancelled_run_leaves_nothing_pending() {
    let mut b = bench();
    let (control, bus) = (Control::default(), Bus::default());
    control.cancel();
    let outcome = execute(&b.fs, &mut b.journal, b.run, &items(), &control, &bus).unwrap();
    assert!(outcome.cancelled);
    assert!(b.journal.pending().unwrap().is_empty());
}
