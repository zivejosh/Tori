//! Whole runs on real (temporary) files.

use crate::common::{Lab, approve, go, undo_all};
use std::fs;
use std::sync::Arc;
use tori_core::*;
use tori_fixtures::{contents, put, snapshot};

#[test]
fn a_run_loses_nothing_and_undo_restores_everything() {
    let lab = Lab::awkward();
    let before = snapshot(&lab.root);
    let mut engine = lab.engine();
    let plan = lab.plan(&engine);
    assert_eq!(snapshot(&lab.root), before, "a preview changed something");

    let (run, outcome) = go(&mut engine, &plan);
    assert_eq!(
        (outcome.moved, outcome.failed),
        (plan.moves().len() as u64, 0)
    );
    let after = snapshot(&lab.root);
    assert_ne!(after, before);
    assert_eq!(contents(&after), contents(&before));

    let undone = undo_all(&mut engine, run);
    assert_eq!((undone.moved, undone.failed), (outcome.moved, 0));
    assert_eq!(snapshot(&lab.root), before);
    // Undoing twice does nothing.
    assert_eq!(undo_all(&mut engine, run).moved, 0);
}

#[test]
fn everything_lands_where_it_should() {
    let lab = Lab::awkward();
    let mut engine = lab.engine();
    let plan = lab.plan(&engine);
    go(&mut engine, &plan);
    let has = |p: &str| lab.root.join(p).exists();

    for path in [
        "Documents/tax-return-2025.pdf",
        "Documents/日本語のファイル.pdf",
        "Documents/scan.pdf",
        "Images/deep.jpg",
        "Images/mystery",
        "Videos/clip.mkv",
        "Music/song.mp3",
        "Archives/backup.tar.gz",
        "Installers/setup.exe",
        "Other/script.py",
        "Unsorted/notes",
        // Moved whole.
        "Images/photos/a.jpg",
        "Documents/Biology 101/week 1.pdf",
        // Left alone.
        ".hidden",
        "movie.mp4.part",
        "just-saved.docx",
        "Recipe.html",
        "Recipe_files/style.css",
        "my-site/logo.png",
        "env/pyvenv.cfg",
        "Old Game/game.exe",
        "Library.photoslibrary/database/Photos.sqlite",
        "cache/CACHEDIR.TAG",
        "Stuff/one.pdf",
        "Client work/brief.pdf",
    ] {
        assert!(has(path), "{path}");
    }
    // The name was taken by a different file; both survive.
    let read = |p: &str| fs::read_to_string(lab.root.join(p)).unwrap();
    assert_eq!(read("Documents/Resume.pdf"), "a different resume");
    assert_eq!(read("Documents/Resume (2).pdf"), "Resume.pdf");
}

#[cfg(unix)]
#[test]
fn links_are_moved_as_themselves_or_not_at_all() {
    use std::os::unix::fs::symlink;
    let lab = Lab::new();
    symlink(&lab.root, lab.root.join("loop")).unwrap();
    symlink("elsewhere", lab.root.join("relative")).unwrap();
    let mut engine = lab.engine();
    let mut request = lab.request();
    request.min_age = 0; // a link's own time cannot be set back
    let plan = engine.preview(&request, Arc::default()).unwrap();
    go(&mut engine, &plan);
    assert_eq!(
        fs::read_link(lab.root.join("Other/loop")).unwrap(),
        lab.root
    );
    assert!(lab.root.join("relative").is_symlink());
}

#[test]
fn a_file_named_like_a_new_folder_is_reported_in_the_preview() {
    let lab = Lab::new();
    put(&lab.root, "Images", "not a folder");
    put(&lab.root, "a.jpg", "a");
    let plan = lab.plan(&lab.engine());
    let blocked = Skip {
        path: lab.root.join("a.jpg"),
        reason: SkipReason::BlockedDestination,
    };
    assert_eq!(plan.skips(), [blocked]);
}

