//! Fake folder trees for testing Tori, and a way to prove nothing in them was
//! lost or changed.
#![expect(
    clippy::disallowed_methods,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::missing_panics_doc,
    reason = "only for tests: it builds and breaks trees on purpose, and stops at any surprise"
)]

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Create a file, and its folders, dated well in the past.
pub fn put(root: &Path, name: &str, contents: impl AsRef<[u8]>) -> PathBuf {
    put_aged(root, name, contents, Duration::from_hours(400 * 24))
}

pub fn put_aged(root: &Path, name: &str, contents: impl AsRef<[u8]>, age: Duration) -> PathBuf {
    let path = root.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, contents).unwrap();
    File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(SystemTime::now() - age)
        .unwrap();
    path
}

/// Every file under a folder with a hash of its contents and its time.
pub type Snapshot = BTreeMap<PathBuf, (u64, SystemTime)>;

pub fn snapshot(root: &Path) -> Snapshot {
    let mut out = Snapshot::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            let meta = fs::symlink_metadata(&path).unwrap();
            if meta.is_dir() {
                pending.push(path);
                continue;
            }
            let hash = if meta.is_symlink() {
                fnv(fs::read_link(&path).unwrap().as_os_str().as_encoded_bytes())
            } else {
                hash_file(&path).unwrap()
            };
            let name = path.strip_prefix(root).unwrap().to_path_buf();
            out.insert(name, (hash, meta.modified().unwrap()));
        }
    }
    out
}

/// The contents and times of a snapshot without the names: what must survive a
/// run whatever moved where.
pub fn contents(snapshot: &Snapshot) -> Vec<(u64, SystemTime)> {
    let mut all: Vec<_> = snapshot.values().copied().collect();
    all.sort();
    all
}

fn hash_file(path: &Path) -> io::Result<u64> {
    let mut bytes = Vec::new();
    File::open(path)?.read_to_end(&mut bytes)?;
    Ok(fnv(&bytes))
}

/// FNV-1a. Catches accidents, which is all a test needs.
fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3)
    })
}

/// A small tree with one of everything that needs care.
pub fn awkward(root: &Path) {
    let r = |name: &str| put(root, name, name);
    // Loose files, with names that clash in various ways.
    for name in [
        "Resume.pdf",
        "tax-return-2025.pdf",
        "photo.jpg",
        "PHOTO.JPEG",
        "song.mp3",
        "clip.mkv",
        "setup.exe",
        "backup.tar.gz",
        "notes",
        "日本語のファイル.pdf",
        "🎉 party 🎉.png",
        "caf\u{e9}.txt",
        "cafe\u{301}.docx",
        ".hidden",
        "movie.mp4.part",
        "font.ttf",
        "script.py",
    ] {
        r(name);
    }
    put(root, "empty.pdf", "");
    put(root, "mystery", b"\x89PNG\r\n\x1a\n");
    put(root, &format!("{}.pdf", "long".repeat(60)), "long");
    if cfg!(target_os = "linux") {
        r("report.pdf");
        r("Report.pdf");
        r("CON.txt");
        r("what?.pdf");
    }
    put_aged(root, "just-saved.docx", "new", Duration::from_secs(5));
    // A name already in use where files will be sent.
    put(root, "Documents/Resume.pdf", "a different resume");
    // Default-named piles, one inside the other.
    r("New folder/scan.pdf");
    r("New folder/Untitled folder/deep.jpg");
    // Folders to keep whole.
    put(root, "my-site/.git/HEAD", "ref: refs/heads/main");
    r("my-site/index.html");
    r("my-site/logo.png");
    r("env/pyvenv.cfg");
    r("Old Game/game.exe");
    r("Old Game/engine.dll");
    r("Library.photoslibrary/database/Photos.sqlite");
    r("photos.zip");
    r("photos/a.jpg");
    r("photos/b.jpg");
    r("Biology 101/week 1.pdf");
    r("Biology 101/week 2.pdf");
    r("Stuff/one.pdf");
    r("Stuff/two.jpg");
    r("Client work/brief.pdf");
    r("Client work/app/package.json");
    r("Recipe.html");
    r("Recipe_files/style.css");
    put(
        root,
        "cache/CACHEDIR.TAG",
        "Signature: 8a477f597d28d172789f06886806bc55\n",
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        symlink(root, root.join("loop")).unwrap();
        symlink("Resume.pdf", root.join("relative-link")).unwrap();
    }
}

/// `count` loose files in 40 piles, with plenty of clashing names.
pub fn large(root: &Path, count: usize) {
    const EXTS: [&str; 10] = [
        "pdf", "jpg", "png", "mp3", "mp4", "zip", "exe", "py", "docx", "weird",
    ];
    std::thread::scope(|scope| {
        for pile in 0..40 {
            scope.spawn(move || {
                let dir = root.join(format!("New folder ({pile})"));
                fs::create_dir_all(&dir).unwrap();
                let time = SystemTime::now() - Duration::from_secs(86_400 * (30 + pile as u64));
                for i in (pile..count).step_by(40) {
                    let name = format!("file {}.{}", i / 40 / 3, EXTS[i % 10]);
                    let name = if i / 40 % 3 == 0 {
                        name
                    } else {
                        format!("é{} {name}", i / 40 % 3)
                    };
                    let path = dir.join(name);
                    fs::write(&path, format!("file number {i}")).unwrap();
                    File::options()
                        .write(true)
                        .open(&path)
                        .unwrap()
                        .set_modified(time)
                        .unwrap();
                }
            });
        }
    });
}
