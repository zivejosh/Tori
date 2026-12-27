#![allow(dead_code, reason = "each test program uses part of this")]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use tempfile::TempDir;
use tori_core::{
    ApprovalToken, Bus, Control, Engine, Excluded, Outcome, Plan, Request, Result, RunId, UndoScope,
};

/// A fake folder to tidy, with Tori's own data kept apart from it.
pub(crate) struct Lab {
    pub(crate) dir: TempDir,
    pub(crate) root: PathBuf,
}

impl Lab {
    pub(crate) fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Stuff to sort");
        std::fs::create_dir(&root).unwrap();
        // Spelled as Tori spells it: on Windows, std's answer starts with `\\?\`.
        let root = dunce::canonicalize(root).unwrap();
        Lab { dir, root }
    }

    pub(crate) fn awkward() -> Self {
        let lab = Lab::new();
        tori_fixtures::awkward(&lab.root);
        lab
    }

    pub(crate) fn data(&self) -> PathBuf {
        self.dir.path().join("data")
    }

    pub(crate) fn engine(&self) -> Engine {
        Engine::open(&self.data()).unwrap()
    }

    pub(crate) fn request(&self) -> Request {
        request(&self.root)
    }

    pub(crate) fn plan(&self, engine: &Engine) -> Plan {
        engine.preview(&self.request(), Arc::default()).unwrap()
    }
}

pub(crate) fn request(root: &Path) -> Request {
    Request {
        folders: vec![root.into()],
        ..Request::new("simple-by-type".into())
    }
}

/// Say yes to a plan and carry it out.
pub(crate) fn approve(
    engine: &mut Engine,
    plan: &Plan,
    excluded: Excluded,
    control: &Control,
    bus: &Bus,
) -> Result<(RunId, Outcome)> {
    let token = ApprovalToken::new(plan.id(), excluded);
    engine.execute(plan.clone().approve(&token)?, control, bus)
}

pub(crate) fn go(engine: &mut Engine, plan: &Plan) -> (RunId, Outcome) {
    let (control, bus) = (Control::default(), Bus::default());
    approve(engine, plan, Excluded::default(), &control, &bus).unwrap()
}

pub(crate) fn undo_all(engine: &mut Engine, run: RunId) -> Outcome {
    let (control, bus) = (Control::default(), Bus::default());
    engine.undo(run, &UndoScope::All, &control, &bus).unwrap().1
}
