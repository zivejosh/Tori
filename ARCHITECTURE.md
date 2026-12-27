# Architecture

Tori sorts people's files into folders without ever losing one. So the program is split in two: a large part that only looks and thinks, and a small part that moves files. Between them stands a plan, which a person reads and approves.

```text
scan → classify → rules → plan → (you approve) → journal → execute
```

## Where things are

| Place | What it does |
| --- | --- |
| `crates/tori-core` | The engine. `src/lib.rs` lists everything other crates may use |
| `src/scan.rs`, `units.rs`, `classify.rs` | Read the disk: files, folders to keep whole, and what kind each file is |
| `src/rules.rs`, `preset.rs`, `custom.rs` | Structures: the rules, their file format, and the ones people make |
| `src/plan/` | Turns a scan and rules into a list of moves |
| `src/journal.rs` | The history, in SQLite, in the app's own data folder |
| `src/exec/` | Moves files, and finishes after a crash |
| `src/undo.rs`, `engine.rs` | Undo; and the few calls that tie it all together |
| `crates/tori-sys` | The system calls Rust's standard library lacks |
| `crates/tori-cli` | The engine from the command line |
| `crates/tori-fixtures` | Fake folder trees, for tests |
| `src-tauri` | The desktop app's shell. Passes requests to the engine |
| `ui` | What you see, in Svelte. `ui/src/lib/bindings` is generated from the Rust types |

## What never happens

- The planner never touches the disk or reads the clock. It gets a scan and the time, and returns a plan.
- Nothing but `exec` writes to disk. `clippy.toml` bans the calls that overwrite or delete, and CI searches for them as well.
- Nothing moves that was not in the journal, on disk, first.
- No move replaces a file. The system refuses the move if the name is taken; Tori does not check first and hope.
- Nothing deletes. There is no call to delete anywhere, not even an allowed one.
- No plan runs without approval. `execute` takes a `Plan<Approved>`, and the only way to get one is to approve the very plan that was shown. The window holds a plan's ID, never the plan.
- `tori-core` does not know about Tauri. `src-tauri` has nothing the command line lacks.
- `unsafe` appears only in `tori-sys`.

## How a run survives a crash

1. The whole run is written to the journal as *pending*, in one durable step.
2. Files are renamed, 256 at a time. Just before each one, Tori checks that it is still the file that was planned.
3. The folders involved are synced, so the renames would survive a power cut.
4. Those moves are marked *done*.

If Tori stops anywhere in between, the next start looks at where each pending file really is and marks it done or cleared. If a sync fails, the run stops at once: after a failed sync the system may wrongly report success the next time.

[docs/adr](docs/adr) records why the larger choices were made.
