use super::Fs;
use crate::model::SkipReason;
use crate::platform::{OpenFiles, Stat};
use std::cell::RefCell;
use std::fs::File;
use std::io;
use std::path::Path;

/// The real disk.
#[derive(Default)]
pub(crate) struct Disk {
    open: RefCell<OpenFiles>,
}

impl Fs for Disk {
    type Held = File;

    fn open_to_check(&self, path: &Path) -> io::Result<(File, Stat)> {
        tori_sys::open_to_check(path).map(|(file, meta)| (file, meta.into()))
    }

    fn stat(&self, path: &Path) -> io::Result<Stat> {
        crate::platform::stat(path)
    }

    fn create_dir(&self, path: &Path) -> io::Result<()> {
        std::fs::create_dir(path)
    }

    fn rename_noreplace(&self, src: &Path, dst: &Path) -> io::Result<()> {
        tori_sys::rename_noreplace(src, dst)
    }

    fn sync_dir(&self, dir: &Path) -> io::Result<()> {
        tori_sys::sync_dir(dir)
    }

    fn has_stable_ids(&self, path: &Path) -> bool {
        tori_sys::has_stable_ids(path)
    }

    fn user_of(&self, path: &Path, stat: &Stat) -> Option<SkipReason> {
        self.open.borrow_mut().user_of(path, stat)
    }
}

#[cfg(all(test, unix))] // Windows has no call to sync a folder
mod tests {
    use super::*;

    #[test]
    fn the_real_disk_is_asked() {
        let dir = tempfile::tempdir().unwrap();
        let gone = Disk::default()
            .sync_dir(&dir.path().join("gone"))
            .unwrap_err();
        assert_eq!(gone.kind(), io::ErrorKind::NotFound);
        assert!(Disk::default().has_stable_ids(dir.path()));
    }
}