#[test]
fn a_second_run_has_nothing_to_do() {
    let lab = Lab::awkward();
    let mut engine = lab.engine();
    let plan = lab.plan(&engine);
    go(&mut engine, &plan);
    let again = lab.plan(&engine);
    assert_eq!(again.moves(), []);
}

#[test]
fn files_that_change_or_appear_after_the_preview_are_left_alone() {
    let lab = Lab::new();
    put(&lab.root, "edited.pdf", "old");
    put(&lab.root, "gone.pdf", "x");
    put(&lab.root, "raced.pdf", "mine");
    put(&lab.root, "fine.pdf", "x");
    let mut engine = lab.engine();
    let plan = lab.plan(&engine);
    fs::write(lab.root.join("edited.pdf"), "new text").unwrap();
    fs::remove_file(lab.root.join("gone.pdf")).unwrap();
    put(&lab.root, "Documents/raced.pdf", "theirs");
    let bus = Bus::default();
    let (_, outcome) = approve(
        &mut engine,
        &plan,
        Excluded::default(),
        &Control::default(),
        &bus,
    )
    .unwrap();
    assert_eq!((outcome.moved, outcome.failed), (1, 3));
    let why: Vec<_> = bus
        .drain()
        .problems
        .into_iter()
        .map(|p| (p.name, p.reason))
        .collect();
    assert!(why.contains(&("edited.pdf".into(), SkipReason::Changed)));
    assert!(why.contains(&("gone.pdf".into(), SkipReason::Missing)));
    assert!(why.contains(&("raced.pdf".into(), SkipReason::NameTaken)));
    assert_eq!(
        fs::read_to_string(lab.root.join("raced.pdf")).unwrap(),
        "mine"
    );
    assert_eq!(
        fs::read_to_string(lab.root.join("Documents/raced.pdf")).unwrap(),
        "theirs"
    );
}

#[test]
fn undo_reports_what_it_cannot_put_back() {
    let lab = Lab::new();
    for name in ["a.pdf", "b.pdf", "c.pdf", "d.jpg"] {
        put(&lab.root, name, name);
    }
    let mut engine = lab.engine();
    let plan = lab.plan(&engine);
    let run = go(&mut engine, &plan).0;
    fs::write(lab.root.join("Documents/a.pdf"), "edited since").unwrap();
    put(&lab.root, "b.pdf", "something new took the old name");

    // One folder first, then the rest.
    let images = UndoScope::Folder {
        label: "Stuff to sort/Images".into(),
    };
    let (_, o) = engine
        .undo(run, &images, &Control::default(), &Bus::default())
        .unwrap();
    assert_eq!((o.moved, o.failed), (1, 0));
    let o = undo_all(&mut engine, run);
    assert_eq!((o.moved, o.failed), (1, 2));
    let history = engine.history().unwrap();
    let first = history.iter().find(|r| r.id == run).unwrap();
    assert_eq!((first.moved, first.undone), (4, 2));
    let read = |p: &str| fs::read_to_string(lab.root.join(p)).unwrap();
    assert_eq!(read("Documents/a.pdf"), "edited since");
    assert_eq!(read("Documents/b.pdf"), "b.pdf");
    assert_eq!(read("b.pdf"), "something new took the old name");
    assert_eq!(read("c.pdf"), "c.pdf");
}

