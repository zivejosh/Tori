//! Walk the chosen folders and describe what is there. Reads only.

use crate::classify;
use crate::model::{
    Contents, FileEntry, Kind, Root, Scan, Signal, Skip, SkipReason, Unit, UnitChoice,
};
use crate::names;
use crate::platform::{self, Stat};
use crate::protect::Protected;
use crate::rules::{RuleSet, Template};
use crate::units::{self, Listing};
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tori_sys::What;

pub(crate) struct ScanOptions {
    pub(crate) protected: Protected,
    /// The user's own folders. Left alone when met inside another folder.
    pub(crate) places: Vec<PathBuf>,
    /// Folders the user asked to always keep together, by path and by file ID.
    pub(crate) keep_paths: HashSet<PathBuf>,
    pub(crate) keep_ids: HashSet<u128>,
    pub(crate) patterns: Vec<String>,
    pub(crate) choices: HashMap<PathBuf, UnitChoice>,
    /// Files changed more recently than this are left alone.
    pub(crate) min_age: Duration,
    /// Files seen so far, for a progress display.
    pub(crate) seen: Arc<AtomicU64>,
}

/// Files a program is still writing.
const PARTIAL_EXTS: &[&str] = &[
    "crdownload",
    "part",
    "download",
    "partial",
    "opdownload",
    "!ut",
];
/// Give up on understanding a folder with more entries than this.
const MAX_UNIT_ENTRIES: usize = 100_000;

struct Walk {
    opts: ScanOptions,
    roots: Vec<Arc<Root>>,
    /// Every folder the structure itself uses.
    destinations: Vec<Template>,
    now_ns: i64,
}

#[derive(Default)]
struct Found {
    files: Vec<FileEntry>,
    units: Vec<Unit>,
    skips: Vec<Skip>,
    occupied: HashMap<PathBuf, HashSet<String>>,
    catalogs: Vec<PathBuf>,
}

impl Found {
    fn skip(&mut self, path: impl Into<PathBuf>, reason: SkipReason) {
        let path = path.into();
        self.skips.push(Skip { path, reason });
    }
}

pub(crate) fn scan(roots: Vec<Root>, rules: &RuleSet, opts: ScanOptions) -> Scan {
    if let Err(e) = tori_sys::leave_cloud_files_remote() {
        tracing::warn!(kind = ?e.kind(), "could not turn off cloud downloads for the scan");
    }
    let mut destinations: Vec<Template> = rules
        .all_folders()
        .flat_map(|r| [r.to.clone(), r.otherwise.clone()])
        .collect();
    destinations.extend(opts.choices.values().filter_map(|c| match c {
        UnitChoice::MoveTo { to } => Template::parse(to).ok(),
        _ => None,
    }));
    let walk = Walk {
        opts,
        roots: roots.into_iter().map(Arc::new).collect(),
        destinations,
        now_ns: crate::now_ns(),
    };
    let mut found = Found::default();
    for root in &walk.roots {
        walk.walk_root(root, &mut found);
    }

    // Opening files, unlike listing folders, is worth sharing out.
    found.files.par_iter_mut().for_each(|f| {
        if f.kind == Kind::Unknown {
            f.kind = classify::by_content(&f.path);
        }
        if f.kind == Kind::Image && rules.needs_dates() {
            f.taken = classify::photo_date(&f.path, f.fp.mtime_ns);
        }
    });
    protect_catalogs(&mut found);
    found.units.par_iter_mut().for_each(|unit| {
        let picked = matches!(
            walk.opts.choices.get(&unit.path),
            Some(UnitChoice::MoveTo { .. })
        );
        if unit.level > 2 || picked {
            inspect(&walk, unit);
        }
    });

    // Folders list their contents in any order; make the result the same every time.
    found.files.sort_by(|a, b| a.path.cmp(&b.path));
    found.units.sort_by(|a, b| a.path.cmp(&b.path));
    found.skips.sort_by(|a, b| a.path.cmp(&b.path));
    Scan {
        roots: walk.roots,
        files: found.files,
        units: found.units,
        skips: found.skips,
        occupied: found.occupied,
    }
}

/// What a folder directly contains.
#[derive(Default)]
struct Names {
    files: Vec<String>,
    dirs: Vec<String>,
    /// Names that are not valid Unicode. Never looked up by a repaired name,
    /// which could be the name of another file.
    unreadable: Vec<PathBuf>,
}

