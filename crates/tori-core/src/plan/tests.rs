use super::*;
use crate::custom::{Folder, Split, Structure};
use crate::model::{Contents, Place};
use crate::preset::built_in;
use crate::rules::When;
use proptest::prelude::*;
use std::collections::BTreeSet;
use std::sync::Arc;

#[test]
fn a_trial_counts_and_names_the_folder_that_wins() {
    let folder = |when| Folder {
        place: Place::Documents,
        path: "x".into(),
        split: Split::None,
        when,
    };
    let has = |word: &str| When {
        name_contains: vec![word.into()],
        ..When::default()
    };
    let rules = Structure {
        id: String::new(),
        name: "Mine".into(),
        folders: vec![folder(has("a")), folder(has("b"))],
        leave_rest: true,
    }
    .to_rules()
    .unwrap();
    let root = Arc::new(Root {
        path: "/r".into(),
        place: None,
        label: "r".into(),
        dev: 0,
        sync_root: None,
    });
    let file = |name: &str| FileEntry {
        path: format!("/r/{name}").into(),
        name: name.into(),
        root: root.clone(),
        fp: Fingerprint {
            size: 0,
            mtime_ns: 0,
            id: 0,
        },
        added_ns: 0,
        kind: Kind::Other,
        ext: String::new(),
        taken: None,
    };
    let files = ["a", "ab", "b", "c"].map(file).to_vec();
    let scan = Scan {
        roots: vec![root],
        files,
        ..Scan::default()
    };
    let trial = try_out(&scan, &rules, 0);
    let counts: Vec<_> = trial
        .folders
        .iter()
        .map(|f| (f.count, f.taken, f.taken_by))
        .collect();
    assert_eq!(counts, [(2, 0, None), (1, 1, Some(0))]);
    assert_eq!(trial.rest, 1);
}

fn name() -> impl Strategy<Value = String> {
    // Few distinct names, so that they clash often.
    let stem = prop_oneof![
        "[abAB]",
        "Images|images|Other|2024|x \\(2\\)|é|e\u{301}|É",
        "CON|nul|COM1|x\\.|x ",
        "\\PC{1,90}",
        "[a-z]{200,250}",
    ];
    // What separates folders or drives cannot be in the name of a real file.
    let never: &[char] = if cfg!(windows) {
        &['/', '\0', '\\', ':']
    } else {
        &['/', '\0']
    };
    (stem, "(\\.(pdf|PDF|jpg|zip|tar\\.gz|zzz))?")
        .prop_map(move |(s, e)| format!("{s}{e}").replace(never, "_"))
        .prop_filter("not a name", |n| n != "." && n != "..")
}

fn kind() -> impl Strategy<Value = Kind> {
    prop::sample::select(vec![
        Kind::Document,
        Kind::Image,
        Kind::Video,
        Kind::Archive,
        Kind::Other,
        Kind::Unknown,
    ])
}

const PLACES: [Option<Place>; 4] = [
    Some(Place::Downloads),
    Some(Place::Documents),
    Some(Place::Pictures),
    None,
];

