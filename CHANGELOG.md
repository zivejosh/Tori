# Changelog

The format follows [Keep a Changelog](https://keepachangelog.com).

## Unreleased

### Added

- Command line tool: preview, tidy, undo, history.
- Desktop app: choose folders, pick or make a structure, check the plan, watch it happen, undo.
- Three structures: simple by type, Downloads cleanup, photos by date.
- A small log for finding faults. It names no files and stays on your computer.

### Changed

- The app is started from `ui` (it was `apps/desktop`).
- History from earlier drafts is upgraded the first time it is opened. Earlier drafts cannot open it after that.
- Structure files start with `schema_version = 1`.

### Fixed

- A move is recorded as done only once it would survive a power cut.
- A file replaced by another one between the preview and the move is left alone, even if both have the same size.
