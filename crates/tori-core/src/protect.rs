//! Places Tori never touches.

use crate::error::{Result, invalid};
use crate::model::Place;
use crate::platform;
use std::path::{Path, PathBuf};

/// Folders that belong to the system, to apps, or that the user added.
#[derive(Debug, Clone, Default)]
pub struct Protected {
    system: Vec<PathBuf>,
    /// Inside a protected folder, but fine if picked explicitly.
    allowed: Vec<PathBuf>,
    user: Vec<PathBuf>,
    home: Option<PathBuf>,
}

impl Protected {
    /// The default list for this OS, plus the user's own additions.
    pub fn new(user: Vec<PathBuf>) -> Self {
        let home = dirs::home_dir().map(|h| dunce::canonicalize(&h).unwrap_or(h));
        let mut system: Vec<PathBuf> = Vec::new();
        let mut allowed: Vec<PathBuf> = Vec::new();
        if cfg!(windows) {
            for var in [
                "SystemRoot",
                "ProgramFiles",
                "ProgramFiles(x86)",
                "ProgramW6432",
                "ProgramData",
                "APPDATA",
                "LOCALAPPDATA",
            ] {
                system.extend(std::env::var_os(var).map(PathBuf::from));
            }
            system.extend(home.iter().map(|h| h.join("AppData")));
            // The default temp folder is in AppData; nothing of the user's is.
            #[cfg(debug_assertions)]
            allowed.extend(dunce::canonicalize(std::env::temp_dir()));
        } else if cfg!(target_os = "macos") {
            let fixed = [
                "/System",
                "/Library",
                "/Applications",
                "/usr",
                "/bin",
                "/sbin",
            ];
            system.extend(fixed.map(PathBuf::from));
            system.extend(["/etc", "/private/etc", "/cores", "/dev"].map(PathBuf::from));
            if let Some(h) = &home {
                system.extend([h.join("Library"), h.join("Applications")]);
                allowed.push(h.join("Library/Mobile Documents"));
                allowed.push(h.join("Library/CloudStorage"));
            }
        } else {
            let fixed = [
                "/usr", "/etc", "/opt", "/bin", "/sbin", "/lib", "/lib64", "/boot",
            ];
            system.extend(fixed.map(PathBuf::from));
            system.extend(["/dev", "/proc", "/sys", "/run", "/var", "/snap"].map(PathBuf::from));
            allowed.push("/run/media".into());
            allowed.extend(home.iter().filter(|h| h.starts_with("/var/home")).cloned());
            system.extend(home.iter().map(|h| h.join("snap")));
        }
        Protected {
            system,
            allowed,
            user,
            home,
        }
    }

    pub(crate) fn is_system(&self, path: &Path) -> bool {
        self.system.iter().any(|p| path.starts_with(p))
            && !self.allowed.iter().any(|p| path.starts_with(p))
            || self.in_dot_folder(path)
    }

    pub(crate) fn is_user(&self, path: &Path) -> bool {
        self.user.iter().any(|p| path.starts_with(p))
    }

    /// `~/.config`, `~/.local` and the rest.
    fn in_dot_folder(&self, path: &Path) -> bool {
        let Some(rest) = self.home.as_ref().and_then(|h| path.strip_prefix(h).ok()) else {
            return false;
        };
        rest.components()
            .next()
            .is_some_and(|c| c.as_os_str().to_string_lossy().starts_with('.'))
    }

    /// Check that a folder may be tidied at all.
    pub(crate) fn check_root(&self, path: &Path, place: Option<Place>) -> Result<()> {
        let shown = path.display();
        if self.is_system(path) {
            return invalid(format!("{shown} belongs to the system or an app"));
        }
        if self.is_user(path) {
            return invalid(format!("{shown} is on your leave-alone list"));
        }
        let holds = |inner: &PathBuf| inner.starts_with(path);
        if self.home.as_ref().is_some_and(holds)
            || self.system.iter().any(holds)
            || path.parent().is_none()
        {
            return invalid(format!("{shown} is too broad; pick a folder inside it"));
        }
        if place.is_none()
            && let Some(project) = path
                .ancestors()
                .skip(1)
                .find(|d| platform::stat(&d.join(".git")).is_ok())
        {
            return invalid(format!(
                "{shown} is part of the project in {}",
                project.display()
            ));
        }
        Ok(())
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn home_system_and_dot_folders_cannot_be_picked() {
        let p = Protected {
            home: Some("/home/ann".into()),
            user: vec!["/home/ann/Documents/Taxes".into()],
            ..Protected::new(vec![])
        };
        for bad in [
            "/",
            "/home",
            "/home/ann",
            "/usr/share",
            "/home/ann/.config/x",
        ] {
            assert!(p.check_root(Path::new(bad), None).is_err(), "{bad}");
        }
        assert!(
            p.check_root(Path::new("/home/ann/Documents/Taxes/2024"), None)
                .is_err()
        );
        assert!(p.check_root(Path::new("/home/ann/Downloads"), None).is_ok());
    }
}
