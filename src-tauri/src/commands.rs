//! What the window may ask for. Each command translates its arguments, calls
//! `tori-core`, and translates the answer.

use crate::{App, lock, logs, window_theme};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tauri::ipc::{Channel, IpcResponse};
use tauri::{State, WebviewWindow};
use tori_core::{
    ApprovalToken, Bus, Control, Engine, Excluded, Filter, HistoryRow, Outcome, Place, Plan,
    PlanId, PlanView, Progress, Request, Row, Run, RunId, RunSummary, Settings, Sort, Structure,
    Template, Trial, UNSORTED, UndoScope, rows, user_places,
};

/// How often progress goes to the window. The engine does not wait for it.
const TICK: Duration = Duration::from_millis(50);
/// Rows per request, whatever the UI asks for.
const MAX_ROWS: usize = 500;

type Shared<'a> = State<'a, Arc<App>>;
type Answer<T> = Result<T, Failure>;

/// An error as the window sees it.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) struct Failure {
    kind: &'static str,
    message: String,
}

impl From<tori_core::Error> for Failure {
    fn from(e: tori_core::Error) -> Self {
        tracing::warn!(kind = e.kind(), "a request failed");
        tracing::debug!(error = logs::without_home(&e.to_string()));
        Failure {
            kind: e.kind(),
            message: e.to_string(),
        }
    }
}

/// Run blocking engine work off the UI thread.
async fn work<T: Send + 'static>(
    app: Shared<'_>,
    job: impl FnOnce(&App) -> tori_core::Result<T> + Send + 'static,
) -> Answer<T> {
    let app = app.inner().clone();
    let done = tauri::async_runtime::spawn_blocking(move || job(&app)).await;
    let result = done.map_err(|e| {
        tracing::error!("a request ended early");
        Failure {
            kind: "stopped",
            message: e.to_string(),
        }
    })?;
    Ok(result?)
}

/// Progress is only news. If the window is gone, the work still goes on.
fn tell<T: IpcResponse>(channel: &Channel<T>, news: T) {
    if channel.send(news).is_err() {
        tracing::debug!("nobody is listening for progress");
    }
}

/// Run `job` while sending what `tick` reports every so often.
fn with_ticks<T: Send>(job: impl FnOnce() -> T + Send, tick: impl Fn()) -> T {
    std::thread::scope(|scope| {
        let job = scope.spawn(job);
        while !job.is_finished() {
            tick();
            std::thread::sleep(TICK);
        }
        let result = job
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
        tick();
        result
    })
}

