#![no_main]
//! Any text at all, read as a structure file.
use libfuzzer_sys::fuzz_target;

fuzz_target!(|text: &str| {
    drop(tori_core::RuleSet::parse(text));
});
