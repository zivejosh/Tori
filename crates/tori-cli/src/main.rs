//! Tori from the command line, on the same engine as the app.

use clap::{Parser, Subcommand};
use std::collections::BTreeMap;
use std::error::Error;
use std::io;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use tori_core::{
    ApprovalToken, Bus, Collision, Control, Engine, Excluded, Place, Plan, PlanView, Request,
    RunId, UndoScope, UnitOutcome, user_places,
};

/// Sort files into folders, with a preview first and an undo after.
#[derive(Parser)]
#[command(name = "tori-cli", version)]
struct Cli {
    /// Where Tori keeps its history (default: your local app data folder)
    #[arg(long, global = true)]
    data_dir: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// List your own folders and the available structures
    Info,
    /// Show what would move. Changes nothing
    Plan {
        #[command(flatten)]
        what: What,
        /// Print the full plan summary as JSON
        #[arg(long)]
        json: bool,
        /// List every move
        #[arg(long)]
        all: bool,
    },
    /// Move files. Without --yes this only shows the plan
    Run {
        #[command(flatten)]
        what: What,
        /// Go ahead and move the files
        #[arg(long)]
        yes: bool,
    },
    /// List past runs
    History,
    /// Move files back
    Undo {
        /// Run number from `history`, or "last"
        run: String,
        /// Only undo what went into this folder, such as "Documents/School"
        #[arg(long)]
        folder: Option<String>,
    },
    /// Always keep a folder in one piece
    Keep {
        folder: PathBuf,
        /// Also leave a .torikeep file in it, so the choice travels with it
        #[arg(long)]
        marker: bool,
    },
}

#[derive(clap::Args)]
struct What {
    /// Folders to tidy (default: Desktop, Downloads, Documents, Pictures, Videos, Music)
    folders: Vec<PathBuf>,
    #[arg(long, default_value = "simple-by-type")]
    preset: String,
    /// When a name is taken, leave the file alone instead of adding " (2)"
    #[arg(long)]
    skip_clashes: bool,
    /// Leave files changed in the last this many seconds alone
    #[arg(long, default_value_t = 300)]
    min_age: u64,
}

impl What {
    fn request(self) -> Request {
        Request {
            places: if self.folders.is_empty() {
                Place::ALL.to_vec()
            } else {
                vec![]
            },
            folders: self.folders,
            collision: if self.skip_clashes {
                Collision::Skip
            } else {
                Collision::Suffix
            },
            min_age: self.min_age,
            ..Request::new(self.preset)
        }
    }
}

fn main() -> ExitCode {
    human_panic::setup_panic!();
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_env("TORI_LOG"))
        .with_writer(io::stderr)
        .init();
    match run(Cli::parse()) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            eprintln!("tori-cli: {e}");
            ExitCode::from(2)
        }
    }
}

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// Returns false if some files could not be moved.
fn run(cli: Cli) -> Result<bool> {
    let data_dir = cli
        .data_dir
        .or_else(Engine::default_data_dir)
        .ok_or("no app data folder found; use --data-dir")?;
    let mut engine = Engine::open(&data_dir)?;
    match cli.command {
        Command::Info => info(&engine)?,
        Command::Plan { what, json, all } => {
            let plan = engine.preview(&what.request(), Arc::default())?;
            if json {
                println!("{}", serde_json::to_string_pretty(&PlanView::new(&plan))?);
            } else {
                show(&plan, all);
            }
        }
        Command::Run { what, yes } => {
            let plan = engine.preview(&what.request(), Arc::default())?;
            show(&plan, false);
            if !yes {
                println!("\nNothing has moved. Add --yes to go ahead.");
                return Ok(true);
            }
            let token = ApprovalToken::new(plan.id(), Excluded::default());
            let bus = Bus::default();
            let (run, outcome) =
                engine.execute(plan.approve(&token)?, &Control::default(), &bus)?;
            report(&bus);
            println!("\nMoved {}. To undo: tori-cli undo {run}", outcome.moved);
            return Ok(outcome.failed == 0);
        }
        Command::History => history(&engine)?,
        Command::Undo { run, folder } => {
            let run = if run == "last" {
                let undoable = |r: &&tori_core::Run| r.undoes.is_none() && r.undone < r.moved;
                engine.history()?.iter().find(undoable).map(|r| r.id)
            } else {
                run.parse().ok().map(RunId)
            };
            let run = run.ok_or("there is no such run")?;
            let scope = folder.map_or(UndoScope::All, |label| UndoScope::Folder { label });
            let bus = Bus::default();
            let (_, outcome) = engine.undo(run, &scope, &Control::default(), &bus)?;
            report(&bus);
            println!(
                "Moved {} back. Folders Tori made are left in place, empty.",
                outcome.moved
            );
            return Ok(outcome.failed == 0);
        }
        Command::Keep { folder, marker } => {
            let folder = engine.keep_together(&folder, marker)?;
            println!("{} will be kept together.", folder.display());
        }
    }
    Ok(true)
}

