//! Folders kept whole.
//!
//! Before any file is sorted, each folder is judged from the names directly
//! inside it: a unit (a project, an unzipped download, something the user made)
//! or a pile. When in doubt it is a unit, because wrongly keeping a folder
//! together costs one click and wrongly breaking one apart can ruin a project.

use crate::exec::own_files::{KEEP_FILE, KEEP_SIGNATURE};
use crate::model::Signal;
use crate::names;
use crate::platform;
use std::path::Path;

/// The names directly inside a folder.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct Listing<'a> {
    pub(crate) files: &'a [String],
    pub(crate) dirs: &'a [String],
}

impl Listing<'_> {
    fn has_file(&self, name: &str) -> bool {
        self.files.iter().any(|f| f.eq_ignore_ascii_case(name))
    }

    fn has_dir(&self, name: &str) -> bool {
        self.dirs.iter().any(|d| d.eq_ignore_ascii_case(name))
    }

    fn has_ext(&self, ext: &str) -> bool {
        self.files
            .iter()
            .chain(self.dirs)
            .any(|f| names::extension(f) == ext)
    }
}

const PROJECT_FILES: &[&str] = &[
    "package.json",
    "Cargo.toml",
    "pyproject.toml",
    "setup.py",
    "pom.xml",
    "build.gradle",
    "build.gradle.kts",
    "CMakeLists.txt",
    "Makefile",
    "go.mod",
    "composer.json",
    "Gemfile",
    "pubspec.yaml",
    "project.godot",
];
const PROJECT_EXTS: &[&str] = &["sln", "csproj", "xcodeproj", "uproject"];
const VM_EXTS: &[&str] = &["vmx", "vbox", "vmdk", "vdi", "qcow2", "vhdx"];
/// Used where the OS cannot be asked, such as a Mac folder on a USB stick.
const PACKAGE_EXTS: &[&str] = &[
    "app",
    "photoslibrary",
    "fcpbundle",
    "imovielibrary",
    "musiclibrary",
    "bundle",
    "framework",
    "logicx",
    "band",
    "rtfd",
    "sparsebundle",
    "vmwarevm",
    "pvm",
    "utm",
    "lrdata",
    "lrlibrary",
];
const CACHE_SIGNATURE: &str = "Signature: 8a477f597d28d172789f06886806bc55";

/// Judge a folder. `None` means it is a pile whose files may be sorted.
///
/// `siblings` are the files next to it, and `patterns` the user's own rules.
pub(crate) fn judge(
    path: &Path,
    name: &str,
    inside: Listing<'_>,
    siblings: &[String],
    patterns: &[String],
) -> Option<(u8, Signal)> {
    if let Some(signal) = certain(path, name, inside) {
        return Some((1, signal));
    }
    if let Some(signal) = strong(inside, patterns) {
        return Some((2, signal));
    }
    if let Some(signal) = likely(path, name, inside, siblings) {
        return Some((3, signal));
    }
    (!is_default_name(name)).then_some((4, Signal::UserFolder))
}

/// The marks that make even a folder the user chose to tidy off limits.
pub(crate) fn judge_root(path: &Path, inside: Listing<'_>) -> Option<Signal> {
    certain(path, "", inside).filter(|s| {
        matches!(
            s,
            Signal::UserMark | Signal::Git | Signal::Venv | Signal::Cache
        )
    })
}

fn certain(path: &Path, name: &str, inside: Listing<'_>) -> Option<Signal> {
    let ext = names::extension(name);
    if inside.has_file(KEEP_FILE) && platform::first_line_is(&path.join(KEEP_FILE), KEEP_SIGNATURE)
    {
        return Some(Signal::UserMark);
    }
    if PACKAGE_EXTS.contains(&ext.as_str()) || platform::is_package(path) {
        return Some(Signal::Package);
    }
    if inside.has_dir(".git") || inside.has_file(".git") {
        return Some(Signal::Git);
    }
    if inside.has_file("pyvenv.cfg") {
        return Some(Signal::Venv);
    }
    if inside.has_file("CACHEDIR.TAG")
        && platform::first_line_is(&path.join("CACHEDIR.TAG"), CACHE_SIGNATURE)
    {
        return Some(Signal::Cache);
    }
    if inside.has_file(".nomedia") {
        return Some(Signal::NoMedia);
    }
    if ext == "noindex" || ext == "nosync" {
        return Some(Signal::NameMark);
    }
    inside.has_file("desktop.ini").then_some(Signal::Customized)
}

