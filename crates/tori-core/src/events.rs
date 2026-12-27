//! Progress, from the engine to whoever is watching.
//!
//! The engine never waits for the UI. Counters are always exact. Individual
//! moves go into a small bounded queue and are dropped when it is full. Skips
//! and errors are never dropped.

use crate::model::{Kind, Reason, SkipReason};
use serde::Serialize;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};

/// Moves held for the UI between two redraws.
const SAMPLE_LIMIT: usize = 64;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Moved {
    pub name: String,
    pub from: String,
    pub to: String,
    pub kind: Kind,
    pub reason: Reason,
    pub is_dir: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Problem {
    pub name: String,
    pub from: String,
    pub to: String,
    pub reason: SkipReason,
}

/// What happened since the last drain, plus running totals.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Progress {
    pub total: u64,
    pub moved: u64,
    pub skipped: u64,
    /// Exact number of arrivals and departures so far, by folder.
    pub arrived: HashMap<String, u64>,
    pub left: HashMap<String, u64>,
    #[cfg_attr(feature = "ts", ts(as = "Vec<Moved>"))]
    pub samples: VecDeque<Moved>,
    /// Moves since the last drain that are not in `samples`, by destination.
    pub unsampled: HashMap<String, u64>,
    pub problems: Vec<Problem>,
}

#[derive(Default)]
pub struct Bus(Mutex<Progress>);

impl Bus {
    fn lock(&self) -> MutexGuard<'_, Progress> {
        // Plain counters: still usable if a watcher panicked while holding it.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn start(&self, total: u64) {
        *self.lock() = Progress {
            total,
            ..Progress::default()
        };
    }

    pub(crate) fn moved(&self, event: Moved) {
        let mut p = self.lock();
        p.moved += 1;
        *p.arrived.entry(event.to.clone()).or_default() += 1;
        *p.left.entry(event.from.clone()).or_default() += 1;
        if p.samples.len() < SAMPLE_LIMIT {
            p.samples.push_back(event);
        } else {
            *p.unsampled.entry(event.to).or_default() += 1;
        }
    }

    pub(crate) fn problem(&self, event: Problem) {
        let mut p = self.lock();
        p.skipped += 1;
        p.problems.push(event);
    }

    /// Take what is new and leave the totals in place.
    pub fn drain(&self) -> Progress {
        let mut p = self.lock();
        let out = p.clone();
        p.samples.clear();
        p.unsampled.clear();
        p.problems.clear();
        out
    }
}

const RUNNING: u8 = 0;
const PAUSED: u8 = 1;
const CANCELLED: u8 = 2;

/// Pause and Cancel, checked between moves.
#[derive(Default)]
pub struct Control {
    state: AtomicU8,
    gate: Mutex<()>,
    changed: Condvar,
}

impl Control {
    fn set(&self, state: u8) {
        let _gate = self.gate.lock().unwrap_or_else(PoisonError::into_inner);
        // Cancel is final.
        if self.state.load(Ordering::SeqCst) != CANCELLED {
            self.state.store(state, Ordering::SeqCst);
        }
        self.changed.notify_all();
    }

    pub fn pause(&self) {
        self.set(PAUSED);
    }

    pub fn resume(&self) {
        self.set(RUNNING);
    }

    pub fn cancel(&self) {
        self.set(CANCELLED);
    }

    /// Block while paused. Returns false once cancelled.
    pub(crate) fn proceed(&self) -> bool {
        if self.state.load(Ordering::SeqCst) == RUNNING {
            return true;
        }
        let mut gate = self.gate.lock().unwrap_or_else(PoisonError::into_inner);
        while self.state.load(Ordering::SeqCst) == PAUSED {
            gate = self
                .changed
                .wait(gate)
                .unwrap_or_else(PoisonError::into_inner);
        }
        self.state.load(Ordering::SeqCst) == RUNNING
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn busy_runs_drop_samples_but_never_counts_or_problems() {
        let bus = Bus::default();
        bus.start(1000);
        for i in 0..900 {
            bus.moved(Moved {
                name: i.to_string(),
                from: "Downloads".into(),
                to: "Documents".into(),
                kind: Kind::Document,
                reason: Reason::CatchAll,
                is_dir: false,
            });
        }
        for i in 0..100 {
            bus.problem(Problem {
                name: i.to_string(),
                from: "Downloads".into(),
                to: "Documents".into(),
                reason: SkipReason::Changed,
            });
        }
        let p = bus.drain();
        assert_eq!((p.moved, p.skipped, p.problems.len()), (900, 100, 100));
        assert_eq!(p.arrived["Documents"], 900);
        assert_eq!(p.samples.len() as u64 + p.unsampled["Documents"], 900);
        let p = bus.drain();
        assert_eq!((p.moved, p.samples.len(), p.problems.len()), (900, 0, 0));
    }

    #[test]
    fn cancel_wakes_a_paused_run() {
        let control = std::sync::Arc::new(Control::default());
        control.pause();
        let other = control.clone();
        let waiting = std::thread::spawn(move || other.proceed());
        control.cancel();
        assert!(!waiting.join().unwrap());
        control.resume();
        assert!(!control.proceed());
    }
}