impl Names {
    /// All or nothing: with part of the list missing, a project could look like
    /// a pile.
    fn read(dir: &Path) -> io::Result<Names> {
        let mut names = Names::default();
        for child in std::fs::read_dir(dir)? {
            let child = child?;
            match child.file_name().into_string() {
                Ok(name) if child.file_type()?.is_dir() => names.dirs.push(name),
                Ok(name) => names.files.push(name),
                Err(_) => names.unreadable.push(child.path()),
            }
        }
        // Each disk lists a folder in its own order. What people are shown
        // should not depend on that.
        names.files.sort_unstable();
        names.dirs.sort_unstable();
        names.unreadable.sort_unstable();
        Ok(names)
    }

    fn listing(&self) -> Listing<'_> {
        Listing {
            files: &self.files,
            dirs: &self.dirs,
        }
    }
}

impl Walk {
    fn walk_root(&self, root: &Arc<Root>, found: &mut Found) {
        // Each folder comes with the files next to it.
        let mut pending: Vec<(PathBuf, Arc<Vec<String>>)> =
            vec![(root.path.clone(), Arc::default())];
        while let Some((dir, siblings)) = pending.pop() {
            let Ok(names) = Names::read(&dir) else {
                found.skip(dir, SkipReason::NoAccess);
                continue;
            };
            let onward = self.visit(root, &dir, &siblings, &names, found);
            let files = Arc::new(names.files);
            pending.extend(onward.into_iter().map(|d| (dir.join(d), files.clone())));
        }
    }

    /// Deal with one folder. Returns the subfolders to go into.
    fn visit(
        &self,
        root: &Arc<Root>,
        path: &Path,
        siblings: &[String],
        names: &Names,
        found: &mut Found,
    ) -> Vec<String> {
        let is_root = path == root.path;
        if !is_root && self.is_destination(root, path) {
            note_names(path, names, found);
            let onward = |d: &&String| self.is_destination(root, &path.join(d));
            return names.dirs.iter().filter(onward).cloned().collect();
        }

        let Ok(stat) = platform::stat(path) else {
            found.skip(path, SkipReason::NoAccess);
            return vec![];
        };
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        if let Some((level, signal)) = self.verdict(path, &name, is_root, siblings, names, &stat) {
            let sample = names.dirs.iter().chain(&names.files).take(8).cloned();
            let contents = Contents {
                sample: sample.collect(),
                ..Contents::default()
            };
            let is_catalog = |f: &&String| names::extension(f) == "lrcat";
            let catalogs = names.files.iter().filter(is_catalog);
            found.catalogs.extend(catalogs.map(|c| path.join(c)));
            found.units.push(Unit {
                path: path.into(),
                name,
                root: root.clone(),
                level,
                signal,
                fp: stat.fp,
                contents,
            });
            return vec![];
        }

        note_names(path, names, found);
        self.sort_pile(root, path, names, stat.dev, found)
    }

    /// Whether to keep a folder whole, and why.
    fn verdict(
        &self,
        path: &Path,
        name: &str,
        is_root: bool,
        siblings: &[String],
        names: &Names,
        stat: &Stat,
    ) -> Option<(u8, Signal)> {
        let inside = names.listing();
        let verdict = if is_root {
            units::judge_root(path, inside).map(|signal| (1, signal))
        } else if self.opts.keep_paths.contains(path) || self.opts.keep_ids.contains(&stat.fp.id) {
            Some((1, Signal::UserMark))
        } else {
            units::judge(path, name, inside, siblings, &self.opts.patterns)
        };
        match (self.opts.choices.get(path), verdict) {
            (Some(UnitChoice::SortFiles { confirmed: true }), _) => None,
            (Some(UnitChoice::SortFiles { .. }), Some((level, _))) if level > 2 => None,
            (Some(UnitChoice::Leave | UnitChoice::MoveTo { .. }), None) => {
                Some((4, Signal::UserFolder))
            }
            (_, verdict) => verdict,
        }
    }

    fn sort_pile(
        &self,
        root: &Arc<Root>,
        path: &Path,
        names: &Names,
        dev: u64,
        found: &mut Found,
    ) -> Vec<String> {
        for path in &names.unreadable {
            found.skip(path, SkipReason::UnreadableName);
        }
        let mut onward = Vec::new();
        for name in &names.dirs {
            let child = path.join(name);
            match self.check_dir(&child, name, dev) {
                Ok(true) => onward.push(name.clone()),
                Ok(false) => {}
                Err(reason) => found.skip(child, reason),
            }
        }
        for name in &names.files {
            let child = path.join(name);
            let ext = names::extension(name);
            if ext == "lrcat" {
                found.catalogs.push(child.clone());
            }
            match self.check_file(&child, name, names, dev) {
                Err(reason) => found.skip(child, reason),
                Ok(stat) => found.files.push(FileEntry {
                    path: child,
                    name: name.clone(),
                    root: root.clone(),
                    fp: stat.fp,
                    added_ns: stat.added_ns,
                    kind: if stat.what == What::Symlink {
                        Kind::Other
                    } else {
                        // Unknown for now; the content decides later.
                        classify::by_extension(&ext).unwrap_or(Kind::Unknown)
                    },
                    ext,
                    taken: None,
                }),
            }
        }
        self.opts
            .seen
            .fetch_add(names.files.len() as u64, Ordering::Relaxed);
        onward
    }

