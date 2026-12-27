# Performance

Measure before changing anything. Most of the time goes to the disk, so doing less there beats clever code.

## Budgets

Measured in December 2026 on one computer: Fedora 44, an NVMe SSD with btrfs, 22 threads, warm cache.

| What | Budget | Measured |
| --- | --- | --- |
| Plan 100,000 files | 2 s | 1.1 s |
| Move 100,000 files | Report only | 7.8 s |
| Undo 100,000 files | Report only | 7.6 s |
| Memory while planning 100,000 files | Report only | 150 MB |
| Memory allocations while planning | The same for each file, however many there are; at most 60 | 52 |
| Start to visible window | 1 s | 0.12 s |
| JavaScript in the page | 150 kB | 148 kB |
| The app, without an installer | Report only | 5.9 MB |

The window's start was timed in a container without a graphics card. Nothing has been measured on Windows or macOS, or with a cold cache.

Moving takes most of its time making sure each batch would survive a power cut; see [ADR 2](adr/0002-durable-in-batches.md). In memory, where that costs nothing, it takes 1 s.

## Decisions that came from a measurement

- **One folder lister, the standard library's.** See [ADR 1](adr/0001-one-directory-walker.md).
- **`opt-level = "s"`.** Three runs each of the 100,000-file test on the SSD: moving took 7.5 to 7.8 s with `"s"` and with `3`; planning was about 0.2 s faster with `3`. The test program is 3.8 MB with `"s"` and 5.5 MB with `3`.
- **Comparing names.** Planning 100,000 files took 0.78 s without the disk, mostly on Unicode rules that plain names do not need. Skipping them for those names brought it to 0.23 s.

## How to measure

```sh
cargo bench -p tori-core                                   # planning and classifying
cargo test -p tori-core --test alloc -- --nocapture        # allocations
cargo test --release -p tori-core --test it gate -- --ignored --nocapture
hyperfine -N --warmup 3 'target/release/tori-cli plan <folder>'
cd ui && npm run build && npm run size                     # ANALYZE=1 draws what is in it
```

The 100,000-file test uses the temporary folder. If that is in memory, as on Fedora, point `TMPDIR` at a real disk, or the time for syncing is missing. For a profile, build with `--profile profiling`.
