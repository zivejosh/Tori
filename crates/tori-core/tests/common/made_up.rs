//! A scan that never touched a disk.

use std::collections::HashMap;
use std::sync::Arc;
use tori_core::{
    Collision, FileEntry, Fingerprint, PlanOptions, Protected, Root, Scan, by_extension,
};

pub(crate) const PRESET: &str = include_str!("../../presets/simple-by-type.toml");

pub(crate) fn scan(count: usize) -> Scan {
    let root = Arc::new(Root {
        path: "/home/someone/Downloads".into(),
        place: None,
        label: "Downloads".into(),
        dev: 1,
        sync_root: None,
    });
    let exts = ["pdf", "jpg", "mp4", "mp3", "zip", "docx", "png", "txt"];
    let files = exts.iter().cycle().take(count).enumerate();
    let files = files
        .map(|(i, ext)| {
            let name = format!("file {i}.{ext}");
            FileEntry {
                path: root.path.join(&name),
                name,
                root: root.clone(),
                fp: Fingerprint {
                    size: 1,
                    mtime_ns: 0,
                    id: i as u128,
                },
                added_ns: 0,
                kind: by_extension(ext).unwrap(),
                ext: (*ext).into(),
                taken: None,
            }
        })
        .collect();
    Scan {
        roots: vec![root],
        files,
        ..Scan::default()
    }
}

pub(crate) fn options() -> PlanOptions {
    PlanOptions {
        collision: Collision::Suffix,
        answers: HashMap::new(),
        choices: HashMap::new(),
        protected: Protected::default(),
        limit_paths: false,
        now_ns: 0,
    }
}