#[test]
fn one_file_can_be_undone_and_one_put_back_by_hand_is_not_moved_again() {
    let lab = Lab::new();
    for name in ["a.pdf", "b.pdf", "c.pdf"] {
        put(&lab.root, name, name);
    }
    let mut engine = lab.engine();
    let plan = lab.plan(&engine);
    let run = go(&mut engine, &plan).0;
    let id = engine.run_page(run, 0, 1).unwrap()[0].id;
    let (control, bus) = (Control::default(), Bus::default());
    let (undo, o) = engine
        .undo(run, &UndoScope::File { id }, &control, &bus)
        .unwrap();
    assert_eq!((o.moved, o.failed), (1, 0));
    assert_eq!(engine.run_page(undo, 0, 1).unwrap()[0].reason, Reason::Undo);

    let left: Vec<_> = ["a.pdf", "b.pdf", "c.pdf"]
        .into_iter()
        .filter(|name| !lab.root.join(name).exists())
        .collect();
    assert_eq!(left.len(), 2);
    let by_hand = lab.root.join("Documents").join(left[0]);
    fs::rename(by_hand, lab.root.join(left[0])).unwrap();
    let o = undo_all(&mut engine, run);
    assert_eq!((o.moved, o.failed), (1, 0));
    let history = engine.history().unwrap();
    assert_eq!(history.iter().find(|r| r.id == run).unwrap().undone, 3);
}

#[test]
fn undo_recreates_a_folder_that_is_gone_and_returns_folders_that_grew() {
    let lab = Lab::new();
    put(&lab.root, "New folder/a.pdf", "a");
    put(&lab.root, "Trip/1.jpg", "1");
    let mut engine = lab.engine();
    let plan = lab.plan(&engine);
    let run = go(&mut engine, &plan).0;
    fs::remove_dir(lab.root.join("New folder")).unwrap();
    put(&lab.root, "Images/Trip/2.jpg", "added later");
    assert_eq!(undo_all(&mut engine, run).failed, 0);
    assert!(lab.root.join("New folder/a.pdf").exists());
    assert!(lab.root.join("Trip/2.jpg").exists());
}

#[test]
fn unticked_things_stay() {
    let lab = Lab::new();
    for name in ["a.pdf", "b.pdf", "c.jpg", "d.mp3", "New folder/e.zip"] {
        put(&lab.root, name, name);
    }
    let mut engine = lab.engine();
    let plan = lab.plan(&engine);
    let a = plan
        .moves()
        .iter()
        .find(|m| m.src.ends_with("a.pdf"))
        .unwrap()
        .id;
    let excluded = Excluded {
        groups: [("Stuff to sort/Images".to_string(), "Images".to_string())].into(),
        sources: ["Stuff to sort/New folder".to_string()].into(),
        moves: [a].into(),
    };
    approve(
        &mut engine,
        &plan,
        excluded,
        &Control::default(),
        &Bus::default(),
    )
    .unwrap();
    for stays in ["a.pdf", "c.jpg", "New folder/e.zip"] {
        assert!(lab.root.join(stays).exists(), "{stays}");
    }
    for moved in ["Documents/b.pdf", "Music/d.mp3"] {
        assert!(lab.root.join(moved).exists(), "{moved}");
    }
}

#[test]
fn folder_choices_and_redirects() {
    let lab = Lab::new();
    put(&lab.root, "Trip/1.jpg", "1");
    put(&lab.root, "Papers/a.pdf", "a");
    put(&lab.root, "code/package.json", "{}");
    put(&lab.root, "code/readme.pdf", "r");
    put(&lab.root, "loose.pdf", "l");
    let mut engine = lab.engine();
    let mut request = lab.request();
    let at = |name: &str| lab.root.join(name);
    request
        .choices
        .insert(at("Trip"), UnitChoice::SortFiles { confirmed: false });
    request.choices.insert(
        at("Papers"),
        UnitChoice::MoveTo {
            to: "Work/2026".into(),
        },
    );
    request
        .choices
        .insert(at("code"), UnitChoice::SortFiles { confirmed: false });
    request
        .redirects
        .insert("Documents".into(), "Paperwork".into());
    let plan = engine.preview(&request, Arc::default()).unwrap();
    go(&mut engine, &plan);
    assert!(at("Images/1.jpg").exists());
    assert!(at("Work/2026/Papers/a.pdf").exists());
    assert!(
        at("code/readme.pdf").exists(),
        "a project needs a confirmed choice"
    );
    assert!(at("Paperwork/loose.pdf").exists());

    request
        .choices
        .insert(at("code"), UnitChoice::SortFiles { confirmed: true });
    let plan = engine.preview(&request, Arc::default()).unwrap();
    assert!(
        plan.moves()
            .iter()
            .any(|m| m.src.ends_with("code/readme.pdf"))
    );

    for bad in ["../outside", "/etc", "{downloads}/../x"] {
        request.redirects.insert("Documents".into(), bad.into());
        assert!(engine.preview(&request, Arc::default()).is_err(), "{bad}");
    }
}

