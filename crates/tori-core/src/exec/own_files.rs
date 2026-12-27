//! The few files Tori makes for itself. None of these calls can replace or
//! shorten a file that is already there.

use crate::error::{At, Error, Op, Result};
use std::fs::{File, OpenOptions, TryLockError};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// The default home for Tori's history.
pub(crate) fn default_data_dir() -> Option<PathBuf> {
    let base = dirs::data_local_dir()?;
    let (old, new) = (base.join("Tidy"), base.join("Tori"));
    // The app was called Tidy at first. Keep what it remembered.
    if old.join("history.db").is_file()
        && let Err(e) = tori_sys::rename_noreplace(&old, &new)
        && e.kind() != io::ErrorKind::AlreadyExists
    {
        tracing::warn!(kind = ?e.kind(), "could not bring over the history from Tidy");
    }
    Some(new)
}

pub(crate) fn make_data_dir(dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir).at(Op::Create, dir)
}

/// Only one run at a time, across every Tori process. Released on drop.
pub(crate) fn lock(data_dir: &Path) -> Result<File> {
    let path = data_dir.join("run.lock");
    #[expect(
        clippy::disallowed_methods,
        reason = "Tori's own empty lock file; nothing is written to it"
    )]
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&path)
        .at(Op::Lock, &path)?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => Err(Error::Busy),
        Err(TryLockError::Error(e)) => Err(e).at(Op::Lock, &path),
    }
}

pub(crate) const KEEP_FILE: &str = ".torikeep";
pub(crate) const KEEP_SIGNATURE: &str = "Signature: tori-keep-folder-together-v1";

/// Create `.torikeep` in a folder the user wants kept whole.
pub(crate) fn write_keep_marker(dir: &Path) -> Result<()> {
    let path = dir.join(KEEP_FILE);
    #[expect(
        clippy::disallowed_methods,
        reason = "a new file of our own, at the user's request; create_new cannot replace one"
    )]
    let mut file = match OpenOptions::new().write(true).create_new(true).open(&path) {
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => return Ok(()),
        other => other.at(Op::Create, &path)?,
    };
    let text = format!(
        "{KEEP_SIGNATURE}\nTori keeps this folder in one piece. Delete this file to change that.\n"
    );
    file.write_all(text.as_bytes()).at(Op::Write, &path)?;
    file.sync_all().at(Op::Save, &path)
}

#[cfg(test)]
#[expect(
    clippy::disallowed_methods,
    reason = "tests build and break their own files"
)]
mod tests {
    use super::*;
    use crate::platform::first_line_is;

    #[test]
    fn a_file_with_the_marker_name_is_not_enough() {
        let dir = tempfile::tempdir().unwrap();
        let marker = dir.path().join(KEEP_FILE);
        std::fs::write(&marker, "hello").unwrap();
        write_keep_marker(dir.path()).unwrap();
        assert_eq!(std::fs::read_to_string(&marker).unwrap(), "hello");
        assert!(!first_line_is(&marker, KEEP_SIGNATURE));
        std::fs::remove_file(&marker).unwrap();
        write_keep_marker(dir.path()).unwrap();
        assert!(first_line_is(&marker, KEEP_SIGNATURE));
    }
}
