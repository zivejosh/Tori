//! The parts that only think, measured without a disk.
//!
//!   cargo bench -p tori-core
#![expect(clippy::unwrap_used, reason = "a benchmark may stop at any surprise")]

#[path = "../tests/common/made_up.rs"]
mod made_up;

use divan::{AllocProfiler, Bencher, black_box};
use tori_core::{RuleSet, by_extension, plan};

#[global_allocator]
static ALLOC: AllocProfiler = AllocProfiler::system();

fn main() {
    divan::main();
}

#[divan::bench(args = ["pdf", "jpg", "zzz"])]
fn classify(ext: &str) -> bool {
    by_extension(black_box(ext)).is_some()
}

#[divan::bench(args = [1_000, 100_000], sample_count = 20)]
fn plan_files(bencher: Bencher<'_, '_>, count: usize) {
    let rules = RuleSet::parse(made_up::PRESET).unwrap();
    let scan = made_up::scan(count);
    bencher.bench_local(|| plan(black_box(&scan), &rules, &made_up::options()));
}
