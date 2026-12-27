//! The whole pipeline behind a few calls: preview, execute, undo.

use crate::custom::{Structure, Trial};
use crate::error::{At, Error, Op, Result, invalid};
use crate::events::{Bus, Control};
use crate::exec::{self, Disk, Outcome, own_files};
use crate::journal::{Item, Journal, MoveId, Run, RunId, RunState, Status};
use crate::model::{Collision, Place, Reason, Root, Scan, SkipReason, UnitChoice};
use crate::plan::{self, Approved, Plan, PlanOptions};
use crate::protect::Protected;
use crate::rules::RuleSet;
use crate::scan::{self, ScanOptions};
use crate::undo::{self, UndoScope};
use crate::{places, platform, preset};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicU64;
use std::time::Duration;

/// What the user asked for.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Request {
    pub preset: String,
    #[serde(default)]
    pub places: Vec<Place>,
    /// Folders picked by path rather than by name.
    #[serde(skip)] // only the command line may name a path
    pub folders: Vec<PathBuf>,
    #[serde(default)]
    pub collision: Collision,
    #[serde(default)]
    pub answers: HashMap<PathBuf, Collision>,
    #[serde(default)]
    pub choices: HashMap<PathBuf, UnitChoice>,
    /// Rule name to new destination, such as `{documents}/School`.
    #[serde(default)]
    pub redirects: HashMap<String, String>,
    /// Seconds a file must have been left unchanged.
    #[serde(default = "five_minutes")]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub min_age: u64,
}

impl Request {
    /// Nothing chosen yet but the structure.
    pub fn new(preset: String) -> Self {
        Request {
            preset,
            places: vec![],
            folders: vec![],
            collision: Collision::default(),
            answers: HashMap::new(),
            choices: HashMap::new(),
            redirects: HashMap::new(),
            min_age: five_minutes(),
        }
    }
}

fn five_minutes() -> u64 {
    300
}