fn disk() -> impl Strategy<Value = Scan> {
    let file = (
        0..4usize,
        prop::bool::ANY,
        name(),
        kind(),
        prop::option::of(1990..2030i16),
    );
    let unit = (0..4usize, name(), kind(), 1..5u8);
    let existing = (
        0..4usize,
        prop::sample::select(vec!["", "Images", "Other"]),
        name(),
    );
    (
        prop::collection::vec(file, 0..60),
        prop::collection::vec(unit, 0..10),
        prop::collection::vec(existing, 0..20),
        prop::collection::vec(0..2u64, 4),
    )
        .prop_map(|(files, units, existing, devs)| {
            let roots: Vec<Arc<Root>> = (0..4)
                .map(|i| {
                    Arc::new(Root {
                        path: format!("/disk/root{i}").into(),
                        place: PLACES[i],
                        label: format!("root{i}"),
                        dev: devs[i],
                        sync_root: None,
                    })
                })
                .collect();
            let mut scan = Scan {
                roots,
                ..Scan::default()
            };
            let mut seen = HashSet::new();
            let fp = Fingerprint {
                size: 1,
                mtime_ns: 0,
                id: 0,
            };
            let mut note = |scan: &mut Scan, dir: PathBuf, name: &str| {
                let fresh = seen.insert(dir.join(name));
                scan.occupied
                    .entry(dir)
                    .or_default()
                    .insert(names::key(name));
                fresh
            };
            for (root, nested, name, kind, year) in files {
                let mut dir = scan.roots[root].path.clone();
                if nested {
                    dir.push("New folder");
                }
                if note(&mut scan, dir.clone(), &name) {
                    scan.files.push(FileEntry {
                        path: dir.join(&name),
                        ext: names::extension(&name),
                        name,
                        root: scan.roots[root].clone(),
                        fp,
                        added_ns: 0,
                        kind,
                        taken: year.and_then(|y| jiff::civil::Date::new(y, 5, 1).ok()),
                    });
                }
            }
            for (root, name, theme, level) in units {
                let dir = scan.roots[root].path.clone();
                if note(&mut scan, dir.clone(), &name) {
                    scan.units.push(Unit {
                        path: dir.join(&name),
                        name,
                        root: scan.roots[root].clone(),
                        level,
                        signal: Signal::UserFolder,
                        fp,
                        contents: Contents {
                            theme: Some(theme),
                            ..Contents::default()
                        },
                    });
                }
            }
            for (root, dir, name) in existing {
                let dir = scan.roots[root].path.join(dir);
                note(&mut scan, dir, &name);
            }
            scan
        })
}

/// The scanner never offers the structure's own folders as something to move.
fn as_scanned(mut scan: Scan, rules: &RuleSet) -> Scan {
    scan.units.retain(|u| {
        let ours = |t: &Template| {
            (t.place.is_none() || t.place == u.root.place) && t.leads_through(&[&u.name])
        };
        !rules
            .all_folders()
            .any(|r| ours(&r.to) || ours(&r.otherwise))
    });
    scan
}

/// The disk after the plan is carried out.
fn after(scan: &Scan, plan: &Plan) -> Scan {
    let mut next = scan.clone();
    let root_of = |path: &Path| {
        let holds = |r: &&Arc<Root>| path.starts_with(&r.path);
        scan.roots.iter().find(holds).unwrap().clone()
    };
    for m in &plan.moves {
        let name = m.dst.file_name().unwrap().to_str().unwrap().to_owned();
        let (from, to) = (m.src.parent().unwrap(), m.dst.parent().unwrap());
        let old = names::key(m.src.file_name().unwrap().to_str().unwrap());
        next.occupied.get_mut(from).unwrap().remove(&old);
        let names = next.occupied.entry(to.into()).or_default();
        names.insert(names::key(&name));
        if m.is_dir {
            let unit = next.units.iter_mut().find(|u| u.path == m.src).unwrap();
            (unit.path, unit.name, unit.root) = (m.dst.clone(), name, root_of(&m.dst));
        } else {
            let file = next.files.iter_mut().find(|f| f.path == m.src).unwrap();
            (file.path, file.name, file.root) = (m.dst.clone(), name, root_of(&m.dst));
        }
    }
    next
}

fn options() -> PlanOptions {
    PlanOptions {
        collision: Collision::Suffix,
        answers: HashMap::new(),
        choices: HashMap::new(),
        protected: Protected::default(),
        limit_paths: true,
        now_ns: 0,
    }
}