#[test]
fn name_clashes_can_be_skipped_or_asked_about() {
    let lab = Lab::new();
    put(&lab.root, "a.pdf", "new");
    put(&lab.root, "Documents/A.PDF", "old");
    let engine = lab.engine();
    for (collision, reason) in [
        (Collision::Skip, SkipReason::NameTaken),
        (Collision::Ask, SkipReason::NeedsChoice),
    ] {
        let mut request = lab.request();
        request.collision = collision;
        let plan = engine.preview(&request, Arc::default()).unwrap();
        assert_eq!(plan.moves(), []);
        assert_eq!(plan.skips()[0].reason, reason);
        request
            .answers
            .insert(lab.root.join("a.pdf"), Collision::Suffix);
        let plan = engine.preview(&request, Arc::default()).unwrap();
        assert!(plan.moves()[0].dst.ends_with("Documents/a (2).pdf"));
    }
}

#[test]
fn folders_marked_keep_together_stay_marked_after_a_rename() {
    let lab = Lab::new();
    put(&lab.root, "Trip/1.jpg", "1");
    put(&lab.root, "New folder/2.jpg", "2");
    let engine = lab.engine();
    engine.keep_together(&lab.root.join("Trip"), false).unwrap();
    engine
        .keep_together(&lab.root.join("New folder"), true)
        .unwrap();
    fs::rename(lab.root.join("Trip"), lab.root.join("Journey")).unwrap();
    let plan = lab.plan(&engine);
    assert_eq!(plan.moves(), []);
    assert!(
        plan.units()
            .iter()
            .all(|u| u.unit.signal == Signal::UserMark)
    );
    // The marker file works on a computer that has never seen this folder.
    let elsewhere = Engine::open(&lab.dir.path().join("other data")).unwrap();
    let plan = lab.plan(&elsewhere);
    let marked = plan
        .units()
        .iter()
        .find(|u| u.unit.name == "New folder")
        .unwrap();
    assert_eq!(marked.unit.signal, Signal::UserMark);
}

#[test]
fn photos_go_by_the_camera_date_then_the_file_date() {
    let lab = Lab::new();
    // The smallest TIFF with DateTimeOriginal = 2019:07:04.
    let mut tiff = b"II*\0\x08\0\0\0\x01\0\x69\x87\x04\0\x01\0\0\0\x1a\0\0\0\0\0\0\0".to_vec();
    tiff.extend(b"\x01\0\x03\x90\x02\0\x14\0\0\0\x2c\0\0\0\0\0\0\0");
    tiff.extend(b"2019:07:04 10:00:00\0");
    put(&lab.root, "holiday.tif", tiff);
    put(&lab.root, "no-exif.jpg", "x");
    let dead_clock = put(&lab.root, "old.jpg", "x");
    fs::File::options()
        .write(true)
        .open(dead_clock)
        .unwrap()
        .set_modified(std::time::UNIX_EPOCH)
        .unwrap();
    put(&lab.root, "letter.pdf", "x");
    let mut request = lab.request();
    request.preset = "photos-by-date".into();
    let plan = lab.engine().preview(&request, Arc::default()).unwrap();
    let to = |name: &str| {
        plan.moves()
            .iter()
            .find(|m| m.src.ends_with(name))
            .map(|m| m.to.replace("Stuff to sort/", ""))
    };
    assert_eq!(to("holiday.tif").unwrap(), "Pictures/2019/2019-07");
    assert!(to("no-exif.jpg").unwrap().starts_with("Pictures/20"));
    assert_eq!(to("old.jpg").unwrap(), "Pictures/No date");
    assert_eq!(to("letter.pdf"), None);
}