fn strong(inside: Listing<'_>, patterns: &[String]) -> Option<Signal> {
    if let Some(marker) = PROJECT_FILES.iter().find(|m| inside.has_file(m)) {
        return Some(Signal::Project {
            marker: (*marker).to_owned(),
        });
    }
    if let Some(ext) = PROJECT_EXTS.iter().find(|e| inside.has_ext(e)) {
        return Some(Signal::Project {
            marker: format!("*.{ext}"),
        });
    }
    if inside.has_dir("Assets") && inside.has_dir("ProjectSettings") {
        return Some(Signal::Project {
            marker: "ProjectSettings".into(),
        });
    }
    if inside.has_dir("steamapps") || (inside.has_ext("exe") && inside.has_ext("dll")) {
        return Some(Signal::AppInstall);
    }
    if VM_EXTS.iter().any(|e| inside.has_ext(e)) {
        return Some(Signal::VirtualMachine);
    }
    if inside.has_ext("lrcat") {
        return Some(Signal::Catalog);
    }
    patterns
        .iter()
        .find(|p| inside.files.iter().any(|f| matches_pattern(p, f)))
        .map(|p| Signal::Pattern { pattern: p.clone() })
}

fn likely(path: &Path, name: &str, inside: Listing<'_>, siblings: &[String]) -> Option<Signal> {
    if let Some(page) = saved_page_for(name, siblings) {
        return Some(Signal::SavedPage { page });
    }
    let archive = siblings.iter().find(|s| {
        crate::classify::by_extension(&names::extension(s)) == Some(crate::Kind::Archive)
            && s.split_at_checked(name.len()).is_some_and(|(start, rest)| {
                start.eq_ignore_ascii_case(name) && rest.starts_with('.')
            })
    });
    if let Some(archive) = archive {
        return Some(Signal::Archive {
            archive: archive.clone(),
        });
    }
    let visible: Vec<_> = inside
        .files
        .iter()
        .filter(|f| !f.starts_with('.'))
        .collect();
    if let [first, rest @ ..] = &*visible
        && !rest.is_empty()
        && let Some(tag) = platform::download_tag(&path.join(first))
        && rest
            .iter()
            .all(|f| platform::download_tag(&path.join(f)).as_ref() == Some(&tag))
    {
        return Some(Signal::SameDownload);
    }
    let packaged = visible.iter().any(|f| {
        let f = f.to_lowercase();
        f == "readme" || f.starts_with("readme.") || f == "setup.exe" || f == "install.exe"
    });
    packaged.then_some(Signal::Unzipped)
}

/// `Recipe_files` belongs to `Recipe.html` if that is next to it.
fn saved_page_for(folder: &str, siblings: &[String]) -> Option<String> {
    let stem = folder
        .strip_suffix("_files")
        .or_else(|| folder.strip_suffix(".files"))?;
    siblings
        .iter()
        .find(|s| page_stem(s) == Some(stem))
        .cloned()
}

/// `Recipe.html` belongs to `Recipe_files` if that is next to it.
pub(crate) fn has_page_folder(file: &str, dirs: &[String]) -> bool {
    page_stem(file).is_some_and(|stem| {
        dirs.iter().any(|d| {
            d.strip_suffix("_files")
                .or_else(|| d.strip_suffix(".files"))
                == Some(stem)
        })
    })
}

