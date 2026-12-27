//! Phase 0's gate: a 100,000-file tree is tidied and undone with no change to
//! any file. Slow, so run it on purpose:
//!
//!   cargo test --release -p tori-core --test it gate -- --ignored --nocapture

use crate::common::{Lab, go, undo_all};
use std::time::Instant;
use tori_fixtures::{contents, snapshot};

#[test]
#[ignore = "slow; this is the Phase 0 gate"]
fn a_hundred_thousand_files_there_and_back() {
    let count = 100_000;
    let lab = Lab::new();
    tori_fixtures::large(&lab.root, count);
    let before = snapshot(&lab.root);
    assert_eq!(before.len(), count);

    let mut engine = lab.engine();
    let clock = Instant::now();
    let plan = lab.plan(&engine);
    println!("scan and plan: {:?}", clock.elapsed());
    assert_eq!(plan.moves().len(), count);

    let clock = Instant::now();
    let (run, outcome) = go(&mut engine, &plan);
    println!("move:          {:?}", clock.elapsed());
    assert_eq!((outcome.moved, outcome.failed), (count as u64, 0));
    assert_eq!(contents(&snapshot(&lab.root)), contents(&before));

    let clock = Instant::now();
    let undone = undo_all(&mut engine, run);
    println!("undo:          {:?}", clock.elapsed());
    assert_eq!((undone.moved, undone.failed), (count as u64, 0));
    assert_eq!(snapshot(&lab.root), before);
}
