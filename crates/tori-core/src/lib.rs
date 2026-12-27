//! The Tori engine.
//!
//! A pipeline in which only `exec` may change the disk. Everything before it
//! reads, decides, and hands back data the user can look at:
//!
//! scan → classify → rules → plan → *(user approves)* → journal → execute
//!
//! This file is the whole public interface. Every module is private.

mod classify;
mod custom;
mod engine;
mod error;
mod events;
mod exec;
mod journal;
mod model;
mod names;
mod places;
mod plan;
mod platform;
mod preset;
mod protect;
mod rules;
mod scan;
mod undo;
mod units;
mod view;

pub use classify::by_extension;
pub use custom::{Folder, FolderTrial, Split, Structure, Trial};
pub use engine::{Engine, HistoryRow, Kept, Request, RunSummary, Settings, Theme};
pub use error::{Error, Op, Result};
pub use events::{Bus, Control, Moved, Problem, Progress};
pub use exec::Outcome;
pub use journal::{MoveId, Run, RunId, RunState, Status};
pub use model::{
    Collision, Contents, FileEntry, Fingerprint, Kind, Move, Place, PlannedUnit, Reason, Root,
    Scan, Signal, Skip, SkipReason, Unit, UnitChoice, UnitOutcome,
};
pub use places::user_places;
pub use plan::{ApprovalToken, Approved, Draft, Plan, PlanId, PlanOptions, plan};
pub use protect::Protected;
pub use rules::{RuleSet, Template, UNSORTED, When};
pub use undo::UndoScope;
pub use view::{
    Excluded, Filter, Flow, Group, PlanView, Row, SkipGroup, Sort, Source, UnitView, rows,
};

/// A place where a test can stop the engine dead. Nothing in a normal build.
macro_rules! fail_point {
    ($name:literal) => {
        #[cfg(feature = "failpoints")]
        fail::fail_point!($name);
    };
}
pub(crate) use fail_point;

pub(crate) fn now_ns() -> i64 {
    jiff::Timestamp::now()
        .as_nanosecond()
        .try_into()
        .unwrap_or(i64::MAX)
}
