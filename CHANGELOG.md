# Changelog

The format follows [Keep a Changelog](https://keepachangelog.com).

## Unreleased

## 0.1.0 (beta)

The first version to download, for Windows and Linux.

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
- The app opens on a computer with no language set. Its window used to stay hidden.
- On Linux, a new file is no longer taken for one that another program had open a moment ago.
- The list of what is inside a folder is in order, whatever kind of disk it is on.
