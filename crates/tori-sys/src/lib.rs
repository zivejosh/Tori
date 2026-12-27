//! Operating-system calls that std does not offer. This is the only crate that
//! may use `unsafe`, and it holds no decisions: those are in `tori-core`.

use std::fs::File;
use std::io;
use std::path::Path;

#[cfg(unix)]
mod unix;
#[cfg(unix)]
use unix as imp;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows as imp;

#[cfg(windows)]
pub use windows::{is_locked, who_has_open};

/// What a path is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    File,
    Dir,
    Symlink,
    /// A device, a pipe or a socket.
    Special,
}

impl From<std::fs::FileType> for What {
    fn from(kind: std::fs::FileType) -> Self {
        if kind.is_symlink() {
            What::Symlink
        } else if kind.is_dir() {
            What::Dir
        } else if kind.is_file() {
            What::File
        } else {
            What::Special
        }
    }
}

/// Metadata for one path. Symlinks are described, never followed.
#[derive(Debug, Clone, Copy)]
pub struct Meta {
    pub what: What,
    pub size: u64,
    /// Nanoseconds since 1970.
    pub mtime_ns: i64,
    /// When the file arrived on this disk, or `mtime_ns` where that is unknown.
    pub added_ns: i64,
    /// The file's ID on its volume.
    pub id: u128,
    /// The volume. Changes between boots, so it is never stored.
    pub dev: u64,
    /// Hidden by an attribute. Dot-files are recognised by name instead.
    pub hidden: bool,
    /// Reading it would trigger a download.
    pub cloud_only: bool,
}

/// Look at a path without following a final symlink or opening its contents.
pub fn stat(path: &Path) -> io::Result<Meta> {
    imp::stat(path)
}

/// Open a path only to look at it, and describe what was opened. While the file
/// is held, its ID cannot be given to another file.
pub fn open_to_check(path: &Path) -> io::Result<(File, Meta)> {
    imp::open_to_check(path)
}

/// Move `src` to `dst` in one step, failing if anything is already at `dst` or
/// if it is on another volume. [`io::ErrorKind::Unsupported`] means the volume
/// has no such call; there is no fallback, because every fallback can overwrite.
pub fn rename_noreplace(src: &Path, dst: &Path) -> io::Result<()> {
    imp::rename_noreplace(src, dst)
}

/// Make the names in a folder survive a power cut. A volume that has no such
/// operation is not an error.
pub fn sync_dir(dir: &Path) -> io::Result<()> {
    imp::sync_dir(dir)
}

/// Whether file IDs on this volume outlive a reconnect. They do not on FAT and
/// exFAT, where the OS makes them up.
pub fn has_stable_ids(path: &Path) -> bool {
    imp::has_stable_ids(path)
}

/// Whether other programs can open paths over 260 characters.
pub fn long_paths_enabled() -> bool {
    imp::long_paths_enabled()
}

/// Whether an error means another program has the file open.
pub fn is_sharing_violation(e: &io::Error) -> bool {
    imp::is_sharing_violation(e)
}

/// Stop this thread from downloading cloud files by looking at them. Only macOS
/// does that; elsewhere this does nothing.
pub fn leave_cloud_files_remote() -> io::Result<()> {
    #[cfg(target_os = "macos")]
    return unix::leave_cloud_files_remote();
    #[cfg(not(target_os = "macos"))]
    Ok(())
}

#[cfg(test)]
#[expect(
    clippy::disallowed_methods,
    reason = "tests build and break their own files"
)]
mod tests {
    use super::*;

    #[test]
    fn rename_refuses_to_replace() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (dir.path().join("a"), dir.path().join("b"));
        std::fs::write(&a, "a").unwrap();
        std::fs::write(&b, "b").unwrap();
        let e = rename_noreplace(&a, &b).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "a");
        assert_eq!(std::fs::read_to_string(&b).unwrap(), "b");
        rename_noreplace(&a, &dir.path().join("c")).unwrap();
        assert!(!a.exists());
        sync_dir(dir.path()).unwrap();
    }

    #[test]
    fn a_folder_is_not_merged_into_an_empty_one() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (dir.path().join("a"), dir.path().join("b"));
        std::fs::create_dir(&a).unwrap();
        std::fs::create_dir(&b).unwrap();
        assert!(rename_noreplace(&a, &b).is_err());
        assert!(a.exists());
    }

    #[test]
    fn a_handle_and_a_path_agree() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a");
        std::fs::write(&path, "abc").unwrap();
        let (_open, by_handle) = open_to_check(&path).unwrap();
        let by_path = stat(&path).unwrap();
        assert_eq!(
            (by_handle.id, by_handle.dev, by_handle.mtime_ns, 3),
            (by_path.id, by_path.dev, by_path.mtime_ns, by_path.size)
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_link_is_described_as_itself() {
        let dir = tempfile::tempdir().unwrap();
        let link = dir.path().join("link");
        std::os::unix::fs::symlink("nowhere", &link).unwrap();
        assert_eq!(stat(&link).unwrap().what, What::Symlink);
        assert_eq!(open_to_check(&link).unwrap().1.what, What::Symlink);
    }
}