proptest! {
    #[test]
    fn plans_are_always_safe(scan in disk(), preset in 0..3usize) {
        let rules = &built_in().unwrap()[preset];
        let vault = PathBuf::from("/disk/root0/Images");
        let opts = PlanOptions {
            protected: Protected::new(vec![vault.clone()]),
            ..options()
        };
        let plan = plan(&scan, rules, &opts);

        let mut sources = HashSet::new();
        let mut targets = HashSet::new();
        for m in &plan.moves {
            prop_assert!(sources.insert(&m.src), "moved twice: {:?}", m.src);
            let key = names::key(&m.dst.to_string_lossy());
            prop_assert!(targets.insert(key), "two files at {:?}", m.dst);
            let (dir, name) = (m.dst.parent().unwrap(), m.dst.file_name().unwrap());
            let name = name.to_str().unwrap();
            prop_assert!(
                !scan.occupied.get(dir).is_some_and(|names| names.contains(&names::key(name))),
                "{:?} is already there", m.dst
            );
            prop_assert!(!m.dst.starts_with(&vault), "into a protected folder");
            prop_assert!(!m.dst.starts_with(&m.src), "into itself");
            prop_assert!(names::check_length(name).is_ok());
            prop_assert!(m.dst.to_string_lossy().encode_utf16().count() < 260);
            for part in dir.strip_prefix(&m.base).unwrap() {
                prop_assert!(names::check_portable(part.to_str().unwrap()).is_ok());
            }
            // Never across drives.
            let dev = |p: &PathBuf| scan.roots.iter().find(|r| p.starts_with(&r.path)).unwrap().dev;
            prop_assert_eq!(dev(&m.src), dev(&m.dst));
        }
        // No folder being moved is also a destination or holds another source.
        for unit in plan.moves.iter().filter(|m| m.is_dir) {
            for m in &plan.moves {
                prop_assert!(m.src == unit.src || !m.src.starts_with(&unit.src));
                prop_assert!(!m.dst.starts_with(&unit.src));
            }
        }
        // Every file is accounted for exactly once.
        let files = plan.moves.iter().filter(|m| !m.is_dir).count();
        prop_assert_eq!(files + plan.skips.len() + plan.already_in_place, scan.files.len());
        prop_assert_eq!(plan.units.len(), scan.units.len());
        prop_assert!(plan.units.iter().all(|u| u.unit.level > 2 || u.outcome == UnitOutcome::Stays));
    }

    /// A second run may only move what the first one said was blocked, since
    /// the first may have cleared the way.
    #[test]
    fn a_tidy_folder_has_nothing_left_to_do(scan in disk(), preset in 0..3usize) {
        let rules = &built_in().unwrap()[preset];
        let scan = as_scanned(scan, rules);
        let first = plan(&scan, rules, &options());
        let second = plan(&after(&scan, &first), rules, &options());
        let blocked = |path: &PathBuf| {
            first.skips.iter().any(|s| s.path == *path)
                || first.units.iter().any(|u| {
                    u.unit.path == *path && matches!(u.outcome, UnitOutcome::Blocked { .. })
                })
        };
        for m in &second.moves {
            prop_assert!(blocked(&m.src), "{:?} moved again", m.src);
        }
    }

    #[test]
    fn going_there_and_back_ends_where_it_began(scan in disk(), preset in 0..3usize) {
        let plan = plan(&scan, &built_in().unwrap()[preset], &options());
        let before: BTreeSet<_> = scan.files.iter().map(|f| f.path.clone())
            .chain(scan.units.iter().map(|u| u.path.clone())).collect();
        let mut disk = before.clone();
        for m in &plan.moves {
            prop_assert!(disk.remove(&m.src));
            prop_assert!(disk.insert(m.dst.clone()));
        }
        for m in plan.moves.iter().rev() {
            prop_assert!(disk.remove(&m.dst));
            prop_assert!(disk.insert(m.src.clone()));
        }
        prop_assert_eq!(disk, before);
    }

    #[test]
    fn only_the_plan_that_was_seen_can_be_approved(scan in disk(), other in disk()) {
        let rules = &built_in().unwrap()[0];
        let (seen, changed) = (plan(&scan, rules, &options()), plan(&other, rules, &options()));
        let token = ApprovalToken::new(seen.id(), Excluded::default());
        let same = seen.moves == changed.moves && seen.skips.len() == changed.skips.len();
        prop_assume!(!same);
        prop_assert!(changed.approve(&token).is_err());
        let moves = seen.moves.clone();
        prop_assert_eq!(seen.approve(&token).unwrap().moves, moves);
    }

    #[test]
    fn suffixes_never_panic_and_stay_unique(name in "\\PC{0,40}", dir: bool) {
        prop_assert_ne!(names::with_suffix(&name, 2, dir), names::with_suffix(&name, 3, dir));
    }

    #[test]
    fn templates_never_panic_or_climb_out(text in "[a-z{}/. :]{0,30}") {
        if let Ok(t) = Template::parse(&text) {
            let parts = t.expand(jiff::civil::Date::new(2026, 1, 1).ok(), "pdf").unwrap();
            prop_assert!(parts.iter().all(|p| names::check_portable(p).is_ok()));
            let parts: Vec<_> = parts.iter().map(String::as_str).collect();
            prop_assert!(t.leads_through(&parts));
        }
    }

    #[test]
    fn structures_never_panic(text in "\\PC{0,200}") {
        drop(RuleSet::parse(&text));
    }
}