fn page_stem(file: &str) -> Option<&str> {
    let (stem, ext) = file.rsplit_once('.')?;
    matches!(ext.to_ascii_lowercase().as_str(), "html" | "htm" | "xhtml").then_some(stem)
}

/// A name the computer picked, such as "New folder (2)".
fn is_default_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    let base = lower.trim_end_matches(|c: char| c.is_ascii_digit() || " ()".contains(c));
    matches!(base, "new folder" | "untitled folder" | "untitled" | "")
}

/// `*` stands for anything; case is ignored.
fn matches_pattern(pattern: &str, name: &str) -> bool {
    let (pattern, name) = (pattern.to_lowercase(), name.to_lowercase());
    let mut parts = pattern.split('*');
    let first = parts.next().unwrap_or_default();
    let Some(mut rest) = name.strip_prefix(first) else {
        return false;
    };
    let mut parts: Vec<_> = parts.collect();
    let Some(last) = parts.pop() else {
        return rest.is_empty();
    };
    for part in parts {
        match rest.split_once(part) {
            Some((_, after)) => rest = after,
            None => return false,
        }
    }
    rest.ends_with(last)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn verdict(name: &str, files: &[&str], dirs: &[&str], siblings: &[&str]) -> Option<u8> {
        let own = |list: &[&str]| list.iter().map(ToString::to_string).collect::<Vec<_>>();
        let (files, dirs) = (own(files), own(dirs));
        let inside = Listing {
            files: &files,
            dirs: &dirs,
        };
        judge(
            Path::new("/x"),
            name,
            inside,
            &own(siblings),
            &["*.blend".into()],
        )
        .map(|v| v.0)
    }

    #[test]
    fn folders_with_a_purpose_are_never_piles() {
        assert_eq!(verdict("site", &[], &[".git"], &[]), Some(1));
        assert_eq!(verdict("worktree", &[".git"], &[], &[]), Some(1));
        assert_eq!(verdict("Photos.photoslibrary", &[], &[], &[]), Some(1));
        assert_eq!(verdict("env", &["pyvenv.cfg"], &[], &[]), Some(1));
        assert_eq!(verdict("icons", &["desktop.ini"], &[], &[]), Some(1));
        assert_eq!(verdict("New folder", &["package.json"], &[], &[]), Some(2));
        assert_eq!(
            verdict("game", &["Game.exe", "engine.dll"], &[], &[]),
            Some(2)
        );
        assert_eq!(
            verdict("Unity", &[], &["Assets", "ProjectSettings"], &[]),
            Some(2)
        );
        assert_eq!(verdict("New folder", &["cube.BLEND"], &[], &[]), Some(2));
        assert_eq!(verdict("photos", &["a.jpg"], &[], &["Photos.zip"]), Some(3));
        assert_eq!(verdict("a_files", &["x.css"], &[], &["a.html"]), Some(3));
        assert_eq!(verdict("font", &["README.txt"], &[], &[]), Some(3));
        assert_eq!(verdict("Japan trip 2024", &["a.jpg"], &[], &[]), Some(4));
        assert_eq!(verdict("mystery", &[], &[], &[]), Some(4));
    }

    #[test]
    fn only_default_names_are_piles() {
        for name in [
            "New folder",
            "New Folder (12)",
            "untitled folder 2",
            "Untitled",
        ] {
            assert_eq!(verdict(name, &["a.pdf", "b.jpg"], &[], &[]), None, "{name}");
        }
    }

    #[test]
    fn a_cache_tag_needs_its_signature() {
        // /x/CACHEDIR.TAG does not exist, so the name alone must not count.
        assert_eq!(verdict("New folder", &["CACHEDIR.TAG"], &[], &[]), None);
    }

    #[test]
    fn patterns() {
        assert!(matches_pattern("*.blend", "Cube.Blend"));
        assert!(matches_pattern("a*c*e", "abcde"));
        assert!(!matches_pattern("a*c", "abcd"));
        assert!(!matches_pattern("abc", "abcd"));
        assert!(!matches_pattern("ab*ba", "aba"));
    }
}
