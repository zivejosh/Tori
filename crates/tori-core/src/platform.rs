//! What Tori makes of the answers `tori-sys` gives.

use crate::model::{Fingerprint, SkipReason};
use std::io;
use std::path::Path;
use tori_sys::What;

/// Metadata for one path. Symlinks are described, never followed.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Stat {
    pub(crate) what: What,
    pub(crate) fp: Fingerprint,
    pub(crate) added_ns: i64,
    pub(crate) dev: u64,
    pub(crate) hidden: bool,
    pub(crate) cloud_only: bool,
}

impl Stat {
    pub(crate) fn is_dir(&self) -> bool {
        self.what == What::Dir
    }
}

impl From<tori_sys::Meta> for Stat {
    fn from(m: tori_sys::Meta) -> Self {
        Stat {
            what: m.what,
            fp: Fingerprint {
                size: m.size,
                mtime_ns: m.mtime_ns,
                id: m.id,
            },
            added_ns: m.added_ns,
            dev: m.dev,
            hidden: m.hidden,
            cloud_only: m.cloud_only,
        }
    }
}

pub(crate) fn stat(path: &Path) -> io::Result<Stat> {
    tori_sys::stat(path).map(Stat::from)
}

/// Turn a failed call into something a person can act on.
pub(crate) fn explain(e: &io::Error) -> SkipReason {
    match e.kind() {
        io::ErrorKind::CrossesDevices => SkipReason::OtherDrive,
        io::ErrorKind::AlreadyExists => SkipReason::NameTaken,
        io::ErrorKind::NotFound => SkipReason::Missing,
        io::ErrorKind::PermissionDenied => SkipReason::NoAccess,
        io::ErrorKind::Unsupported => SkipReason::UnsupportedDrive,
        io::ErrorKind::InvalidFilename => SkipReason::PathTooLong,
        _ if tori_sys::is_sharing_violation(e) => SkipReason::InUse { app: None },
        _ => SkipReason::Failed {
            message: e.to_string(),
        },
    }
}

/// Which app has each file open, by device and file ID.
#[cfg(target_os = "linux")]
type OpenBy = std::collections::HashMap<(u64, u128), String>;

/// Files other programs have open.
///
/// On Linux this is a snapshot of `/proc`, refreshed every couple of seconds and
/// before any file is said to be in use.
/// On Windows each file is tested just before its move. macOS has no cheap
/// equivalent; a rename there does not disturb a program that has the file open.
#[derive(Default)]
pub(crate) struct OpenFiles {
    #[cfg(target_os = "linux")]
    snapshot: Option<(std::time::Instant, OpenBy)>,
}

impl OpenFiles {
    #[cfg(target_os = "linux")]
    pub(crate) fn user_of(&mut self, _path: &Path, stat: &Stat) -> Option<SkipReason> {
        use std::time::{Duration, Instant};
        let id = (stat.dev, stat.fp.id);
        if let Some((at, open)) = &self.snapshot
            && at.elapsed() <= Duration::from_secs(2)
            && !open.contains_key(&id)
        {
            return None;
        }
        // Never say yes from an old snapshot: the file that was open may be
        // gone, and its ID given to this one. The caller holds this file, so
        // its ID cannot change hands during a new look.
        let (_, open) = self.snapshot.insert((Instant::now(), open_files()));
        open.get(&id).map(|app| SkipReason::InUse {
            app: Some(app.clone()),
        })
    }

    #[cfg(windows)]
    #[expect(clippy::unused_self, reason = "the same shape as on Linux")]
    pub(crate) fn user_of(&mut self, path: &Path, stat: &Stat) -> Option<SkipReason> {
        (stat.what == What::File && tori_sys::is_locked(path)).then(|| SkipReason::InUse {
            app: tori_sys::who_has_open(path),
        })
    }