fn info(engine: &Engine) -> Result<()> {
    println!("Your folders:");
    for (place, path) in user_places() {
        println!("  {:<10} {}", place.token(), path.display());
    }
    println!("\nStructures:");
    for p in engine.rule_sets()? {
        let about = if p.description.is_empty() {
            &p.name
        } else {
            &p.description
        };
        println!("  {:<18} {about}", p.id);
    }
    Ok(())
}

fn history(engine: &Engine) -> Result<()> {
    for r in engine.history()? {
        let when = jiff::Timestamp::from_second(r.started_at)?
            .to_zoned_datetime(jiff::tz::TimeZone::system())
            .strftime("%Y-%m-%d %H:%M");
        let what = match r.undoes {
            Some(of) => format!("undo of {of}"),
            None => r.preset,
        };
        println!(
            "{:>4}  {when}  {what:<18} {:<12} {} moved, {} undone, {} not moved",
            r.id,
            r.state.as_str(),
            r.moved,
            r.undone,
            r.failed
        );
    }
    Ok(())
}

fn report(bus: &Bus) {
    for p in bus.drain().problems {
        println!("Left {} in {}: {}", p.name, p.from, p.reason);
    }
}

fn show(plan: &Plan, all: bool) {
    let view = PlanView::new(plan);
    if all {
        for m in plan.moves() {
            println!(
                "{}  →  {}  ({})",
                m.src.display(),
                m.dst.display(),
                m.reason
            );
        }
        println!();
    }
    println!(
        "{} to move, {} already in place",
        view.total, view.already_in_place
    );
    for g in &view.groups {
        println!("  {:>7} → {:<32} {}", g.count, g.to, g.samples.join(", "));
    }
    if view.renamed > 0 {
        println!(
            "  {} get a number added because the name is taken",
            view.renamed
        );
    }
    if !view.units.is_empty() {
        println!("\n{} folders kept together", view.units.len());
        for u in plan.units() {
            let fate = match &u.outcome {
                UnitOutcome::Moves { to } => format!("moves whole to {to}"),
                UnitOutcome::Blocked { reason } => format!("stays: {reason}"),
                UnitOutcome::AlreadyThere => "already in place".into(),
                UnitOutcome::Mixed => "stays: no one place fits what is in it".into(),
                UnitOutcome::Stays | UnitOutcome::Chosen => "stays".into(),
            };
            println!("  {}: {}; {fate}", u.label, u.unit.signal);
        }
    }
    let mut left: BTreeMap<String, usize> = BTreeMap::new();
    for s in &view.skips {
        *left.entry(s.reason.to_string()).or_default() += s.count;
    }
    if !left.is_empty() {
        println!("\nLeft alone:");
        for (reason, count) in left {
            println!("  {count:>7} {reason}");
        }
    }
}
