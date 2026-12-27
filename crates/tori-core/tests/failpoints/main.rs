//! Crashes, at every step between the journal and the disk.
//!
//!   cargo test -p tori-core --features failpoints --test failpoints
//!
//! A program of its own, because fail points are shared by the whole process.
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "a test may stop at any surprise"
)]

#[path = "../common/mod.rs"]
mod common;
mod machine;

use common::{Lab, approve, undo_all};
use fail::FailScenario;
use std::panic::{AssertUnwindSafe, catch_unwind};
use tori_core::{Bus, Control, Engine, Excluded, Plan, RunState};
use tori_fixtures::{contents, snapshot};

/// Every step, and whether it is passed once per move.
const STEPS: [(&str, bool); 6] = [
    ("after_journal_begin", false),
    ("before_move", true),
    ("after_move", true),
    ("after_sync", false),
    ("after_settle", false),
    ("before_recovery_settles", false),
];

/// Carry out a plan and die at `step`, the `at`th time it is reached. A panic
/// skips everything after it, as a crash would. Returns whether it got there.
fn crash_at(engine: &mut Engine, plan: &Plan, step: &str, at: usize) -> bool {
    fail::cfg(step, &format!("{at}*off->panic")).unwrap();
    let (control, bus) = (Control::default(), Bus::default());
    let run = || approve(engine, plan, Excluded::default(), &control, &bus);
    let died = catch_unwind(AssertUnwindSafe(run)).is_err();
    fail::remove(step);
    died
}

#[test]
fn a_crash_at_any_step_loses_nothing() {
    let scenario = FailScenario::setup();
    let total = {
        let lab = Lab::awkward();
        lab.plan(&lab.engine()).moves().len()
    };
    for (step, per_move) in STEPS.into_iter().take(5) {
        for at in 0..if per_move { total } else { 1 } {
            let case = format!("{step} {at}");
            let lab = Lab::awkward();
            let before = snapshot(&lab.root);
            let mut engine = lab.engine();
            let plan = lab.plan(&engine);
            assert!(crash_at(&mut engine, &plan, step, at), "{case}: no crash");
            drop(engine);
            assert_eq!(contents(&snapshot(&lab.root)), contents(&before), "{case}");

            // Dying again while recovering must not matter either.
            fail::cfg("before_recovery_settles", "1*panic->off").unwrap();
            assert!(catch_unwind(|| lab.engine()).is_err(), "{case}");
            fail::remove("before_recovery_settles");

            let mut engine = lab.engine();
            let run = &engine.history().unwrap()[0];
            assert_eq!(run.state, RunState::Interrupted, "{case}");
            let done = match step {
                "after_journal_begin" => 0,
                "before_move" => at,
                "after_move" => at + 1,
                _ => total,
            };
            assert_eq!(run.moved, done as u64, "{case}");
            let id = run.id;
            assert_eq!(undo_all(&mut engine, id).failed, 0, "{case}");
            assert_eq!(snapshot(&lab.root), before, "{case}");
        }
    }
    scenario.teardown();
}
