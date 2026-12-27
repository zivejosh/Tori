//! Random sequences of runs, crashes, undos and outside edits, on real files,
//! checked after every step against a model that only knows which contents
//! exist.

use crate::STEPS;
use crate::common::{Lab, approve, go, undo_all};
use crate::crash_at;
use fail::FailScenario;
use proptest::prelude::*;
use proptest_state_machine::{ReferenceStateMachine, StateMachineTest, prop_state_machine};
use std::collections::BTreeSet;
use tori_core::{Bus, Control, Engine, Excluded, RunId, Status};
use tori_fixtures::{Snapshot, contents, put, snapshot};

#[derive(Debug, Clone)]
enum Step {
    /// Someone saves a file, perhaps where Tori wants to put another.
    Save {
        folder: usize,
        name: usize,
    },
    Run,
    Crash {
        step: usize,
        at: usize,
    },
    /// Someone saves a file between the preview and the run.
    RunLate {
        folder: usize,
        name: usize,
    },
    Cancel,
    UndoLast,
}

const FOLDERS: [&str; 5] = ["", "New folder", "Documents", "Images", "Trip"];
const NAMES: [&str; 5] = ["a.pdf", "A.pdf", "b.jpg", "a (2).pdf", "x"];

/// Every contents there should be. Each saved file's are unlike any other's.
#[derive(Debug, Clone, Default)]
struct Model {
    contents: BTreeSet<String>,
}

impl ReferenceStateMachine for Model {
    type State = Model;
    type Transition = Step;

    fn init_state() -> BoxedStrategy<Model> {
        Just(Model::default()).boxed()
    }

    fn transitions(_: &Model) -> BoxedStrategy<Step> {
        let spot = || (0..FOLDERS.len(), 0..NAMES.len());
        prop_oneof![
            6 => spot().prop_map(|(folder, name)| Step::Save { folder, name }),
            2 => Just(Step::Run),
            3 => (0..5usize, 0..4usize).prop_map(|(step, at)| Step::Crash { step, at }),
            1 => spot().prop_map(|(folder, name)| Step::RunLate { folder, name }),
            1 => Just(Step::Cancel),
            2 => Just(Step::UndoLast),
        ]
        .boxed()
    }

    fn apply(mut model: Model, step: &Step) -> Model {
        if let Step::Save { .. } | Step::RunLate { .. } = step {
            let next = format!("file {}", model.contents.len());
            model.contents.insert(next);
        }
        model
    }
}

struct Real {
    lab: Lab,
    engine: Option<Engine>,
    saved: usize,
    /// The last run, and the files before it if nobody has touched them since.
    last: Option<(RunId, Option<Snapshot>)>,
}

impl Real {
    fn engine(&mut self) -> &mut Engine {
        self.engine.as_mut().unwrap()
    }

    /// Like a person, never saves over a file; picks another name instead.
    fn save(&mut self, folder: usize, name: usize) {
        let folder = FOLDERS[folder];
        let dir = self.lab.root.join(folder);
        let name = NAMES[name];
        let name = if dir.join(name).exists() {
            format!("{} {name}", self.saved)
        } else {
            name.to_owned()
        };
        let path = format!("{folder}/{name}");
        put(
            &self.lab.root,
            path.trim_start_matches('/'),
            format!("file {}", self.saved),
        );
        self.saved += 1;
        if let Some((_, before)) = &mut self.last {
            *before = None;
        }
    }
}

impl StateMachineTest for Real {
    type SystemUnderTest = Real;
    type Reference = Model;

    fn init_test(_: &Model) -> Real {
        let lab = Lab::new();
        Real {
            engine: Some(lab.engine()),
            lab,
            saved: 0,
            last: None,
        }
    }

    fn apply(mut real: Real, _: &Model, step: Step) -> Real {
        let before = snapshot(&real.lab.root);
        let plan = real.lab.plan(real.engine.as_ref().unwrap());
        match step {
            Step::Save { folder, name } => real.save(folder, name),
            Step::Run => {
                let (run, outcome) = go(real.engine(), &plan);
                assert_eq!(
                    (outcome.moved, outcome.failed),
                    (plan.moves().len() as u64, 0)
                );
                real.last = Some((run, Some(before)));
            }
            Step::RunLate { folder, name } => {
                real.save(folder, name);
                real.last = Some((go(real.engine(), &plan).0, None));
            }
            Step::Crash { step, at } => {
                crash_at(real.engine(), &plan, STEPS[step].0, at);
                real.engine = None;
                real.engine = Some(real.lab.engine());
                let run = real.engine().history().unwrap()[0].id;
                real.last = Some((run, Some(before)));
            }
            Step::Cancel => {
                let (control, bus) = (Control::default(), Bus::default());
                control.cancel();
                let engine = real.engine.as_mut().unwrap();
                let (run, outcome) =
                    approve(engine, &plan, Excluded::default(), &control, &bus).unwrap();
                assert_eq!(outcome.moved, 0);
                assert_eq!(snapshot(&real.lab.root), before);
                real.last = Some((run, Some(before)));
            }
            Step::UndoLast => {
                if let Some((run, expected)) = real.last.take() {
                    let outcome = undo_all(real.engine(), run);
                    if let Some(expected) = expected {
                        assert_eq!(outcome.failed, 0);
                        assert_eq!(snapshot(&real.lab.root), expected);
                    }
                }
            }
        }
        real
    }

    fn check_invariants(real: &Real, model: &Model) {
        let now = snapshot(&real.lab.root);
        let found: BTreeSet<String> = now
            .keys()
            .map(|p| std::fs::read_to_string(real.lab.root.join(p)).unwrap())
            .collect();
        assert_eq!(contents(&now).len(), model.contents.len());
        assert_eq!(found, model.contents);
        // Nothing is ever left undecided.
        let engine = real.engine.as_ref().unwrap();
        for run in engine.history().unwrap() {
            let rows = engine.run_page(run.id, 0, 500).unwrap();
            assert!(rows.iter().all(|r| r.status != Status::Pending));
        }
    }
}

prop_state_machine! {
    #![proptest_config(ProptestConfig {
        cases: std::env::var("PROPTEST_CASES").ok().and_then(|n| n.parse().ok()).unwrap_or(48),
        ..ProptestConfig::default()
    })]

    fn machine(sequential 1..20 => Real);
}

#[test]
fn any_sequence_of_runs_crashes_and_undos_keeps_every_file() {
    let scenario = FailScenario::setup();
    machine();
    scenario.teardown();
}