/// What Tori remembers between runs.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Settings {
    /// Folders to always keep together. The ID finds them after a rename.
    pub keep_together: Vec<Kept>,
    pub never_touch: Vec<PathBuf>,
    /// Never sort folders that contain a file like this, such as `*.blend`.
    pub patterns: Vec<String>,
    pub theme: Theme,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Theme {
    /// Whatever the computer is set to.
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Kept {
    pub path: PathBuf,
    /// Text, because JavaScript numbers cannot hold every file ID.
    pub id: String,
}

pub struct Engine {
    data_dir: PathBuf,
    journal: Journal,
    disk: Disk,
}

impl Engine {
    /// The default home for Tori's history.
    pub fn default_data_dir() -> Option<PathBuf> {
        own_files::default_data_dir()
    }

    /// Open Tori's history and settle anything a crash left behind.
    pub fn open(data_dir: &Path) -> Result<Self> {
        own_files::make_data_dir(data_dir)?;
        let journal = Journal::open(&data_dir.join("history.db"))?;
        let mut engine = Engine {
            data_dir: data_dir.into(),
            journal,
            disk: Disk::default(),
        };
        // If another Tori is mid-run its pending moves are not ours to settle.
        match own_files::lock(data_dir) {
            Ok(_lock) => {
                exec::recover(&engine.disk, &mut engine.journal)?;
            }
            Err(Error::Busy) => {}
            Err(e) => return Err(e),
        }
        Ok(engine)
    }

    pub fn settings(&self) -> Result<Settings> {
        self.load("settings")
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<()> {
        self.store("settings", settings)
    }

    fn load<T: Default + serde::de::DeserializeOwned>(&self, what: &'static str) -> Result<T> {
        match self.journal.setting(what)? {
            None => Ok(T::default()),
            Some(text) => {
                serde_json::from_str(&text).map_err(|source| Error::Damaged { what, source })
            }
        }
    }

    fn store(&self, what: &'static str, value: &impl Serialize) -> Result<()> {
        let text =
            serde_json::to_string(value).map_err(|source| Error::Damaged { what, source })?;
        Ok(self.journal.set_setting(what, &text)?)
    }

    /// Remember that a folder stays in one piece. Returns its full path.
    pub fn keep_together(&self, path: &Path, leave_marker: bool) -> Result<PathBuf> {
        let path = &*dunce::canonicalize(path).at(Op::Find, path)?;
        let stat = platform::stat(path).at(Op::Look, path)?;
        if !stat.is_dir() {
            return invalid("only folders can be kept together");
        }
        let kept = Kept {
            path: path.into(),
            id: stat.fp.id.to_string(),
        };
        let mut settings = self.settings()?;
        if !settings.keep_together.contains(&kept) {
            settings.keep_together.push(kept);
            self.save_settings(&settings)?;
        }
        if leave_marker {
            own_files::write_keep_marker(path)?;
        }
        Ok(path.into())
    }

    /// Structures the user made.
    pub fn structures(&self) -> Result<Vec<Structure>> {
        self.load("structures")
    }

    /// Add or replace a structure. Returns its ID.
    pub fn save_structure(&self, mut structure: Structure) -> Result<String> {
        structure.name = structure.name.trim().into();
        structure.to_rules()?;
        let mut all = self.structures()?;
        let twin = |s: &Structure| s.name == structure.name && s.id != structure.id;
        if all.iter().any(twin) || preset::built_in()?.iter().any(|p| p.name == structure.name) {
            return invalid(format!(
                "there is already a structure called \"{}\"",
                structure.name
            ));
        }
        if structure.id.is_empty() {
            structure.id = format!("custom-{:x}", crate::now_ns());
        }
        let id = structure.id.clone();
        match all.iter_mut().find(|s| s.id == id) {
            Some(old) => *old = structure,
            None => all.push(structure),
        }
        self.store("structures", &all)?;
        Ok(id)
    }

    /// Forget a structure. Past runs that used it can still be undone.
    pub fn delete_structure(&self, id: &str) -> Result<()> {
        let mut all = self.structures()?;
        all.retain(|s| s.id != id);
        self.store("structures", &all)
    }

    /// The built-in structures, then the user's own.
    pub fn rule_sets(&self) -> Result<Vec<RuleSet>> {
        let mut all = preset::built_in()?;
        // One from a newer version may not be readable; leave it out.
        all.extend(self.structures()?.iter().filter_map(|s| s.to_rules().ok()));
        Ok(all)
    }

    /// See what an unsaved structure would do. Changes nothing on disk.
    pub fn try_structure(&self, structure: &Structure, places: Vec<Place>) -> Result<Trial> {
        let rules = structure.to_rules()?;
        let request = Request {
            places,
            ..Request::new(String::new())
        };
        let (scan, _) = self.scan(&request, &rules, Arc::default())?;
        Ok(plan::try_out(&scan, &rules, crate::now_ns()))
    }

    /// Scan and plan. Changes nothing on disk.
    pub fn preview(&self, request: &Request, seen: Arc<AtomicU64>) -> Result<Plan> {
        let Some(mut rules) = self
            .rule_sets()?
            .into_iter()
            .find(|p| p.id == request.preset)
        else {
            return invalid(format!(
                "there is no structure called \"{}\"",
                request.preset
            ));
        };
        for (rule, to) in &request.redirects {
            rules.redirect(rule, to)?;
        }
        for choice in request.choices.values() {
            if let UnitChoice::MoveTo { to } = choice {
                crate::rules::Template::parse(to)?;
            }
        }
        let (scan, protected) = self.scan(request, &rules, seen)?;
        Ok(plan::plan(
            &scan,
            &rules,
            &PlanOptions {
                collision: request.collision,
                answers: request.answers.clone(),
                choices: request.choices.clone(),
                protected,
                limit_paths: !tori_sys::long_paths_enabled(),
                now_ns: crate::now_ns(),
            },
        ))
    }

    fn scan(
        &self,
        request: &Request,
        rules: &RuleSet,
        seen: Arc<AtomicU64>,
    ) -> Result<(Scan, Protected)> {
        let settings = self.settings()?;
        let protected = Protected::new(settings.never_touch);
        let user_places = places::user_places();
        let roots = find_roots(request, rules, &user_places, &protected)?;
        let scan = scan::scan(
            roots,
            rules,
            ScanOptions {
                protected: protected.clone(),
                places: user_places.into_iter().map(|(_, path)| path).collect(),
                keep_ids: settings
                    .keep_together
                    .iter()
                    .filter_map(|k| k.id.parse().ok())
                    .collect(),
                keep_paths: settings.keep_together.into_iter().map(|k| k.path).collect(),
                patterns: settings.patterns,
                choices: request.choices.clone(),
                min_age: Duration::from_secs(request.min_age),
                seen,
            },
        );
        Ok((scan, protected))
    }

    /// Carry out an approved plan.
    pub fn execute(
        &mut self,
        plan: Plan<Approved>,
        control: &Control,
        bus: &Bus,
    ) -> Result<(RunId, Outcome)> {
        let _lock = own_files::lock(&self.data_dir)?;
        let (preset, moves, skips) = plan.into_parts();
        let run = self.journal.start_run(&preset, None)?;
        self.journal
            .record_skips(run, skips.iter().map(|s| (&*s.path, &s.reason)))?;
        let items: Vec<Item> = moves
            .into_iter()
            .map(|m| Item {
                src: m.src,
                dst: m.dst,
                base: m.base,
                is_dir: m.is_dir,
                fp: m.fp,
                dev: Some(m.dev),
                kind: m.kind,
                reason: m.reason,
                from: m.from,
                to: m.to,
                undoes: None,
            })
            .collect();
        self.run(run, &items, control, bus)
    }

    /// Move files back, newest first. Files that changed since are reported.
    pub fn undo(
        &mut self,
        run: RunId,
        scope: &UndoScope,
        control: &Control,
        bus: &Bus,
    ) -> Result<(RunId, Outcome)> {
        let _lock = own_files::lock(&self.data_dir)?;
        let Some(info) = self.journal.run(run)? else {
            return invalid("there is no such run");
        };
        let items = undo::items(&self.disk, &self.journal, run, scope)?;
        let undo_run = self.journal.start_run(&info.preset, Some(run))?;
        self.run(undo_run, &items, control, bus)
    }

    #[tracing::instrument(skip_all, fields(run_id = %run))]
    fn run(
        &mut self,
        run: RunId,
        items: &[Item],
        control: &Control,
        bus: &Bus,
    ) -> Result<(RunId, Outcome)> {
        bus.start(items.len() as u64);
        let result = exec::execute(&self.disk, &mut self.journal, run, items, control, bus);
        let outcome = match result {
            Ok(outcome) => outcome,
            Err(e) => {
                tracing::error!(kind = e.kind(), "the run stopped early");
                // The first error is the one to report. What this cannot settle
                // is settled when Tori next opens.
                if let Err(e) = exec::recover(&self.disk, &mut self.journal) {
                    tracing::warn!(kind = e.kind(), "left for the next start to settle");
                }
                return Err(e);
            }
        };
        let state = if outcome.cancelled {
            RunState::Cancelled
        } else {
            RunState::Finished
        };
        self.journal.end_run(run, state)?;
        let Outcome { moved, failed, .. } = outcome;
        tracing::info!(moved, failed, state = state.as_str(), "run over");
        Ok((run, outcome))
    }

    pub fn history(&self) -> Result<Vec<Run>> {
        Ok(self.journal.runs()?)
    }

    pub fn run_summary(&self, run: RunId) -> Result<RunSummary> {
        let Some(info) = self.journal.run(run)? else {
            return invalid("there is no such run");
        };
        Ok(RunSummary {
            run: info,
            folders: self.journal.folders(run)?,
            skips: self.journal.skip_counts(run)?,
        })
    }

    pub fn run_page(&self, run: RunId, offset: u32, limit: u32) -> Result<Vec<HistoryRow>> {
        let entries = self.journal.page(run, offset, limit)?;
        Ok(entries
            .into_iter()
            .map(|e| HistoryRow {
                id: e.id,
                name: e
                    .item
                    .src
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
                from: e.item.from,
                to: e.item.to,
                reason: e.item.reason,
                status: e.status,
                problem: e.problem,
            })
            .collect())
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct RunSummary {
    pub run: Run,
    pub folders: Vec<(String, u64)>,
    pub skips: Vec<(SkipReason, u64)>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct HistoryRow {
    pub id: MoveId,
    pub name: String,
    pub from: String,
    pub to: String,
    pub reason: Reason,
    pub status: Status,
    pub problem: Option<SkipReason>,
}

fn find_roots(
    request: &Request,
    rules: &RuleSet,
    user_places: &[(Place, PathBuf)],
    protected: &Protected,
) -> Result<Vec<Root>> {
    let mut wanted: Vec<(PathBuf, Option<Place>)> = user_places
        .iter()
        .filter(|(place, _)| request.places.contains(place))
        .filter(|(place, _)| rules.applies_to.is_empty() || rules.applies_to.contains(place))
        .map(|(place, path)| (path.clone(), Some(*place)))
        .collect();
    for folder in &request.folders {
        let path = dunce::canonicalize(folder).at(Op::Find, folder)?;
        let place = user_places
            .iter()
            .find(|(_, p)| *p == path)
            .map(|(place, _)| *place);
        wanted.push((path, place));
    }
    let mut roots: Vec<Root> = Vec::new();
    for (path, place) in wanted {
        protected.check_root(&path, place)?;
        if !roots.iter().any(|r| r.path == path) {
            roots.push(places::root(&path, place)?);
        }
    }
    if roots.is_empty() {
        return invalid("pick at least one folder this structure can tidy");
    }
    Ok(roots)
}
