# Where this draft stands

This is a first draft of Phase 0 (engine and command line) and Phase 1 (desktop app) from [DEV_PLAN.md](DEV_PLAN.md). Phases 2 to 4 are not started, because the plan makes each gate a hard stop. One part of Phase 2 came early on request: making your own structure.

**No gate has passed yet.** Each one needs Windows, macOS and Linux, and Phase 1's also needs testers. Do not run Tori on files you care about.

## What has been checked

| | Linux | Windows | macOS |
| --- | --- | --- | --- |
| Engine and app compile | Yes | Type-checked only | Type-checked only |
| Engine tests | Pass | Not run | Not run |
| 100,000 files tidied and undone, contents unchanged | Pass | Not run | Not run |
| Crash at every step, and crash again while recovering | Pass | Not run | Not run |
| Program killed at random moments | Pass | Not run | Not run |
| Power cut during a run (virtual machine, ext4) | Pass, 24 of 24 | Not run | Not run |
| FAT32, exFAT and NTFS drives | Pass | Not run | Not run |
| App used by hand, on fake files | Yes | Not built | Not built |

"Type-checked" means the compiler accepts the Rust code for that system. Nothing has been linked or started there.

The workflows for CI, nightly tests and releases have been checked for mistakes with a linter, but have never run. No installer has been built.

## Phase 1 features left out or different

- **Signed builds.** They need paid accounts. See [RELEASING.md](RELEASING.md).
- **Saved web pages** stay where they are. The plan would move the page and its `_files` folder together, but those are two moves, and stopping between them would break the page.
- **Links with a relative target** stay where they are, because moving them breaks them.
- **Undo leaves empty folders behind.** The plan says Tori never deletes, so it does not remove folders it made.
- **Files in use** are not detected on macOS.
- **On FAT and exFAT drives,** undo may refuse folders that were moved whole once the drive has been reconnected, because their IDs change. Single files are recognised by size and time instead.
- **Changing where a group goes** is not offered for Photos by date, which uses a folder per month.
- **Real file icons** from the system are not used; the app draws its own.
- **The detector's test corpus** is a small set of made-up folders, not the collection of real ones the plan asks for.

## Where this differs from the codebase guide

The code follows the guide's checklist. These points differ, on purpose or for now:

- **Copying between drives, watching folders and plugins** are not there, as the guide says. A move to another drive is refused.
- **A development build may be used on real folders.** The guide says never to; the owner decided otherwise.
- **Moves in flight** are drawn as page elements, not on a canvas. There are at most five.
- **Progress** is one kind of message, so it is not a tagged enum.
- **Vite's target** is Safari 16 and Chrome 111, not 13 and 105, because the styles need them.
- **TypeScript is version 6.** ESLint's TypeScript support does not cover version 7 yet.
- **Not done:** exporting diagnostics or offering a report after a crash, a warning for hard links, a two-step rename for changes of case only (no structure asks for one), instruction counts and program size as CI gates, `dm-log-writes` (the virtual machine test covers part of it), `cargo-auditable`, `missing_docs`, and `CODEOWNERS`, which waits for co-maintainers.
- **`cargo vet`** accepts 387 of 476 crates without an audit. That list should shrink.

## Making your own structure

The editor covers folders in any order, rules by kind, name, file ending, size, age, photo year and origin, subfolders by date or file ending, and live counts of matching files. Still missing from the plan's designer: drag and drop, import and export, and patterns in names. The live counts cover loose files only, so a plan can show more when whole folders move too.

## Choices made on the plan's open questions

- **Interface framework:** Svelte.
- **Look:** Material 3 tonal surfaces and soft, moulded shapes with no outlines or shadows, and `#a00366` as the only accent. Headings use Gabarito (SIL Open Font License), bundled with the app.
- **Keep tidy:** Phase 3, as the roadmap says.
- **License:** MIT or Apache 2.0, the plan's first suggestion. The app is now called Tori. The plan was written when it was called Tidy, so it still uses that name.

## Worth deciding

- **Desktop shortcuts.** The plan says shortcuts are "moved as themselves", so the default structure moves them into `Downloads/Other`. Many people start their apps from there.
