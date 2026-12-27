# 1. List folders with the standard library

December 2026. Accepted.

## Why this came up

The first draft used `jwalk`. Its page on docs.rs now says it is unmaintained and points to `dua-core`.

## What was measured

Listing every file and reading its size and date, in a release build with a warm cache, median of 15 runs:

| | 50,000 files in one folder | 65,532 files, deeply nested |
| --- | --- | --- |
| standard library, `read_dir` | **107 ms** | 220 ms |
| `walkdir` | 140 ms | 282 ms |
| `jwalk`, 1 and 8 threads | 185 and 180 ms | 320 and 39 ms |
| `dua-core`, 1 and 8 threads | 167 and 200 ms | 175 and 128 ms |

## Decision

Use `std::fs::read_dir`. It is fastest on one big folder, which is what Downloads and Desktop are, and it needs no dependency.

## What follows

Deep trees are slower than they could be. Tori rarely reads those: most deep folders are kept whole. Reading in parallel would also slow down hard disks and USB sticks.
