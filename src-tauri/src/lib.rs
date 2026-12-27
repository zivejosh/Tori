//! The desktop shell. It passes requests to `tori-core` and progress back; it
//! holds no logic about files, and can do nothing the command line cannot.

#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri hands commands their arguments by value"
)]
mod commands;
mod logs;

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use tori_core::{Control, Engine, Plan, Theme};

struct App {
    engine: Mutex<Engine>,
    /// The plan on screen. It stays here; the window only knows its ID.
    plan: Mutex<Option<Arc<Plan>>>,
    control: Mutex<Arc<Control>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// For the parts of the window the system draws, such as its title bar.
fn window_theme(theme: Theme) -> Option<tauri::Theme> {
    match theme {
        Theme::System => None,
        Theme::Light => Some(tauri::Theme::Light),
        Theme::Dark => Some(tauri::Theme::Dark),
    }
}

/// Start the app. Returns when its window is closed.
pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let data_dir = Engine::default_data_dir().ok_or("no app data folder found")?;
    logs::start(&data_dir.join("logs"))?;
    let engine = Engine::open(&data_dir)
        .inspect_err(|e| tracing::error!(kind = e.kind(), "cannot open the history"))?;
    let theme = window_theme(engine.settings()?.theme);
    let app = App {
        engine: Mutex::new(engine),
        plan: Mutex::default(),
        control: Mutex::default(),
    };
    tauri::Builder::default()
        .manage(Arc::new(app))
        .setup(move |app| {
            app.handle().set_theme(theme);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::show,
            commands::start,
            commands::plan,
            commands::plan_rows,
            commands::execute,
            commands::pause,
            commands::cancel,
            commands::undo,
            commands::history,
            commands::run_summary,
            commands::run_rows,
            commands::keep_together,
            commands::save_settings,
            commands::try_structure,
            commands::save_structure,
            commands::delete_structure,
        ])
        .run(tauri::generate_context!())?;
    Ok(())
}