#[test]
fn photos_a_lightroom_catalog_points_to_stay_put() {
    let lab = Lab::new();
    put(&lab.root, "New folder/tracked.jpg", "x");
    put(&lab.root, "Trip/tracked.jpg", "x");
    put(&lab.root, "free.jpg", "x");
    let catalog = lab.root.join("main.lrcat");
    let db = rusqlite::Connection::open(&catalog).unwrap();
    db.execute_batch("CREATE TABLE AgLibraryRootFolder (absolutePath TEXT)")
        .unwrap();
    for name in ["New folder", "Trip"] {
        let path = lab.root.join(name);
        db.execute(
            "INSERT INTO AgLibraryRootFolder VALUES (?1)",
            [path.to_str().unwrap()],
        )
        .unwrap();
    }
    drop(db);
    let plan = lab.plan(&lab.engine());
    let moving: Vec<_> = plan
        .moves()
        .iter()
        .map(|m| m.src.file_name().unwrap())
        .collect();
    assert_eq!(moving, ["free.jpg"]);
}

#[test]
fn projects_and_broad_folders_cannot_be_tidied() {
    let lab = Lab::new();
    put(&lab.root, "repo/.git/HEAD", "x");
    put(&lab.root, "repo/docs/a.pdf", "x");
    let engine = lab.engine();
    let try_it =
        |path: &std::path::Path| engine.preview(&crate::common::request(path), Arc::default());
    assert!(try_it(&lab.root.join("repo/docs")).is_err());
    assert!(try_it(std::path::Path::new("/")).is_err());
    assert!(try_it(&lab.root.join("missing")).is_err());
    // The repository itself is one unit, so nothing in it moves.
    let plan = try_it(&lab.root.join("repo")).unwrap();
    assert_eq!(plan.moves(), []);
    assert_eq!(plan.units()[0].unit.signal, Signal::Git);
}

#[cfg(unix)]
#[test]
fn a_link_in_place_of_a_destination_is_not_followed() {
    let lab = Lab::new();
    put(&lab.root, "a.pdf", "a");
    let outside = lab.dir.path().join("outside");
    fs::create_dir(&outside).unwrap();
    std::os::unix::fs::symlink(&outside, lab.root.join("Documents")).unwrap();
    let mut engine = lab.engine();
    let plan = lab.plan(&engine);
    go(&mut engine, &plan);
    assert!(lab.root.join("a.pdf").exists());
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
}

#[cfg(target_os = "linux")]
#[test]
fn a_file_another_program_has_open_is_left_alone() {
    let lab = Lab::new();
    let path = put(&lab.root, "open.pdf", "x");
    let mut engine = lab.engine();
    let plan = lab.plan(&engine);
    let mut holder = std::process::Command::new("sleep")
        .arg("30")
        .stdin(fs::File::open(&path).unwrap())
        .spawn()
        .unwrap();
    let bus = Bus::default();
    approve(
        &mut engine,
        &plan,
        Excluded::default(),
        &Control::default(),
        &bus,
    )
    .unwrap();
    holder.kill().unwrap();
    holder.wait().unwrap();
    let reason = &bus.drain().problems[0].reason;
    assert_eq!(
        *reason,
        SkipReason::InUse {
            app: Some("sleep".into())
        }
    );
}