    #[cfg(target_os = "macos")]
    #[expect(clippy::unused_self, reason = "the same shape as on Linux")]
    pub(crate) fn user_of(&mut self, _path: &Path, _stat: &Stat) -> Option<SkipReason> {
        None
    }
}

#[cfg(target_os = "linux")]
fn open_files() -> OpenBy {
    use std::os::unix::fs::MetadataExt;
    let mut open = OpenBy::new();
    let me = std::process::id().to_string();
    let Ok(processes) = std::fs::read_dir("/proc") else {
        return open;
    };
    for process in processes.flatten() {
        let pid = process.file_name();
        let Some(pid) = pid
            .to_str()
            .filter(|p| p.bytes().all(|b| b.is_ascii_digit()))
        else {
            continue;
        };
        if pid == me {
            continue;
        }
        // Other users' processes are unreadable, which is fine.
        let Ok(fds) = std::fs::read_dir(process.path().join("fd")) else {
            continue;
        };
        for fd in fds.flatten() {
            if let Ok(m) = std::fs::metadata(fd.path())
                && m.is_file()
            {
                open.entry((m.dev(), m.ino().into())).or_insert_with(|| {
                    std::fs::read_to_string(process.path().join("comm"))
                        .map_or_else(|_| String::new(), |s| s.trim().to_owned())
                });
            }
        }
    }
    open
}

/// Whether Finder shows this folder as a single document.
#[cfg(target_os = "macos")]
pub(crate) fn is_package(path: &Path) -> bool {
    use objc2_app_kit::NSWorkspace;
    use objc2_foundation::NSString;
    path.to_str()
        .is_some_and(|p| NSWorkspace::sharedWorkspace().isFilePackageAtPath(&NSString::from_str(p)))
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn is_package(_path: &Path) -> bool {
    false
}

/// The mark a browser leaves on a download and an unzip tool copies on.
#[cfg(target_os = "macos")]
pub(crate) fn download_tag(path: &Path) -> Option<String> {
    let raw = xattr::get(path, "com.apple.quarantine").ok()??;
    let text = String::from_utf8(raw).ok()?;
    // flags;time;agent;UUID. Archive Utility changes the flags only.
    text.split_once(';').map(|(_, rest)| rest.to_owned())
}

/// The Mark of the Web, which unzip tools copy to what they extract.
#[cfg(windows)]
pub(crate) fn download_tag(path: &Path) -> Option<String> {
    let mut stream = path.as_os_str().to_owned();
    stream.push(":Zone.Identifier");
    std::fs::read_to_string(stream)
        .ok()
        .filter(|s| !s.trim().is_empty())
}

#[cfg(not(any(target_os = "macos", windows)))]
pub(crate) fn download_tag(_path: &Path) -> Option<String> {
    None
}

/// Whether the first line of a small marker file is `signature`.
pub(crate) fn first_line_is(path: &Path, signature: &str) -> bool {
    use std::io::Read;
    let mut start = Vec::new();
    let read = std::fs::File::open(path)
        .and_then(|f| f.take(signature.len() as u64 + 2).read_to_end(&mut start));
    read.is_ok()
        && start
            .strip_prefix(signature.as_bytes())
            .is_some_and(|rest| matches!(rest.first(), None | Some(b'\n' | b'\r')))
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    /// ext4 gives the ID of a deleted file to the next new one, so what was
    /// open a moment ago says nothing certain about the file there now.
    #[test]
    fn a_file_with_the_id_of_one_that_was_open_is_not_in_use() {
        let dir = tempfile::tempdir().unwrap();
        let path = tori_fixtures::put(dir.path(), "a.pdf", "a");
        let stat = stat(&path).unwrap();
        let gone = OpenBy::from([((stat.dev, stat.fp.id), "editor".into())]);
        let mut open = OpenFiles {
            snapshot: Some((std::time::Instant::now(), gone)),
        };
        assert_eq!(open.user_of(&path, &stat), None);
    }
}
