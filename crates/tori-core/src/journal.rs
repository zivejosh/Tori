//! Tori's own database: every move, written down before it happens.

use crate::error::{Error, Result};
use crate::model::{Fingerprint, Kind, Reason, SkipReason};
use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub(crate) struct Journal {
    db: Connection,
}

macro_rules! id {
    ($(#[$about:meta])* $name:ident) => {
        $(#[$about])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        #[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, type = "number"))]
        pub struct $name(pub i64);

        impl rusqlite::types::FromSql for $name {
            fn column_result(
                value: rusqlite::types::ValueRef<'_>,
            ) -> rusqlite::types::FromSqlResult<Self> {
                i64::column_result(value).map($name)
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                self.0.fmt(f)
            }
        }
    };
}
id!(
    /// One run, or one undo of a run.
    RunId
);
id!(
    /// One move in the journal.
    MoveId
);

/// A move on its way into the journal.
#[derive(Debug, Clone)]
pub(crate) struct Item {
    pub(crate) src: PathBuf,
    pub(crate) dst: PathBuf,
    pub(crate) base: PathBuf,
    pub(crate) is_dir: bool,
    pub(crate) fp: Fingerprint,
    /// The drive it was scanned on. Not stored: the number changes between boots.
    pub(crate) dev: Option<u64>,
    pub(crate) kind: Kind,
    pub(crate) reason: Reason,
    pub(crate) from: String,
    pub(crate) to: String,
    /// The earlier move this one reverses.
    pub(crate) undoes: Option<MoveId>,
}

/// A move read back from the journal.
#[derive(Debug, Clone)]
pub(crate) struct Entry {
    pub(crate) id: MoveId,
    pub(crate) item: Item,
    pub(crate) status: Status,
    pub(crate) problem: Option<SkipReason>,
}

/// How a move went.
#[derive(Debug)]
pub(crate) struct Settled {
    id: MoveId,
    status: Status,
    problem: Option<SkipReason>,
}

impl Settled {
    pub(crate) fn new(id: MoveId, status: Status, problem: Option<SkipReason>) -> Self {
        Settled {
            id,
            status,
            problem,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Status {
    /// Written down, outcome not yet known.
    Pending,
    Done,
    /// Did not happen; the file is where it was.
    Failed,
    /// Written down but never tried.
    Cleared,
    /// Done, and later moved back.
    Undone,
}

impl Status {
    fn as_str(self) -> &'static str {
        match self {
            Status::Pending => "pending",
            Status::Done => "done",
            Status::Failed => "failed",
            Status::Cleared => "cleared",
            Status::Undone => "undone",
        }
    }

    fn parse(text: &str) -> Option<Status> {
        Some(match text {
            "pending" => Status::Pending,
            "done" => Status::Done,
            "failed" => Status::Failed,
            "cleared" => Status::Cleared,
            "undone" => Status::Undone,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum RunState {
    Running,
    Finished,
    Cancelled,
    /// Tori stopped without warning, or an error ended the run.
    Interrupted,
}

impl RunState {
    pub fn as_str(self) -> &'static str {
        match self {
            RunState::Running => "running",
            RunState::Finished => "finished",
            RunState::Cancelled => "cancelled",
            RunState::Interrupted => "interrupted",
        }
    }

    fn parse(text: &str) -> Option<RunState> {
        Some(match text {
            "running" => RunState::Running,
            "finished" => RunState::Finished,
            "cancelled" => RunState::Cancelled,
            "interrupted" => RunState::Interrupted,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Run {
    pub id: RunId,
    pub preset: String,
    /// Seconds since 1970.
    pub started_at: i64,
    pub state: RunState,
    pub undoes: Option<RunId>,
    pub moved: u64,
    pub undone: u64,
    pub failed: u64,
}

/// Goes up by one with every change to the tables, each with a step in
/// [`Journal::prepare`]. Version 0 is from before there was a number.
const VERSION: i64 = 1;

const SCHEMA: &str = "
CREATE TABLE runs (
  id INTEGER PRIMARY KEY,
  preset TEXT NOT NULL,
  started_at INTEGER NOT NULL,
  state TEXT NOT NULL,
  undoes INTEGER REFERENCES runs(id)
);
-- Paths are the system's own bytes, which are not always text; see path_bytes.
CREATE TABLE moves (
  id INTEGER PRIMARY KEY,
  run INTEGER NOT NULL REFERENCES runs(id),
  src BLOB NOT NULL,
  dst BLOB NOT NULL,
  base BLOB NOT NULL,
  is_dir INTEGER NOT NULL,
  size INTEGER NOT NULL,
  mtime_ns INTEGER NOT NULL,
  file_id BLOB NOT NULL, -- 16 bytes, most significant first
  kind TEXT NOT NULL,
  reason TEXT NOT NULL,
  from_label TEXT NOT NULL,
  to_label TEXT NOT NULL,
  undoes INTEGER REFERENCES moves(id),
  status TEXT NOT NULL,
  problem TEXT
);
CREATE INDEX moves_by_run ON moves(run, status);
CREATE INDEX moves_pending ON moves(status) WHERE status = 'pending';
CREATE TABLE skips (
  run INTEGER NOT NULL REFERENCES runs(id),
  path BLOB NOT NULL,
  reason TEXT NOT NULL
);
CREATE INDEX skips_by_run ON skips(run);
CREATE TABLE settings (name TEXT PRIMARY KEY, value TEXT NOT NULL);
";

impl Journal {
    pub(crate) fn open(path: &Path) -> Result<Self> {
        let mut db = Connection::open(path)?;
        db.busy_timeout(std::time::Duration::from_secs(5))?;
        db.pragma_update(None, "journal_mode", "WAL")?;
        // A commit must be on the disk before the moves it describes.
        db.pragma_update(None, "synchronous", "FULL")?;
        db.pragma_update(None, "foreign_keys", "ON")?;
        Self::prepare(&mut db)?;
        Ok(Journal { db })
    }

    /// Create the tables, or bring them up to date, all at once or not at all.
    fn prepare(db: &mut Connection) -> Result<()> {
        // Immediate, so that two Toris starting together take turns.
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let version: i64 = tx.pragma_query_value(None, "user_version", |r| r.get(0))?;
        match version {
            VERSION => return Ok(()),
            0 => {
                if tx.table_exists(None, "moves")? {
                    paths_become_bytes(&tx)?;
                } else {
                    tx.execute_batch(SCHEMA)?;
                }
            }
            _ => return Err(Error::NewerHistory),
        }
        tx.pragma_update(None, "user_version", VERSION)?;
        tx.commit()?;
        Ok(())
    }

    /// Stand in for a full disk.
    #[cfg(test)]
    pub(crate) fn limit_size(&self, extra_pages: i64) -> rusqlite::Result<()> {
        let pages: i64 = self
            .db
            .pragma_query_value(None, "page_count", |r| r.get(0))?;
        self.db.query_row(
            &format!("PRAGMA max_page_count = {}", pages + extra_pages),
            [],
            |_| Ok(()),
        )
    }

    pub(crate) fn start_run(&self, preset: &str, undoes: Option<RunId>) -> rusqlite::Result<RunId> {
        self.db.execute(
            "INSERT INTO runs (preset, started_at, state, undoes) VALUES (?1, ?2, 'running', ?3)",
            params![
                preset,
                jiff::Timestamp::now().as_second(),
                undoes.map(|u| u.0)
            ],
        )?;
        Ok(RunId(self.db.last_insert_rowid()))
    }

    pub(crate) fn end_run(&self, run: RunId, state: RunState) -> rusqlite::Result<()> {
        self.db.execute(
            "UPDATE runs SET state = ?2 WHERE id = ?1",
            params![run.0, state.as_str()],
        )?;
        Ok(())
    }

    pub(crate) fn record_skips<'a>(
        &mut self,
        run: RunId,
        skips: impl Iterator<Item = (&'a Path, &'a SkipReason)>,
    ) -> rusqlite::Result<()> {
        let tx = self.db.transaction()?;
        {
            let mut insert = tx.prepare_cached("INSERT INTO skips VALUES (?1, ?2, ?3)")?;
            for (path, reason) in skips {
                insert.execute(params![run.0, path_bytes(path), json(reason)?])?;
            }
        }
        tx.commit()
    }

    /// Write down every move of a run in one commit. When this returns they are
    /// on the disk.
    pub(crate) fn begin(&mut self, run: RunId, items: &[Item]) -> rusqlite::Result<Vec<MoveId>> {
        let tx = self.db.transaction()?;
        let mut ids = Vec::with_capacity(items.len());
        {
            let mut insert = tx.prepare_cached(
                "INSERT INTO moves (run, src, dst, base, is_dir, size, mtime_ns, file_id, kind,
                   reason, from_label, to_label, undoes, status)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, 'pending')",
            )?;
            for i in items {
                insert.execute(params![
                    run.0,
                    path_bytes(&i.src),
                    path_bytes(&i.dst),
                    path_bytes(&i.base),
                    i.is_dir,
                    i.fp.size.cast_signed(),
                    i.fp.mtime_ns,
                    i.fp.id.to_be_bytes(),
                    json(&i.kind)?,
                    json(&i.reason)?,
                    i.from,
                    i.to,
                    i.undoes.map(|u| u.0),
                ])?;
                ids.push(MoveId(tx.last_insert_rowid()));
            }
        }
        tx.commit()?;
        Ok(ids)
    }

    /// Record how a batch went. A finished undo also marks the move it reversed.
    pub(crate) fn settle(&mut self, results: &[Settled]) -> rusqlite::Result<()> {
        let tx = self.db.transaction()?;
        {
            let mut update =
                tx.prepare_cached("UPDATE moves SET status = ?2, problem = ?3 WHERE id = ?1")?;
            let mut reversed = tx.prepare_cached(
                "UPDATE moves SET status = 'undone'
                 WHERE id = (SELECT undoes FROM moves WHERE id = ?1)",
            )?;
            for Settled {
                id,
                status,
                problem,
            } in results
            {
                update.execute(params![
                    id.0,
                    status.as_str(),
                    problem.as_ref().map(json).transpose()?
                ])?;
                if *status == Status::Done {
                    reversed.execute([id.0])?;
                }
            }
        }
        tx.commit()
    }

    /// The rest of a cancelled run was never tried.
    pub(crate) fn clear_pending(&self, run: RunId) -> rusqlite::Result<()> {
        self.db.execute(
            "UPDATE moves SET status = 'cleared' WHERE run = ?1 AND status = 'pending'",
            [run.0],
        )?;
        Ok(())
    }

    /// Mark a move as undone without a new move: the file is already back.
    pub(crate) fn mark_undone(&self, id: MoveId) -> rusqlite::Result<()> {
        self.db
            .execute("UPDATE moves SET status = 'undone' WHERE id = ?1", [id.0])?;
        Ok(())
    }

    pub(crate) fn pending(&self) -> rusqlite::Result<Vec<Entry>> {
        self.entries("status = 'pending' ORDER BY id", params![])
    }

    pub(crate) fn interrupted_runs(&self) -> rusqlite::Result<usize> {
        self.db.execute(
            "UPDATE runs SET state = 'interrupted' WHERE state = 'running'",
            [],
        )
    }

    /// Moves of a run that can be undone, newest first.
    pub(crate) fn undoable(&self, run: RunId) -> rusqlite::Result<Vec<Entry>> {
        self.entries("run = ?1 AND status = 'done' ORDER BY id DESC", [run.0])
    }

    pub(crate) fn page(&self, run: RunId, offset: u32, limit: u32) -> rusqlite::Result<Vec<Entry>> {
        self.entries(
            "run = ?1 AND status IN ('done', 'undone', 'failed') ORDER BY id LIMIT ?3 OFFSET ?2",
            params![run.0, offset, limit],
        )
    }

    fn entries(&self, filter: &str, args: impl rusqlite::Params) -> rusqlite::Result<Vec<Entry>> {
        let mut query = self
            .db
            .prepare_cached(&format!("SELECT {ENTRY_COLUMNS} FROM moves WHERE {filter}"))?;
        query.query_map(args, entry)?.collect()
    }

    /// Destination folders of a run and how many files are still in each.
    pub(crate) fn folders(&self, run: RunId) -> rusqlite::Result<Vec<(String, u64)>> {
        let mut query = self.db.prepare_cached(
            "SELECT to_label, count(*) FROM moves WHERE run = ?1 AND status = 'done'
             GROUP BY to_label ORDER BY to_label",
        )?;
        query
            .query_map([run.0], |r| Ok((r.get(0)?, count(r, 1)?)))?
            .collect()
    }

    pub(crate) fn skip_counts(&self, run: RunId) -> rusqlite::Result<Vec<(SkipReason, u64)>> {
        let mut query = self.db.prepare_cached(
            "SELECT reason, count(*) FROM (
               SELECT reason FROM skips WHERE run = ?1
               UNION ALL SELECT problem FROM moves WHERE run = ?1 AND status = 'failed'
             ) GROUP BY reason ORDER BY count(*) DESC",
        )?;
        query
            .query_map([run.0], |r| Ok((parsed(r, 0)?, count(r, 1)?)))?
            .collect()
    }

    pub(crate) fn runs(&self) -> rusqlite::Result<Vec<Run>> {
        self.runs_where("1 ORDER BY id DESC LIMIT 200", params![])
    }

    pub(crate) fn run(&self, id: RunId) -> rusqlite::Result<Option<Run>> {
        Ok(self.runs_where("id = ?1", [id.0])?.pop())
    }

    fn runs_where(&self, filter: &str, args: impl rusqlite::Params) -> rusqlite::Result<Vec<Run>> {
        let how_many = |status: &str| {
            format!("(SELECT count(*) FROM moves WHERE run = runs.id AND status = '{status}')")
        };
        let mut query = self.db.prepare_cached(&format!(
            "SELECT id, preset, started_at, state, undoes, {}, {}, {} FROM runs WHERE {filter}",
            how_many("done"),
            how_many("undone"),
            how_many("failed"),
        ))?;
        let row = |r: &Row<'_>| {
            let (done, undone) = (count(r, 5)?, count(r, 6)?);
            Ok(Run {
                id: r.get(0)?,
                preset: r.get(1)?,
                started_at: r.get(2)?,
                state: word(r, 3, RunState::parse)?,
                undoes: r.get(4)?,
                moved: done + undone,
                undone,
                failed: count(r, 7)?,
            })
        };
        query.query_map(args, row)?.collect()
    }

    pub(crate) fn setting(&self, name: &str) -> rusqlite::Result<Option<String>> {
        self.db
            .query_row("SELECT value FROM settings WHERE name = ?1", [name], |r| {
                r.get(0)
            })
            .optional()
    }

    pub(crate) fn set_setting(&self, name: &str, value: &str) -> rusqlite::Result<()> {
        self.db.execute(
            "INSERT OR REPLACE INTO settings VALUES (?1, ?2)",
            [name, value],
        )?;
        Ok(())
    }
}

/// Worth it only once the connection has seen some queries, so it comes last.
impl Drop for Journal {
    fn drop(&mut self) {
        if let Err(e) = self.db.execute_batch("PRAGMA optimize") {
            tracing::debug!(error = %e, "could not optimize the history");
        }
    }
}

const ENTRY_COLUMNS: &str = "id, src, dst, base, is_dir, size, mtime_ns, file_id, kind, reason,
    from_label, to_label, undoes, status, problem";

fn entry(r: &Row<'_>) -> rusqlite::Result<Entry> {
    let path = |i| path_from(r.get_ref(i)?.as_blob()?);
    Ok(Entry {
        id: r.get(0)?,
        item: Item {
            src: path(1)?,
            dst: path(2)?,
            base: path(3)?,
            is_dir: r.get(4)?,
            fp: Fingerprint {
                size: count(r, 5)?,
                mtime_ns: r.get(6)?,
                id: u128::from_be_bytes(r.get(7)?),
            },
            dev: None,
            kind: parsed(r, 8)?,
            reason: parsed(r, 9)?,
            from: r.get(10)?,
            to: r.get(11)?,
            undoes: r.get(12)?,
        },
        status: word(r, 13, Status::parse)?,
        problem: match r.get_ref(14)? {
            rusqlite::types::ValueRef::Null => None,
            _ => Some(parsed(r, 14)?),
        },
    })
}

/// Version 0 kept paths as text and file IDs as 64-bit numbers.
fn paths_become_bytes(tx: &Connection) -> rusqlite::Result<()> {
    let mut read = tx.prepare("SELECT id, src, dst, base, file_id FROM moves")?;
    let mut write =
        tx.prepare("UPDATE moves SET src = ?2, dst = ?3, base = ?4, file_id = ?5 WHERE id = ?1")?;
    let mut rows = read.query([])?;
    while let Some(r) = rows.next()? {
        let path = |i| r.get::<_, String>(i).map(|t| path_bytes(Path::new(&t)));
        let id = u128::from(r.get::<_, i64>(4)?.cast_unsigned()).to_be_bytes();
        write.execute(params![
            r.get::<_, i64>(0)?,
            path(1)?,
            path(2)?,
            path(3)?,
            id
        ])?;
    }
    let mut read = tx.prepare("SELECT rowid, path FROM skips")?;
    let mut write = tx.prepare("UPDATE skips SET path = ?2 WHERE rowid = ?1")?;
    let mut rows = read.query([])?;
    while let Some(r) = rows.next()? {
        let path = path_bytes(Path::new(&r.get::<_, String>(1)?));
        write.execute(params![r.get::<_, i64>(0)?, path])?;
    }
    Ok(())
}

/// A path exactly as the system has it, so that nothing is lost on the way back.
#[cfg(unix)]
fn path_bytes(path: &Path) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt;
    path.as_os_str().as_bytes().to_vec()
}

#[cfg(unix)]
#[expect(clippy::unnecessary_wraps, reason = "can fail on Windows")]
fn path_from(bytes: &[u8]) -> rusqlite::Result<PathBuf> {
    use std::os::unix::ffi::OsStrExt;
    Ok(std::ffi::OsStr::from_bytes(bytes).into())
}

/// UTF-16 as Windows has it, low byte first.
#[cfg(windows)]
#[cfg_attr(unix, mutants::skip)] // not built where the mutants run
fn path_bytes(path: &Path) -> Vec<u8> {
    use std::os::windows::ffi::OsStrExt;
    let wide = path.as_os_str().encode_wide();
    wide.flat_map(u16::to_le_bytes).collect()
}

#[cfg(windows)]
#[cfg_attr(unix, mutants::skip)] // not built where the mutants run
fn path_from(bytes: &[u8]) -> rusqlite::Result<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    let (pairs, rest) = bytes.as_chunks::<2>();
    if !rest.is_empty() {
        return Err(rusqlite::Error::InvalidQuery);
    }
    let wide: Vec<u16> = pairs.iter().map(|p| u16::from_le_bytes(*p)).collect();
    Ok(std::ffi::OsString::from_wide(&wide).into())
}

fn json(value: &impl Serialize) -> rusqlite::Result<String> {
    serde_json::to_string(value).map_err(|e| rusqlite::Error::ToSqlConversionFailure(e.into()))
}

fn parsed<T: serde::de::DeserializeOwned>(r: &Row<'_>, column: usize) -> rusqlite::Result<T> {
    let text: String = r.get(column)?;
    serde_json::from_str(&text).map_err(|e| unreadable(column, e))
}

fn word<T>(
    r: &Row<'_>,
    column: usize,
    parse: impl FnOnce(&str) -> Option<T>,
) -> rusqlite::Result<T> {
    let text: String = r.get(column)?;
    parse(&text).ok_or_else(|| unreadable(column, format!("unknown word {text:?}")))
}

fn unreadable(
    column: usize,
    why: impl Into<Box<dyn std::error::Error + Send + Sync>>,
) -> rusqlite::Error {
    let text = rusqlite::types::Type::Text;
    rusqlite::Error::FromSqlConversionFailure(column, text, why.into())
}

/// SQLite numbers are signed; sizes and counts come back as they went in.
fn count(r: &Row<'_>, column: usize) -> rusqlite::Result<u64> {
    Ok(r.get::<_, i64>(column)?.cast_unsigned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)] // only the test with a name Windows cannot hold needs it
    fn item(src: PathBuf) -> Item {
        Item {
            dst: "/r/Documents/a".into(),
            base: "/r".into(),
            src,
            is_dir: false,
            fp: Fingerprint {
                size: u64::MAX,
                mtime_ns: -1,
                id: u128::MAX - 1,
            },
            dev: None,
            kind: Kind::Document,
            reason: Reason::CatchAll,
            from: "r".into(),
            to: "r/Documents".into(),
            undoes: None,
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_path_that_is_not_text_comes_back_unchanged() {
        use std::os::unix::ffi::OsStrExt;
        let dir = tempfile::tempdir().unwrap();
        let mut journal = Journal::open(&dir.path().join("history.db")).unwrap();
        let odd = PathBuf::from(std::ffi::OsStr::from_bytes(b"/r/caf\xe9.pdf"));
        let run = journal.start_run("x", None).unwrap();
        let ids = journal.begin(run, &[item(odd.clone())]).unwrap();
        let back = journal.pending().unwrap().remove(0);
        assert_eq!((back.id, back.item.src), (ids[0], odd));
        assert_eq!(back.item.fp, item(PathBuf::new()).fp);
    }

    #[test]
    fn every_state_is_read_back_as_it_was_written() {
        use {RunState as R, Status as S};
        for s in [S::Pending, S::Done, S::Failed, S::Cleared, S::Undone] {
            assert_eq!(S::parse(s.as_str()), Some(s));
        }
        for s in [R::Running, R::Finished, R::Cancelled, R::Interrupted] {
            assert_eq!(R::parse(s.as_str()), Some(s));
        }
    }

    /// `history-v0.sql` is a dump of what the first draft wrote.
    #[test]
    fn a_history_from_the_first_draft_still_opens() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("history.db");
        let old = Connection::open(&path).unwrap();
        old.execute_batch(include_str!("../tests/fixtures/history-v0.sql"))
            .unwrap();
        drop(old);
        for _ in 0..2 {
            let journal = Journal::open(&path).unwrap();
            let run = &journal.runs().unwrap()[0];
            assert_eq!((run.moved, run.state), (2, RunState::Finished));
            let moves = journal.page(run.id, 0, 10).unwrap();
            assert_eq!(moves[0].item.src, Path::new("/files/Resume.pdf"));
            assert_eq!(moves[0].item.fp.id, 1234);
            assert_eq!(moves[1].item.src, Path::new("/files/日本語.pdf"));
            assert_eq!(
                journal.skip_counts(run.id).unwrap(),
                [(SkipReason::Hidden, 1)]
            );
            assert_eq!(journal.setting("theme").unwrap().unwrap(), "kept");
        }
    }

    #[test]
    fn a_newer_history_is_refused_and_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("history.db");
        drop(Journal::open(&path).unwrap());
        let db = Connection::open(&path).unwrap();
        db.pragma_update(None, "user_version", VERSION + 1).unwrap();
        assert!(matches!(Journal::open(&path), Err(Error::NewerHistory)));
    }
}
