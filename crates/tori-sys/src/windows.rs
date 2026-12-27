use crate::Meta;
use std::ffi::{OsStr, OsString};
use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use std::ptr::null;
use windows_sys::Win32::Foundation::{ERROR_MORE_DATA, ERROR_SHARING_VIOLATION, FILETIME, HANDLE};
use windows_sys::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, DELETE, FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_OFFLINE,
    FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, FILE_ATTRIBUTE_RECALL_ON_OPEN, FILE_ATTRIBUTE_SYSTEM,
    FILE_ATTRIBUTE_UNPINNED, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_ID_INFO, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, FileIdInfo,
    GetFileInformationByHandle, GetFileInformationByHandleEx, MOVEFILE_WRITE_THROUGH, MoveFileExW,
};
use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RegGetValueW};
use windows_sys::Win32::System::RestartManager::{
    CCH_RM_SESSION_KEY, RM_PROCESS_INFO, RmEndSession, RmGetList, RmRegisterResources,
    RmStartSession,
};

const SHARE_ALL: u32 = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;
const LOOK_ONLY: u32 = FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT;

/// NUL-terminated, in the `\\?\` form that has no 260-character limit.
fn wide(path: &Path) -> io::Result<Vec<u16>> {
    let raw: Vec<u16> = path.as_os_str().encode_wide().collect();
    if raw.contains(&0) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let prefix = |s: &str| OsStr::new(s).encode_wide().collect::<Vec<u16>>();
    let (verbatim, share) = (prefix(r"\\?\"), prefix(r"\\"));
    let mut out = if raw.starts_with(&verbatim) || !path.is_absolute() {
        raw
    } else if let Some(rest) = raw.strip_prefix(&*share) {
        [&prefix(r"\\?\UNC\"), rest].concat()
    } else {
        [verbatim, raw].concat()
    };
    for c in &mut out {
        if *c == u16::from(b'/') {
            *c = u16::from(b'\\');
        }
    }
    out.push(0);
    Ok(out)
}

fn unix_ns(t: FILETIME) -> i64 {
    const EPOCH_DIFFERENCE: i64 = 116_444_736_000_000_000;
    let ticks = (i64::from(t.dwHighDateTime) << 32) | i64::from(t.dwLowDateTime);
    ticks.saturating_sub(EPOCH_DIFFERENCE).saturating_mul(100)
}

pub(crate) fn stat(path: &Path) -> io::Result<Meta> {
    Ok(open_to_check(path)?.1)
}

pub(crate) fn open_to_check(path: &Path) -> io::Result<(File, Meta)> {
    // Asking for no access rights reads metadata without triggering a OneDrive
    // download or tripping over another app's lock.
    let file = OpenOptions::new()
        .access_mode(0)
        .share_mode(SHARE_ALL)
        .custom_flags(LOOK_ONLY)
        .open(path)?;
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    let handle = file.as_raw_handle() as HANDLE;
    // SAFETY: `handle` is open and `info` is a valid out-pointer.
    if unsafe { GetFileInformationByHandle(handle, &raw mut info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let has = |flag: u32| info.dwFileAttributes & flag != 0;
    let short_id = (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow);
    let meta = Meta {
        what: file.metadata()?.file_type().into(),
        size: (u64::from(info.nFileSizeHigh) << 32) | u64::from(info.nFileSizeLow),
        mtime_ns: unix_ns(info.ftLastWriteTime),
        added_ns: unix_ns(info.ftCreationTime),
        id: long_id(handle).unwrap_or_else(|| short_id.into()),
        dev: info.dwVolumeSerialNumber.into(),
        hidden: has(FILE_ATTRIBUTE_HIDDEN) || has(FILE_ATTRIBUTE_SYSTEM),
        cloud_only: has(FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS)
            || has(FILE_ATTRIBUTE_RECALL_ON_OPEN)
            || has(FILE_ATTRIBUTE_OFFLINE)
            || has(FILE_ATTRIBUTE_UNPINNED),
    };
    Ok((file, meta))
}

/// The 128-bit ID that `ReFS` needs. On NTFS it is the short one with zeroes.
fn long_id(handle: HANDLE) -> Option<u128> {
    let mut info = FILE_ID_INFO::default();
    let size = u32::try_from(size_of::<FILE_ID_INFO>()).ok()?;
    // SAFETY: `handle` is open and `info` has room for `size` bytes.
    let ok =
        unsafe { GetFileInformationByHandleEx(handle, FileIdInfo, (&raw mut info).cast(), size) };
    (ok != 0).then(|| u128::from_le_bytes(info.FileId.Identifier))
}

pub(crate) fn rename_noreplace(src: &Path, dst: &Path) -> io::Result<()> {
    let (src, dst) = (wide(src)?, wide(dst)?);
    // Neither MOVEFILE_REPLACE_EXISTING nor MOVEFILE_COPY_ALLOWED: an existing
    // file or another drive makes this fail. WRITE_THROUGH takes the place of
    // syncing the folder, which Windows has no call for.
    // SAFETY: both pointers are NUL-terminated strings that outlive the call.
    if unsafe { MoveFileExW(src.as_ptr(), dst.as_ptr(), MOVEFILE_WRITE_THROUGH) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "the same shape as on other systems"
)]
pub(crate) fn sync_dir(_dir: &Path) -> io::Result<()> {
    Ok(())
}

pub(crate) fn is_sharing_violation(e: &io::Error) -> bool {
    e.raw_os_error() == Some(ERROR_SHARING_VIOLATION.cast_signed())
}

pub(crate) fn has_stable_ids(_path: &Path) -> bool {
    // FAT drives fail the check and the file is reported, not moved.
    true
}

pub(crate) fn long_paths_enabled() -> bool {
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let key = wide(r"SYSTEM\CurrentControlSet\Control\FileSystem");
    let name = wide("LongPathsEnabled");
    let mut value: u32 = 0;
    let mut size = 4u32;
    // SAFETY: strings are NUL-terminated; `value` has room for `size` bytes.
    let result = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&raw mut value).cast(),
            &raw mut size,
        )
    };
    result == 0 && value == 1
}

/// Whether another program would stop this file from being moved.
pub fn is_locked(path: &Path) -> bool {
    OpenOptions::new()
        .access_mode(DELETE)
        .share_mode(SHARE_ALL)
        .custom_flags(LOOK_ONLY)
        .open(path)
        .is_err_and(|e| is_sharing_violation(&e))
}

/// The first app Restart Manager says is using the file.
pub fn who_has_open(path: &Path) -> Option<String> {
    let path = wide(path).ok()?;
    let mut session = 0;
    let mut key = [0u16; CCH_RM_SESSION_KEY as usize + 1];
    // SAFETY: out-pointers are valid and `key` has the documented length.
    if unsafe { RmStartSession(&raw mut session, 0, key.as_mut_ptr()) } != 0 {
        return None;
    }
    let app = first_user(session, &path);
    // SAFETY: the session was opened above and is closed once.
    unsafe { RmEndSession(session) };
    let name: Vec<u16> = app?
        .strAppName
        .into_iter()
        .take_while(|c| *c != 0)
        .collect();
    OsString::from_wide(&name)
        .into_string()
        .ok()
        .filter(|n| !n.is_empty())
}

fn first_user(session: u32, path: &[u16]) -> Option<RM_PROCESS_INFO> {
    let files = [path.as_ptr()];
    // SAFETY: the session is open and `files` holds one valid string.
    let registered =
        unsafe { RmRegisterResources(session, 1, files.as_ptr(), 0, null(), 0, null()) };
    if registered != 0 {
        return None;
    }
    let (mut needed, mut count, mut reasons) = (0, 1, 0);
    let mut app = RM_PROCESS_INFO::default();
    // SAFETY: `count` says there is room for one entry in `app`.
    let listed = unsafe {
        RmGetList(
            session,
            &raw mut needed,
            &raw mut count,
            &raw mut app,
            &raw mut reasons,
        )
    };
    // ERROR_MORE_DATA still fills in the first entry.
    ((listed == 0 || listed == ERROR_MORE_DATA) && needed > 0).then_some(app)
}
