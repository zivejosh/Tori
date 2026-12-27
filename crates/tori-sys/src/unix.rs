use crate::Meta;
use rustix::fs::{CWD, OFlags, RenameFlags};
use std::fs::{File, Metadata, OpenOptions};
use std::io;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::Path;
use std::time::UNIX_EPOCH;

pub(crate) fn stat(path: &Path) -> io::Result<Meta> {
    Ok(describe(&std::fs::symlink_metadata(path)?))
}

pub(crate) fn open_to_check(path: &Path) -> io::Result<(File, Meta)> {
    // Neither needs permission to read the file or waits for a download.
    #[cfg(target_os = "linux")]
    let flags = OFlags::PATH | OFlags::NOFOLLOW;
    #[cfg(target_os = "macos")]
    let flags = {
        const EVTONLY: u32 = 0x8000;
        OFlags::SYMLINK | OFlags::from_bits_retain(EVTONLY)
    };
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(flags.bits().cast_signed())
        .open(path)?;
    let meta = describe(&file.metadata()?);
    Ok((file, meta))
}

fn describe(m: &Metadata) -> Meta {
    let mtime_ns = m
        .mtime()
        .saturating_mul(1_000_000_000)
        .saturating_add(m.mtime_nsec());
    let added_ns = m
        .created()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .and_then(|d| i64::try_from(d.as_nanos()).ok())
        .unwrap_or(mtime_ns);
    #[cfg(target_os = "macos")]
    let (hidden, cloud_only) = {
        use std::os::macos::fs::MetadataExt;
        const UF_HIDDEN: u32 = 0x8000;
        const SF_DATALESS: u32 = 0x4000_0000;
        (
            m.st_flags() & UF_HIDDEN != 0,
            m.st_flags() & SF_DATALESS != 0,
        )
    };
    #[cfg(not(target_os = "macos"))]
    let (hidden, cloud_only) = (false, false);
    Meta {
        what: m.file_type().into(),
        size: m.len(),
        mtime_ns,
        added_ns,
        id: m.ino().into(),
        dev: m.dev(),
        hidden,
        cloud_only,
    }
}

pub(crate) fn rename_noreplace(src: &Path, dst: &Path) -> io::Result<()> {
    // renameat2 on Linux, renameatx_np with RENAME_EXCL on macOS. rustix does
    // not fall back to a plain rename on either.
    rustix::fs::renameat_with(CWD, src, CWD, dst, RenameFlags::NOREPLACE).map_err(|e| {
        use rustix::io::Errno;
        match e {
            Errno::INVAL | Errno::NOSYS | Errno::NOTSUP => {
                io::Error::new(io::ErrorKind::Unsupported, e)
            }
            _ => e.into(),
        }
    })
}

pub(crate) fn sync_dir(dir: &Path) -> io::Result<()> {
    match File::open(dir)?.sync_all() {
        // What a volume without this operation answers, such as some network
        // and FUSE ones.
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::InvalidInput | io::ErrorKind::Unsupported
            ) =>
        {
            Ok(())
        }
        other => other,
    }
}

pub(crate) fn has_stable_ids(path: &Path) -> bool {
    let Ok(fs) = rustix::fs::statfs(path) else {
        return true;
    };
    #[cfg(target_os = "linux")]
    {
        const MSDOS: u64 = 0x4d44;
        const EXFAT: u64 = 0x2011_BAB0;
        !u64::try_from(fs.f_type).is_ok_and(|t| t == MSDOS || t == EXFAT)
    }
    #[cfg(target_os = "macos")]
    {
        let is = |wanted: &[u8]| {
            fs.f_fstypename
                .iter()
                .map(|c| c.cast_unsigned())
                .take_while(|c| *c != 0)
                .eq(wanted.iter().copied())
        };
        !is(b"msdos") && !is(b"exfat")
    }
}

pub(crate) fn long_paths_enabled() -> bool {
    true
}

pub(crate) fn is_sharing_violation(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::ResourceBusy | io::ErrorKind::ExecutableFileBusy
    )
}

#[cfg(target_os = "macos")]
pub(crate) fn leave_cloud_files_remote() -> io::Result<()> {
    use std::ffi::c_int;
    // From <sys/resource.h>; the libc crate does not have them.
    const TYPE_VFS_MATERIALIZE_DATALESS_FILES: c_int = 3;
    const SCOPE_THREAD: c_int = 1;
    const MATERIALIZE_OFF: c_int = 1;
    // SAFETY: the signature is the one in <sys/resource.h>.
    unsafe extern "C" {
        fn setiopolicy_np(kind: c_int, scope: c_int, policy: c_int) -> c_int;
    }
    // SAFETY: takes three integers and touches no memory of ours.
    let result = unsafe {
        setiopolicy_np(
            TYPE_VFS_MATERIALIZE_DATALESS_FILES,
            SCOPE_THREAD,
            MATERIALIZE_OFF,
        )
    };
    if result == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}
