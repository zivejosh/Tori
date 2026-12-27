//! Logs exist to explain failures; the history is the record of what moved. So
//! they are small, stay on this computer, and name no files unless asked to
//! with `TORI_LOG=debug`.

use std::path::Path;
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::filter::LevelFilter;

/// The home folder's path holds a person's name, so not even detail has it.
pub(crate) fn without_home(text: &str) -> String {
    match std::env::home_dir() {
        Some(home) if home.parent().is_some() => text.replace(&*home.to_string_lossy(), "~"),
        _ => text.into(),
    }
}

/// Write to one file a day in `dir` and keep a week of them.
pub(crate) fn start(dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    // Written straight away rather than from a queue: there are few lines, and
    // the last ones before a crash are the ones that matter.
    let file = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix("tori")
        .filename_suffix("log")
        .max_log_files(7)
        .build(dir)?;
    let filter = EnvFilter::builder()
        .with_default_directive(LevelFilter::INFO.into())
        .with_env_var("TORI_LOG")
        .from_env_lossy();
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(file)
        .with_ansi(false)
        .init();

    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        // Only where, not what: the message could hold a path.
        let place = panic.location().map(ToString::to_string);
        tracing::error!(place, "Tori stopped because of a bug");
        before(panic);
    }));
    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        os = std::env::consts::OS,
        "started"
    );
    Ok(())
}
