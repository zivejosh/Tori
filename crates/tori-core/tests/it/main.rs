//! Whole runs on real, temporary files. One program, because each file in
//! `tests/` would link the engine again.
#![expect(
    clippy::disallowed_methods,
    clippy::unwrap_used,
    reason = "tests change files behind Tori's back, and may stop at any surprise"
)]

#[path = "../common/mod.rs"]
mod common;

mod drives;
mod gate;
// The tree these are drawn from holds some names only Linux allows.
#[cfg(target_os = "linux")]
mod plans;
mod runs;