    /// Whether to go into a subfolder, or why not.
    fn check_dir(&self, path: &Path, name: &str, dev: u64) -> Result<bool, SkipReason> {
        if self.opts.places.iter().any(|p| p == path) || self.roots.iter().any(|r| r.path == path) {
            return Ok(false);
        }
        let stat = platform::stat(path).map_err(|e| platform::explain(&e))?;
        self.check_common(path, name, &stat, dev)?;
        if PARTIAL_EXTS.contains(&names::extension(name).as_str()) {
            return Err(SkipReason::Downloading);
        }
        Ok(true)
    }

    fn check_file(
        &self,
        path: &Path,
        name: &str,
        beside: &Names,
        dev: u64,
    ) -> Result<Stat, SkipReason> {
        let stat = platform::stat(path).map_err(|e| platform::explain(&e))?;
        self.check_common(path, name, &stat, dev)?;
        self.check_settled(name, &stat, &beside.files)?;
        if names::extension(name) == "lrcat" {
            return Err(SkipReason::InCatalog);
        }
        if stat.what == What::Symlink {
            // Moved as itself, unless that would leave it pointing nowhere.
            return match std::fs::read_link(path) {
                Ok(target) if target.is_absolute() => Ok(stat),
                _ => Err(SkipReason::RelativeLink),
            };
        }
        if stat.what != What::File {
            return Err(SkipReason::Special);
        }
        if units::has_page_folder(name, &beside.dirs) {
            return Err(SkipReason::SavedPage);
        }
        Ok(stat)
    }

    fn check_common(
        &self,
        path: &Path,
        name: &str,
        stat: &Stat,
        dev: u64,
    ) -> Result<(), SkipReason> {
        if name.starts_with('.') || stat.hidden {
            return Err(SkipReason::Hidden);
        }
        if self.opts.protected.is_system(path) {
            return Err(SkipReason::Protected);
        }
        if self.opts.protected.is_user(path) {
            return Err(SkipReason::UserProtected);
        }
        if stat.dev != dev {
            return Err(SkipReason::OtherDrive);
        }
        if stat.cloud_only {
            return Err(SkipReason::CloudOnly);
        }
        Ok(())
    }

    /// Not a download in progress, and not changed in the last few minutes.
    fn check_settled(&self, name: &str, stat: &Stat, beside: &[String]) -> Result<(), SkipReason> {
        let partner = |ext: &str| {
            beside
                .iter()
                .any(|b| b.strip_prefix(name).and_then(|rest| rest.strip_prefix('.')) == Some(ext))
        };
        let ext = names::extension(name);
        // Firefox keeps an empty photo.zip next to photo.zip.part.
        if PARTIAL_EXTS.contains(&ext.as_str())
            || stat.fp.size == 0 && PARTIAL_EXTS.iter().any(|e| partner(e))
        {
            return Err(SkipReason::Downloading);
        }
        let age = self.now_ns.saturating_sub(stat.fp.mtime_ns);
        if age >= 0 && u128::from(age.cast_unsigned()) < self.opts.min_age.as_nanos() {
            return Err(SkipReason::JustChanged);
        }
        Ok(())
    }

    /// Whether this is a folder the structure itself sorts into.
    fn is_destination(&self, root: &Root, path: &Path) -> bool {
        let Ok(rel) = path.strip_prefix(&root.path) else {
            return false;
        };
        let Some(parts) = rel.iter().map(|p| p.to_str()).collect::<Option<Vec<_>>>() else {
            return false;
        };
        self.destinations
            .iter()
            .any(|t| (t.place.is_none() || t.place == root.place) && t.leads_through(&parts))
    }
}

fn note_names(path: &Path, names: &Names, found: &mut Found) {
    let lossy = names.unreadable.iter().filter_map(|p| p.file_name());
    let keys = names
        .files
        .iter()
        .chain(&names.dirs)
        .map(|n| names::key(n))
        .chain(lossy.map(|n| names::key(&n.to_string_lossy())))
        .collect();
    found.occupied.insert(path.into(), keys);
}