#[test]
fn only_one_run_at_a_time_and_cancel_stops_cleanly() {
    let lab = Lab::new();
    tori_fixtures::large(&lab.root, 2000);
    let before = snapshot(&lab.root);
    let mut engine = lab.engine();
    let plan = lab.plan(&engine);
    let control = Control::default();
    control.pause();
    std::thread::scope(|scope| {
        let running = scope.spawn(|| {
            approve(
                &mut engine,
                &plan,
                Excluded::default(),
                &control,
                &Bus::default(),
            )
            .unwrap()
        });
        while !lab.data().join("run.lock").exists() {
            std::thread::yield_now();
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
        let mut second = lab.engine();
        let refused = approve(
            &mut second,
            &plan,
            Excluded::default(),
            &control,
            &Bus::default(),
        );
        assert!(matches!(refused, Err(Error::Busy)));
        control.resume();
        std::thread::sleep(std::time::Duration::from_millis(5));
        control.cancel();
        assert!(running.join().unwrap().1.cancelled);
    });
    assert_eq!(contents(&snapshot(&lab.root)), contents(&before));
    let run = engine.history().unwrap()[0].id;
    assert_eq!(engine.history().unwrap()[0].state, RunState::Cancelled);
    undo_all(&mut engine, run);
    assert_eq!(snapshot(&lab.root), before);
}

#[test]
fn a_structure_people_make_themselves_sorts_and_undoes() {
    let lab = Lab::awkward();
    let before = snapshot(&lab.root);
    let mut engine = lab.engine();
    let folder = |path: &str, split, when| Folder {
        place: Place::Documents,
        path: path.into(),
        split,
        when,
    };
    let word = When {
        name_contains: vec!["resume".into(), "TAX".into()],
        ..When::default()
    };
    let documents = When {
        kind: vec![Kind::Document],
        ..When::default()
    };
    let photos = When {
        kind: vec![Kind::Image],
        ..When::default()
    };
    let mut mine = Structure {
        id: String::new(),
        name: "Mine".into(),
        folders: vec![
            folder("Important", Split::None, word),
            folder("Paper", Split::Type, documents),
            folder("Photos", Split::Year, photos),
        ],
        leave_rest: true,
    };
    let id = engine.save_structure(mine.clone()).unwrap();
    assert!(
        engine.save_structure(mine.clone()).is_err(),
        "two with one name"
    );
    mine.id = id.clone();
    assert_eq!(engine.save_structure(mine).unwrap(), id);
    assert_eq!(engine.structures().unwrap().len(), 1);

    let mut request = lab.request();
    request.preset = id.clone();
    let plan = engine.preview(&request, Arc::default()).unwrap();
    let (run, outcome) = go(&mut engine, &plan);
    assert_eq!(outcome.failed, 0);
    for path in [
        "Important/Resume.pdf",
        "Important/tax-return-2025.pdf",
        "Paper/pdf/scan.pdf",
    ] {
        assert!(lab.root.join(path).exists(), "{path}");
    }
    assert!(!lab.root.join("photo.jpg").exists());
    assert!(
        lab.root.join("song.mp3").exists(),
        "fits nothing, so it stays"
    );
    assert_eq!(contents(&snapshot(&lab.root)), contents(&before));

    // Undo does not need the structure any more.
    engine.delete_structure(&id).unwrap();
    assert!(engine.preview(&request, Arc::default()).is_err());
    undo_all(&mut engine, run);
    assert_eq!(snapshot(&lab.root), before);
}

#[test]
fn a_summary_counts_what_moved_and_what_was_skipped() {
    let lab = Lab::new();
    for name in ["a.pdf", "b.pdf", "c.pdf", "d.jpg"] {
        put(&lab.root, name, name);
    }
    put(&lab.root, "Documents/a.pdf", "already there");
    let mut engine = lab.engine();
    let mut request = lab.request();
    request.collision = Collision::Skip;
    let plan = engine.preview(&request, Arc::default()).unwrap();
    let (run, _) = go(&mut engine, &plan);
    let summary = engine.run_summary(run).unwrap();
    let folders = [("Documents", 2), ("Images", 1)];
    assert_eq!(
        summary.folders,
        folders.map(|(name, count)| (format!("Stuff to sort/{name}"), count))
    );
    assert_eq!(summary.skips, [(SkipReason::NameTaken, 1)]);
}
