//! Kill the real program at random moments and check that nothing is lost.
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "a test may stop at any surprise"
)]

use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;
use tori_fixtures::{contents, large, snapshot};

fn tidy(data: &Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_tori-cli"));
    c.arg("--data-dir").arg(data).stdout(Stdio::null());
    c
}

#[test]
fn killed_runs_and_undos_recover() {
    let interrupted = AtomicU32::new(0);
    // Four at a time, so the disk is busy but not swamped.
    std::thread::scope(|scope| {
        for lane in 0..4u64 {
            let interrupted = &interrupted;
            scope.spawn(move || {
                for step in 0..3 {
                    let delay = Duration::from_millis(15 + 17 * (lane + 4 * step));
                    interrupted.fetch_add(kill_after(delay), Ordering::Relaxed);
                }
            });
        }
    });
    let interrupted = interrupted.into_inner();
    println!("{interrupted} of 24 were killed part-way");
    assert!(
        interrupted > 0,
        "everything finished before it could be killed"
    );
}

/// Returns how many of the run and its undo were still going when killed.
fn kill_after(delay: Duration) -> u32 {
    let dir = tempfile::tempdir().unwrap();
    let (root, data) = (dir.path().join("files"), dir.path().join("data"));
    std::fs::create_dir(&root).unwrap();
    large(&root, 4000);
    let before = snapshot(&root);
    let mut interrupted = 0;

    for args in [&["run", "--yes"][..], &["undo", "last"][..]] {
        let mut command = tidy(&data);
        command.args(args);
        if args[0] == "run" {
            command.arg(&root);
        }
        let mut child = command.stderr(Stdio::null()).spawn().unwrap();
        std::thread::sleep(delay);
        interrupted += u32::from(child.try_wait().unwrap().is_none());
        child.kill().unwrap();
        child.wait().unwrap();
        assert_eq!(
            contents(&snapshot(&root)),
            contents(&before),
            "killed after {delay:?}"
        );
    }

    // One more undo recovers and finishes the job. It fails only when there is
    // nothing left to undo, and the snapshot shows which of the two it was.
    tidy(&data)
        .args(["undo", "last"])
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert_eq!(snapshot(&root), before, "killed after {delay:?}");
    interrupted
}
