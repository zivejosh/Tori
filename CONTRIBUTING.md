# Contributing to Tori

Tori moves people's files, so safety comes before features. Read [ARCHITECTURE.md](ARCHITECTURE.md) first; its list of what never happens is the one thing a change may not break.

For anything large, open an issue before you write it.

## Commands

| To | Run |
| --- | --- |
| Open the app | `cd ui && npm ci && npm run tauri dev` |
| Open it on fake files | `dev/demo-app.sh` |
| Test the engine | `cargo test --workspace` |
| Test crashes at every step | `cargo test -p tori-core --features failpoints --test failpoints` |
| Test power cuts and USB drives (Linux) | `dev/vm-test.sh` |
| Lint the engine | `cargo clippy --workspace --all-targets --all-features -- -D warnings` |
| Check the interface | `cd ui && npm run lint && npm run check && npm test` |
| Tidy up formatting | `cargo fmt --all; cd ui && npm run format` |
| Update the TypeScript types after changing a Rust type | `cd ui && npm run bindings` |
| Measure | `cargo bench -p tori-core`; see [docs/PERFORMANCE.md](docs/PERFORMANCE.md) |

`dev/run.sh <command>` runs a command in a container that has everything installed and cannot see your home folder.

After changing the scanner, planner, journal or executor, also run the 100,000-file test:

```sh
cargo test --release -p tori-core --test it gate -- --ignored --nocapture
```

## Tests

- **A plan changed.** The snapshots in `crates/tori-core/tests/it/snapshots` say where every file in an awkward tree goes. If one changes, people's files go somewhere else. Read the difference, then accept it with `cargo insta review`.
- **A property test failed.** Commit the line it adds to `proptest-regressions`.
- **A test fails now and then.** Treat it as a real race until shown otherwise.

## Adding a dependency

Say in the pull request why the standard library or a crate already here will not do, how many crates it brings, whether it runs code at build time, and whether it touches files or the network. If you need less than about 100 lines of it, write those instead. New versions wait a few days before they are used.

## Good places to start

- **A translation:** copy `ui/src/locales/en.json`, translate it, and add it to `languages` in `ui/src/lib/i18n.ts`.
- **A structure:** see [docs/preset-format.md](docs/preset-format.md). The tests check that it can be read.
- **A folder Tori should keep whole:** add its marker to `units.rs`, with a test.

## Where the log is

In a `logs` folder next to the history: `~/.local/share/Tori` on Linux, `~/Library/Application Support/Tori` on macOS, `%LOCALAPPDATA%\Tori` on Windows. It names no files. Starting Tori with `TORI_LOG=debug` adds detail, which can include file names.

Contributions are under the same licences as the project: MIT and Apache 2.0.