/// The window starts hidden, so that nobody sees it empty.
#[tauri::command]
pub(crate) fn show(window: WebviewWindow) -> Answer<()> {
    window.show().map_err(|e| Failure {
        kind: "window",
        message: e.to_string(),
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) struct Start {
    places: Vec<PlaceInfo>,
    presets: Vec<PresetInfo>,
    settings: Settings,
    first_run: bool,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) struct PlaceInfo {
    place: Place,
    label: String,
    path: PathBuf,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) struct PresetInfo {
    id: String,
    name: String,
    /// Made by the user, so it can be edited and deleted.
    custom: bool,
    /// The structure in the editor's form: itself, or a copy of a built-in one.
    draft: Structure,
    applies_to: Vec<Place>,
    /// Destination templates, for drawing the tree.
    folders: Vec<FolderInfo>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) struct FolderInfo {
    rule: String,
    place: Option<Place>,
    parts: Vec<String>,
}

#[tauri::command]
pub(crate) async fn start(app: Shared<'_>) -> Answer<Start> {
    work(app, |app| {
        let engine = lock(&app.engine);
        let own = engine.structures()?;
        let folder = |rule: &str, to: &Template| FolderInfo {
            rule: rule.into(),
            place: to.place,
            parts: to.parts.clone(),
        };
        Ok(Start {
            places: user_places()
                .into_iter()
                .map(|(place, path)| PlaceInfo {
                    label: path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                    place,
                    path,
                })
                .collect(),
            presets: engine
                .rule_sets()?
                .into_iter()
                .map(|p| PresetInfo {
                    custom: own.iter().any(|s| s.id == p.id),
                    draft: own
                        .iter()
                        .find(|s| s.id == p.id)
                        .cloned()
                        .unwrap_or_else(|| Structure::copy_of(&p)),
                    name: p.name.clone(),
                    folders: p
                        .all_folders()
                        .filter(|r| !p.leave_rest || r.name != UNSORTED)
                        .map(|r| folder(&r.name, &r.to))
                        .collect(),
                    id: p.id,
                    applies_to: p.applies_to,
                })
                .collect(),
            settings: engine.settings()?,
            first_run: engine.history()?.is_empty(),
        })
    })
    .await
}

/// Scan and plan. Changes nothing on disk.
#[tauri::command]
pub(crate) async fn plan(
    app: Shared<'_>,
    request: Request,
    seen: Channel<u64>,
) -> Answer<PlanView> {
    work(app, move |app| {
        let count = Arc::new(AtomicU64::new(0));
        let plan = with_ticks(
            || lock(&app.engine).preview(&request, count.clone()),
            || {
                tell(&seen, count.load(Ordering::Relaxed));
            },
        )?;
        let view = PlanView::new(&plan);
        *lock(&app.plan) = Some(Arc::new(plan));
        Ok(view)
    })
    .await
}

fn current_plan(app: &App, id: PlanId) -> tori_core::Result<Arc<Plan>> {
    lock(&app.plan)
        .clone()
        .filter(|p| p.id() == id)
        .ok_or_else(|| tori_core::Error::Invalid("this plan is out of date; scan again".into()))
}

#[tauri::command]
pub(crate) async fn plan_rows(
    app: Shared<'_>,
    plan_id: PlanId,
    filter: Filter,
    sort: Sort,
    offset: usize,
    limit: usize,
) -> Answer<Vec<Row>> {
    work(app, move |app| {
        let plan = current_plan(app, plan_id)?;
        Ok(rows(&plan, &filter, sort, offset, limit.min(MAX_ROWS)))
    })
    .await
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) struct Finished {
    run: RunId,
    moved: u64,
    failed: u64,
    cancelled: bool,
}

fn run_with_progress(
    app: &App,
    progress: &Channel<Progress>,
    job: impl FnOnce(&mut Engine, &Control, &Bus) -> tori_core::Result<(RunId, Outcome)> + Send,
) -> tori_core::Result<Finished> {
    let control = Arc::new(Control::default());
    *lock(&app.control) = control.clone();
    let bus = Bus::default();
    let (run, outcome) = with_ticks(
        || job(&mut lock(&app.engine), &control, &bus),
        || {
            tell(progress, bus.drain());
        },
    )?;
    Ok(Finished {
        run,
        moved: outcome.moved,
        failed: outcome.failed,
        cancelled: outcome.cancelled,
    })
}

#[tauri::command]
pub(crate) async fn execute(
    app: Shared<'_>,
    plan_id: PlanId,
    excluded: Excluded,
    progress: Channel<Progress>,
) -> Answer<Finished> {
    work(app, move |app| {
        // The window names a plan; the plan itself never leaves this side.
        let plan = Plan::clone(&*current_plan(app, plan_id)?);
        let approved = plan.approve(&ApprovalToken::new(plan_id, excluded))?;
        run_with_progress(app, &progress, |engine, control, bus| {
            engine.execute(approved, control, bus)
        })
    })
    .await
}

#[tauri::command]
pub(crate) async fn undo(
    app: Shared<'_>,
    run: RunId,
    scope: UndoScope,
    progress: Channel<Progress>,
) -> Answer<Finished> {
    work(app, move |app| {
        run_with_progress(app, &progress, |engine, control, bus| {
            engine.undo(run, &scope, control, bus)
        })
    })
    .await
}

#[tauri::command]
pub(crate) fn pause(app: Shared<'_>, paused: bool) {
    let control = lock(&app.control).clone();
    if paused {
        control.pause();
    } else {
        control.resume();
    }
}

#[tauri::command]
pub(crate) fn cancel(app: Shared<'_>) {
    lock(&app.control).cancel();
}

#[tauri::command]
pub(crate) async fn history(app: Shared<'_>) -> Answer<Vec<Run>> {
    work(app, |app| lock(&app.engine).history()).await
}

#[tauri::command]
pub(crate) async fn run_summary(app: Shared<'_>, run: RunId) -> Answer<RunSummary> {
    work(app, move |app| lock(&app.engine).run_summary(run)).await
}

#[tauri::command]
pub(crate) async fn run_rows(
    app: Shared<'_>,
    run: RunId,
    offset: u32,
    limit: u32,
) -> Answer<Vec<HistoryRow>> {
    work(app, move |app| {
        lock(&app.engine).run_page(run, offset, limit.min(500))
    })
    .await
}

#[tauri::command]
pub(crate) async fn keep_together(
    app: Shared<'_>,
    plan_id: PlanId,
    path: PathBuf,
    marker: bool,
) -> Answer<Settings> {
    work(app, move |app| {
        // Only a folder this plan showed, never any path the window makes up.
        let plan = current_plan(app, plan_id)?;
        if !plan.units().iter().any(|u| u.unit.path == path) {
            return Err(tori_core::Error::Invalid(
                "that folder is not in this plan".into(),
            ));
        }
        let engine = lock(&app.engine);
        engine.keep_together(&path, marker)?;
        engine.settings()
    })
    .await
}

#[tauri::command]
pub(crate) async fn save_settings(
    app: Shared<'_>,
    window: tauri::AppHandle,
    settings: Settings,
) -> Answer<()> {
    window.set_theme(window_theme(settings.theme));
    work(app, move |app| lock(&app.engine).save_settings(&settings)).await
}

#[tauri::command]
pub(crate) async fn try_structure(
    app: Shared<'_>,
    structure: Structure,
    places: Vec<Place>,
) -> Answer<Trial> {
    work(app, move |app| {
        lock(&app.engine).try_structure(&structure, places)
    })
    .await
}

#[tauri::command]
pub(crate) async fn save_structure(app: Shared<'_>, structure: Structure) -> Answer<String> {
    work(app, move |app| lock(&app.engine).save_structure(structure)).await
}

#[tauri::command]
pub(crate) async fn delete_structure(app: Shared<'_>, id: String) -> Answer<()> {
    work(app, move |app| lock(&app.engine).delete_structure(&id)).await
}
