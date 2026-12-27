//! How much memory work each file costs. A program of its own, because it
//! counts every allocation in the process.
#![expect(clippy::unwrap_used, reason = "a test may stop at any surprise")]

#[path = "../common/made_up.rs"]
mod made_up;

use tori_core::{RuleSet, by_extension, plan};

#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

fn allocations(job: impl FnOnce()) -> u64 {
    let before = dhat::HeapStats::get().total_blocks;
    job();
    dhat::HeapStats::get().total_blocks - before
}

#[test]
fn each_file_costs_a_small_fixed_amount() {
    let _profiler = dhat::Profiler::builder().testing().build();
    let names = allocations(|| {
        for ext in ["pdf", "jpg", "tar", "nothing"] {
            std::hint::black_box(by_extension(ext));
        }
    });
    assert_eq!(names, 0, "recognising a file type");

    let rules = RuleSet::parse(made_up::PRESET).unwrap();
    let per_file = |count: usize| {
        let scan = made_up::scan(count);
        allocations(|| drop(plan(&scan, &rules, &made_up::options()))) / count as u64
    };
    let (few, many) = (per_file(1_000), per_file(20_000));
    println!("{few} allocations a file for 1,000 files, {many} for 20,000");
    assert!(many <= few, "the cost of a file grows with their number");
    assert!(many <= 60, "{many} allocations a file");
}
