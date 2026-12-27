//! Drives that are not the usual kind: FAT and exFAT make up file IDs and FAT
//! rounds times to two seconds; NTFS on Linux has rules of its own.
//!
//! ```sh
//! TORI_DRIVE=/mnt/fat cargo test -p tori-core --test it drives -- --ignored
//! ```

use crate::common::{go, request, undo_all};
use std::sync::Arc;
use tori_core::Engine;
use tori_fixtures::{contents, put, snapshot};

#[test]
#[ignore = "needs a drive to test on in TORI_DRIVE"]
fn a_drive_is_tidied_and_undone() {
    let mount = std::env::var_os("TORI_DRIVE").expect("set TORI_DRIVE");
    let dir = tempfile::tempdir_in(mount).unwrap();
    let data = tempfile::tempdir().unwrap();
    let root = dir.path().join("Stick");
    std::fs::create_dir(&root).unwrap();
    for i in 0..500 {
        put(&root, &format!("photo {i}.jpg"), i.to_string());
        put(&root, &format!("letter {i}.pdf"), i.to_string());
    }
    put(&root, "Images/PHOTO 1.JPG", "already there");
    let before = snapshot(&root);
    let mut engine = Engine::open(data.path()).unwrap();
    let plan = engine.preview(&request(&root), Arc::default()).unwrap();
    let (run, outcome) = go(&mut engine, &plan);
    assert_eq!((outcome.moved, outcome.failed), (1000, 0));
    assert_eq!(contents(&snapshot(&root)), contents(&before));
    let undone = undo_all(&mut engine, run);
    assert_eq!((undone.moved, undone.failed), (1000, 0));
    assert_eq!(snapshot(&root), before);
}