/// Look through a unit to see what it holds and whether it can move.
fn inspect(walk: &Walk, unit: &mut Unit) {
    let mut kinds: HashMap<Kind, u64> = HashMap::new();
    let mut entries = 0;
    let mut contents = Contents {
        sample: std::mem::take(&mut unit.contents.sample),
        ..Contents::default()
    };
    let mut pending = vec![unit.path.clone()];
    while let Some(dir) = pending.pop() {
        let Ok(names) = Names::read(&dir) else {
            contents.block(SkipReason::NoAccess);
            continue;
        };
        entries += names.files.len() + names.dirs.len() + names.unreadable.len();
        if entries > MAX_UNIT_ENTRIES {
            contents.block(SkipReason::TooBigToCheck);
            break;
        }
        if dir != unit.path {
            let name = dir.file_name().unwrap_or_default().to_string_lossy();
            if units::judge(&dir, &name, names.listing(), &[], &walk.opts.patterns)
                .is_some_and(|(level, _)| level <= 2)
            {
                contents.block(SkipReason::HasProjectInside);
            }
        }
        // Inside a folder that moves whole, a name's encoding does not matter.
        let readable = names.dirs.iter().chain(&names.files).map(|n| dir.join(n));
        for path in readable.chain(names.unreadable.iter().cloned()) {
            let Ok(stat) = platform::stat(&path) else {
                contents.block(SkipReason::NoAccess);
                continue;
            };
            if stat.dev != unit.root.dev {
                contents.block(SkipReason::OtherDrive);
            }
            if stat.cloud_only {
                contents.block(SkipReason::CloudOnly);
            }
            if stat.what == What::Symlink {
                contents.block(SkipReason::HasLinksInside);
            } else if stat.is_dir() {
                pending.push(path);
            } else {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                if let Err(reason) = walk.check_settled(&name, &stat, &[]) {
                    contents.block(reason);
                }
                contents.files += 1;
                contents.bytes += stat.fp.size;
                if !name.starts_with('.') {
                    let ext = names::extension(&name);
                    let kind = classify::by_extension(&ext).unwrap_or(Kind::Unknown);
                    *kinds.entry(kind).or_default() += 1;
                }
            }
        }
    }
    let total: u64 = kinds.values().sum();
    contents.theme = kinds
        .into_iter()
        .find(|(_, n)| n * 5 >= total * 4)
        .map(|(kind, _)| kind);
    unit.contents = contents;
}

impl Contents {
    /// The first reason found is the one shown.
    fn block(&mut self, reason: SkipReason) {
        self.blocker.get_or_insert(reason);
    }
}

/// Photo catalogs remember where each photo is, so keep those photos put.
fn protect_catalogs(found: &mut Found) {
    let folders: Vec<PathBuf> = found
        .catalogs
        .iter()
        .flat_map(|c| catalog_folders(c))
        .collect();
    if folders.is_empty() {
        return;
    }
    let tracked = |path: &Path| folders.iter().any(|f| path.starts_with(f));
    let (kept, free) = std::mem::take(&mut found.files)
        .into_iter()
        .partition(|f| tracked(&f.path));
    found.files = free;
    let kept: Vec<FileEntry> = kept;
    found.skips.extend(kept.into_iter().map(|f| Skip {
        path: f.path,
        reason: SkipReason::InCatalog,
    }));
    for unit in &mut found.units {
        if unit.level > 2
            && (tracked(&unit.path) || folders.iter().any(|f| f.starts_with(&unit.path)))
        {
            unit.level = 2;
            unit.signal = Signal::InCatalog;
        }
    }
}

/// The folders a Lightroom catalog points to.
fn catalog_folders(catalog: &Path) -> Vec<PathBuf> {
    use rusqlite::{Connection, OpenFlags};
    let read = || -> rusqlite::Result<Vec<String>> {
        let db = Connection::open_with_flags(catalog, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let mut rows = db.prepare("SELECT absolutePath FROM AgLibraryRootFolder")?;
        rows.query_map([], |r| r.get(0))?.collect()
    };
    match read() {
        Ok(paths) => paths
            .into_iter()
            .map(|p| dunce::canonicalize(&p).unwrap_or_else(|_| p.into()))
            .collect(),
        // Unreadable, perhaps open in Lightroom: assume it covers its own folder.
        Err(_) => catalog
            .parent()
            .map(Path::to_path_buf)
            .into_iter()
            .collect(),
    }
}
