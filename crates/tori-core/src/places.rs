//! Finding the user's own folders and the cloud-sync folders they may be in.

use crate::error::{At, Op, Result};
use crate::model::{Place, Root};
use crate::platform;
use std::io;
use std::path::{Path, PathBuf};

/// The user's folders as the OS defines them, which may be renamed, localised
/// or redirected into a cloud folder. Folders that do not exist are left out.
pub fn user_places() -> Vec<(Place, PathBuf)> {
    let home = dirs::home_dir().and_then(|h| dunce::canonicalize(h).ok());
    Place::ALL
        .into_iter()
        .filter_map(|place| {
            let path = match place {
                Place::Desktop => dirs::desktop_dir(),
                Place::Downloads => dirs::download_dir(),
                Place::Documents => dirs::document_dir(),
                Place::Pictures => dirs::picture_dir(),
                Place::Videos => dirs::video_dir(),
                Place::Music => dirs::audio_dir(),
            }?;
            let path = dunce::canonicalize(path).ok()?;
            // xdg-user-dirs points a folder the user removed at the home folder.
            (Some(&path) != home.as_ref()).then_some((place, path))
        })
        .collect()
}

/// Describe a folder the user picked. Resolves links in the path itself.
pub(crate) fn root(path: &Path, place: Option<Place>) -> Result<Root> {
    let path = dunce::canonicalize(path).at(Op::Find, path)?;
    let stat = platform::stat(&path).at(Op::Look, &path)?;
    if !stat.is_dir() {
        return Err(io::ErrorKind::NotADirectory.into()).at(Op::Look, &path);
    }
    let label = path
        .file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned();
    Ok(Root {
        sync_root: sync_root_of(&path, &sync_roots()),
        dev: stat.dev,
        path,
        place,
        label,
    })
}

/// Folders kept in step with a cloud service on this computer.
fn sync_roots() -> Vec<PathBuf> {
    let mut found = Vec::new();
    for var in ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"] {
        found.extend(std::env::var_os(var).map(PathBuf::from));
    }
    if let Some(home) = dirs::home_dir() {
        for name in [
            "OneDrive",
            "Dropbox",
            "Google Drive",
            "Nextcloud",
            "iCloudDrive",
        ] {
            found.push(home.join(name));
        }
        if cfg!(target_os = "macos") {
            found.push(home.join("Library/Mobile Documents"));
            let providers = std::fs::read_dir(home.join("Library/CloudStorage"));
            found.extend(providers.into_iter().flatten().flatten().map(|e| e.path()));
        }
    }
    found
        .into_iter()
        .filter_map(|p| dunce::canonicalize(p).ok())
        .collect()
}

fn sync_root_of(path: &Path, known: &[PathBuf]) -> Option<PathBuf> {
    path.ancestors()
        .find(|dir| known.iter().any(|k| k == dir) || dir.join(".dropbox.cache").is_dir())
        .map(Path::to_path_buf)
}
