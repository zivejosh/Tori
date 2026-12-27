# Desktop file organizer: development plan

Dec 26, 2026

## Summary

Build a free, open-source desktop app (working name **Tidy**) that sorts a person’s files into a clear folder structure, shows every move before and while it happens, and can undo all of it. It does only two things to the disk: it creates folders and moves files into them, the same as `mkdir` and `mv`. It never edits a file’s contents, never overwrites a file, and never deletes one.

- **Who it is for:** people who don’t organize their computers (friends and family on Windows and macOS first), plus Linux users like the author.
- **Medium:** a desktop app. A web app cannot reliably walk and move files across a whole user folder: the browser’s folder access API is experimental, not Baseline, HTTPS-only and needs a click per folder ([MDN](https://developer.mozilla.org/en-US/docs/Web/API/Window/showDirectoryPicker)).
- **Stack:** a Rust core engine (scanning, classifying, planning, moving, undo journal) inside a Tauri 2 shell with a TypeScript web UI. Rust gives C++-level speed with memory safety for code that moves people’s files; Tauri ships an installer around 8.6 MiB against 244 MiB for Electron in one measured comparison ([Hopp](https://dev.to/gethopp/tauri-vs-electron-performance-bundle-size-and-the-real-trade-offs-1el4)).
- **Core promise:** plan first, show the plan, move only after the user approves, record every move in a crash-safe journal, and offer one-click undo.

The three risks that matter most:

1. **Losing or overwriting a file during a move.** Standard rename calls overwrite an existing destination (Rust’s `std::fs::rename` does, per its [docs](https://doc.rust-lang.org/std/fs/fn.rename.html)) and fail across drives. The engine must use no-overwrite renames, copy-verify-delete across volumes, and write the journal before each move.
2. **Moving files the user or the system depends on.** App data, project folders, photo libraries and cloud-sync folders (OneDrive, iCloud, Dropbox) break when moved. A protected-paths list, detection of folders that have a purpose (coding projects, unzipped downloads, app installs, folders the user made) and cloud-placeholder detection are part of the MVP, not later polish.
3. **Trust.** One bad run and nobody uses the app again. Dry-run preview by default, a visible activity view, plain-language explanations for each move, and undo are what make a non-technical user willing to press Go.

## What the software does and the user flow

Tidy turns a messy set of folders into a chosen structure in five steps, and nothing on disk changes until step 4.

1. **Welcome and scope.** The app asks which places to tidy, with the user’s own Desktop, Downloads, Documents, Pictures, Videos and Music pre-ticked. It finds these folders the way the OS defines them (Windows Known Folders, macOS home folders, Linux `xdg-user-dirs`, which can be localized and renamed per user, per [freedesktop.org](https://www.freedesktop.org/projects/xdg-user-dirs/)). System folders are not offered.
2. **Pick a structure.** The user picks a preset (see Presets) or opens the designer to draw their own. Each preset shows a small preview tree and one sentence on who it suits.
3. **Scan and preview (dry run).** The engine scans, classifies and builds a plan: a list of proposed moves. The user sees the before and after trees side by side, with counts per folder (“312 files → Documents/School”). They can untick any file or folder, change where a group goes, or mark a folder “leave alone”. Skipped items are listed with the reason (in use, cloud-only, protected).
4. **Organize (live run).** On Go, the activity view shows files flying from the old tree to the new one, with a running narration of what is happening and why. Pause and Cancel stay visible the whole time.
5. **Summary and undo.** A summary shows what moved, what was skipped and why, and offers **Undo all** and per-folder undo. The journal keeps every past run, so undo also works days later.

After the first run, the user can switch on **Keep tidy**: the app watches Desktop and Downloads and files new arrivals with the same rules, after a short delay so a download in progress is never touched. Keep-tidy moves appear in a daily digest and in the undo history.

What Tidy never does: change a file’s contents, delete a file, empty the trash, upload anything, or touch folders outside the chosen scope. The only name change Tidy ever makes is a suffix like “ (2)” when two different files would otherwise share a name in the same folder, and the user can choose to skip or be asked instead.

## Recommended platform and stack

Build a desktop app for Windows, macOS and Linux with a Rust core and a Tauri 2 shell. All three platforms are targets from day one, because the people who need the app most are on Windows and macOS, and the author tests on Linux.

### Why desktop, not web

- The app needs to walk whole user folders, move files across drives, detect locked and cloud-only files, and watch folders in the background. Only native code can do all of that.
- The browser’s folder access (`showDirectoryPicker`) is experimental, not Baseline, needs HTTPS and a user click, and the browser may refuse folders it considers too sensitive ([MDN](https://developer.mozilla.org/en-US/docs/Web/API/Window/showDirectoryPicker)).
- A desktop app keeps everything local, which is the privacy promise users need to hear.

### Recommended stack

| Layer | Choice | Why |
| --- | --- | --- |
| Core engine | Rust library crate (`tidy-core`) | Native speed, no garbage collector, memory safety for code that moves user data; Cargo makes cross-platform builds simple |
| Command line | Rust binary (`tidy-cli`) on the same core | Scriptable dry runs for testing and power users, like the [organize](https://github.com/tfeldmann/organize) CLI |
| Desktop shell | [Tauri 2](https://v2.tauri.app/security/capabilities/) | Small installers, Rust backend, a capability system that limits what the UI can call |
| UI | TypeScript with Svelte or React, Vite | Large contributor pool; web animation tools for the activity view |
| Journal and index | SQLite (via `rusqlite`) | All-or-nothing commits that survive crashes and power loss ([SQLite](https://www.sqlite.org/atomiccommit.html)) |
| Directory walk | [jwalk](https://github.com/Byron/jwalk) (parallel), `walkdir` as fallback | About 4x `walkdir` for sorted results with metadata, by the author’s tests |
| File type sniffing | [infer](https://docs.rs/crate/infer/latest) | Magic-number detection with no system database |
| Photo dates | `kamadak-exif` (pure Rust EXIF reader) | Sort photos by when they were taken, not when copied |
| Duplicate check | [BLAKE3](https://github.com/BLAKE3-team/BLAKE3) | Much faster than SHA-256, parallel, public domain or Apache 2.0 |
| Folder watching | [notify](https://docs.rs/crate/notify) + `notify-debouncer-full` | inotify, FSEvents and ReadDirectoryChangesW behind one API |

### What about C++?

C++ would be fast enough, but Rust is the better fit for this project.

- **Safety:** a memory bug in a file mover can corrupt paths or skip journal writes. Rust rules out that class of bug at compile time.
- **UI:** C++ means Qt in practice. Qt under LGPLv3 requires shipping or offering Qt’s source, allowing users to relink, and usually dynamic linking ([Qt](https://www.qt.io/development/open-source-lgpl-obligations)). That is workable for open source, but it adds release work.
- **Contributors:** Rust is the most admired language in the 2025 Stack Overflow survey at 72.4% ([survey](https://survey.stackoverflow.co/2025/technology/)), and the UI layer draws from the much larger TypeScript pool (43.6% usage).

### Alternatives considered

| Option | Strengths | Why not first choice |
| --- | --- | --- |
| Electron + Node | Same Chromium everywhere, huge ecosystem | 244 MiB vs 8.6 MiB bundle and about 409 MB vs 172 MB memory in one test ([Hopp](https://dev.to/gethopp/tauri-vs-electron-performance-bundle-size-and-the-real-trade-offs-1el4)); 20-item security checklist to follow ([Electron](https://electronjs.org/docs/latest/tutorial/security)) |
| Qt (C++ or QML) | Native widgets, very fast | LGPL obligations, slower contributor onboarding |
| Flutter (Dart) | Polished custom UI, one renderer | File engine would be Dart or a Rust bridge anyway; desktop plugins must each support all three OSes ([Flutter](https://docs.flutter.dev/platform-integration/desktop)) |
| .NET MAUI | Good on Windows | No official Linux support ([Microsoft Q&A](https://learn.microsoft.com/en-us/answers/questions/1637588/will-net-maui-include-official-support-for-linux)) |
| Avalonia (.NET) | MIT, runs on Windows, macOS and Linux, production users ([GitHub](https://github.com/avaloniaui/avalonia)) | Best pick if the team prefers C#; smaller hobbyist pool than TypeScript |

The main Tauri trade-off is that it uses each OS’s own web engine (WebView2, WKWebView, WebKitGTK), so the UI must be tested on all three ([Hopp](https://dev.to/gethopp/tauri-vs-electron-performance-bundle-size-and-the-real-trade-offs-1el4)). Keep the activity view’s animation to CSS transforms and a canvas, which all three engines handle well.

## Architecture and how it works

The engine is a pipeline where only one stage, the executor, is allowed to change the disk. Every earlier stage is read-only and produces data the UI can show.

*Diagram: Only the executor moves files, and nothing ever edits them (engine architecture · read-only stages above, the one writer below)*

Desktop UI (TypeScript in the Tauri webview) · Preview, designer, activity view, undo history. No direct file access: it can only call the engine's commands.\
tidy-core (Rust library, shared with tidy-cli)\
commands: scan, plan, execute, undo\
progress events\
Scanner · walks the folders\
Classifier · kind of each file\
Rule engine · which folder wins\
Planner · moves and reasons\
plan the user approved\
new files\
Watcher · Keep-tidy mode\
Undo · journal in reverse\
Journal · SQLite, written first\
Executor · only part that moves\
safe moves\
Your files on disk

The top row of the engine only reads and decides; the plan goes back to the UI for approval, and only then does the executor move files, logging each move in the journal first.

### Components

| Component | Job | Touches disk? |
| --- | --- | --- |
| Scanner | Walks the chosen folders in parallel, collects path, size, times, file ID (inode or NTFS file ID), attributes, cloud state | Reads metadata only |
| Classifier | Assigns each file a kind (document, image, video, audio, archive, installer, code, other) and facts (photo date, keywords in name) | Reads the first few KB of ambiguous files, read-only |
| Rule engine | Matches files to destination folders using the chosen preset or custom design; first matching rule wins, a catch-all “Unsorted” rule ends every set | No |
| Planner | Turns matches into a Plan: an ordered list of `Move { src, dst, reason }`, with conflicts resolved and skips explained | No |
| Executor | Carries out an approved Plan one move at a time, using the safe-move procedure in Safety guarantees | Yes, the only part that creates folders and moves files |
| Journal | SQLite database recording every planned and finished move, with the file’s size, mtime and file ID | Its own database file |
| Undo | Reads the journal backwards and moves files back after checking each one is unchanged | Yes, through the executor |
| Watcher | In Keep-tidy mode, listens for new files and feeds them through the same pipeline after a settle delay | Through the executor |
| Event bus | Streams progress events (scanned, planned, moved, skipped, error) to the UI | No |

### How the parts talk

- The core is a plain Rust library with no UI code. The CLI and the Tauri app are two thin front ends on it, so every feature is testable from the command line.
- The UI calls a small set of Tauri commands: `scan`, `plan`, `execute(plan_id)`, `pause`, `cancel`, `undo(run_id)`. Tauri capabilities restrict the UI to exactly these commands and give it no raw file-system access ([Tauri](https://v2.tauri.app/security/capabilities/)). A compromised or buggy UI therefore cannot delete files.
- Progress flows the other way as events over a Tauri channel. The engine never waits for the UI: it pushes events into a bounded queue and the UI samples them, so animation cannot slow down or block a move.
- Presets and custom designs are stored as versioned TOML files (like organize’s YAML rules, [organize](https://github.com/tfeldmann/organize)), so they can be shared, diffed and reviewed.

### Classification, in order of cost

1. **Bundles and protected paths first.** A folder containing `.git`, `package.json`, `Cargo.toml`, a `.photoslibrary`, an `.app` bundle and the like is treated as one unit and never opened up. Unzipped downloads and user-made folders are detected here too (see Folders kept whole).
2. **Extension** (free): covers most files.
3. **Magic bytes** (a few KB read) when the extension is missing, wrong or ambiguous, using [infer](https://docs.rs/crate/infer/latest).
4. **Metadata** only where a rule needs it: EXIF date for photos, page count or title for PDFs.
5. **Optional local AI (later phase):** a small on-device model that reads document text to suggest categories like School or Finance. Off by default, never sends data anywhere, always shown as a suggestion the user confirms.

## Preset organization systems and the custom designer

Ship six presets, with **Simple by type** as the default because it needs no decisions and works for anyone.

| Preset | Top-level structure | Best for | Needs |
| --- | --- | --- | --- |
| Simple by type (default) | Documents, Images, Videos, Music, Archives, Installers, Other | Anyone who wants it clean today | Extension and magic bytes |
| Downloads cleanup | Downloads/Installers, Archives, Documents, Images, “Older than 30 days - review” | A Downloads folder with years of clutter | Type plus date added |
| Photos by date | Pictures/2026/2026-12, with a “No date” folder | Phone dumps and camera imports | EXIF date taken, file time as fallback |
| Student | School/2026 Fall/Course name, plus Personal and Media | Students like the author | Course names from the user, filename keywords |
| Life areas (PARA-style) | Projects, Areas, Resources, Archive | People who already think in projects | User assigns a few keywords per area |
| Numbered areas (Johnny.Decimal-style) | 10-19 Life admin, 20-29 Work, each with numbered categories | Users who want a fixed, findable index | User names areas and categories |

The numbered preset follows Johnny.Decimal’s three levels (areas, categories inside areas, IDs inside categories) and its advice to keep categories few and broad ([Johnny.Decimal](https://johnnydecimal.com/documentation/areas-and-categories)). Every preset ends with an Unsorted folder, so no file is ever left without a place, and Unsorted is shown in the summary as something to look at.

Every preset sorts loose files only. Folders with a purpose (projects, unzipped downloads, app installs, libraries and folders the user made) are kept whole: they stay put or move as one folder into the matching place, as set out in Folders kept whole. In the Student preset, for example, a folder the user already named “Biology 101” moves whole into School rather than being split into Documents and Images.

### Custom designer

The designer lets a user draw their folder tree and say what belongs in each folder, with live feedback from their real files.

- **Canvas tree:** folders are cards that can be added, renamed, dragged and nested. Start from any preset or a blank canvas.
- **“What goes here” rules:** each folder card holds plain-language chips: *is a* (PDF, photo, video…), *name contains*, *came from* (Downloads, Desktop), *taken in* (year), *bigger than*, *older than*. Power users can open an advanced panel with globs and regex.
- **Path tokens:** folder names can use tokens such as `{year}`, `{month}`, `{ext}` to create subfolders automatically.
- **Live counts:** after one scan, each card shows how many files would land there (“142 files”) and a few sample names. Clicking the count opens the list.
- **Conflict hints:** when two folders’ rules match the same file, the designer highlights both and asks which one wins; order is shown as a number on each card.
- **Validation before saving:** illegal folder names (Windows reserved names like `CON` or `NUL`, characters such as `<>:"/\|?*`, trailing spaces or dots, per [Microsoft](https://learn.microsoft.com/nl-nl/windows/win32/fileio/naming-a-file)) are flagged as the user types, even on macOS and Linux, so a design works on every OS.
- **Share:** export a design as a small file and import it on another computer, so one person can set up the system for the whole family.

## Real-time activity view and UI/UX design

The activity view makes the work visible and calm: users should be able to glance at it and know what is moving, where, and why.

### Activity view layout

- **Left: the old tree.** The scanned folders, with each folder’s count dropping as files leave.
- **Right: the new tree.** The chosen structure, with folders filling and counts rising.
- **Middle: the flight lane.** File chips (icon plus name) glide from the left tree to their target folder on the right. Each chip lasts about half a second.
- **Bottom: the narration.** A running, plain-language log, one line per action: “Moved *tax-return-2025.pdf* from Downloads to Documents/Finance, because it is a PDF with ‘tax’ in its name.” This is the “dictation” from the brief. An optional voice mode can read the summary lines aloud using the OS’s built-in speech.
- **Top: progress.** A determinate bar with “4,212 of 9,870 files” and the current folder. Apple’s guidance is to use determinate progress where possible, keep it moving, describe the task precisely, and offer Cancel and Pause ([Apple HIG](https://developer.apple.com/design/human-interface-guidelines/progress-indicators.md)). The scan stage uses an indeterminate bar until the file count is known, then switches.

### Keeping the animation honest at scale

A real run can move 50,000 files in seconds, faster than any eye can follow. The view must not slow the engine down to look good.

- The engine moves at full speed and emits events; the UI samples them.
- At most a few chips fly at once. When moves outpace the animation, chips become representative (“+1,240 more PDFs”) while the counters stay exact.
- Skips and errors are never sampled away: each gets its own amber line in the narration and a badge on its folder.
- A **Details** toggle swaps the animation for a sortable table of every move, for users who want the facts.

### UI/UX principles

The design follows Nielsen Norman Group’s usability heuristics ([NN/g](https://www.nngroup.com/articles/ten-Usability-heuristics/)), with these the most important here:

| Heuristic | How Tidy applies it |
| --- | --- |
| Visibility of system status | Preview before Go; live counts and narration during the run; summary after |
| User control and freedom | Untick anything in the preview; Pause and Cancel always visible; Undo all, per folder, per file, even days later |
| Error prevention | Dry run by default; protected folders cannot be selected; the first run asks for one explicit confirmation showing the file count |
| Match with the real world | Plain words (“Your photos from 2024”), no paths unless asked; reasons in every narration line |
| Recognition over recall | Presets shown as trees, not described; the designer shows sample files on each folder |
| Help users recover from errors | Each skipped file says why and what to do (“Close Word, then press Retry”) |

### Platform feel and visual style

- Follow each OS’s conventions for window controls, menus, keyboard shortcuts (Cmd vs Ctrl) and dialogs. Use system fonts and respect the OS light or dark mode.
- One calm accent color for moves, amber for skips, red only for real errors. Rounded file chips with the real file icon where the OS provides one.
- First run takes under a minute: three screens (scope, structure, preview) with sensible defaults, so a family member can click through without reading.

### Accessibility

- **Reduced motion:** respect `prefers-reduced-motion` and an in-app switch. Flying chips become a simple fade and counter update. WCAG 2.3.3 asks that motion triggered by interaction can be turned off ([W3C](https://w3.org/WAI/WCAG21/Understanding/animation-from-interactions)).
- **Screen readers:** the narration is an ARIA live region set to polite, throttled to one summary line every few seconds so it is not overwhelming. Trees use proper tree roles with keyboard navigation.
- **Keyboard:** every action, including the designer, works without a mouse; visible focus rings.
- **Contrast and color:** text meets WCAG AA contrast; status is never shown by color alone (icons and words too).
- **Localization:** all strings in translation files from the start; folder names in presets are translated, and Linux’s localized user folders are read from `user-dirs.dirs` ([freedesktop.org](https://www.freedesktop.org/projects/xdg-user-dirs/)).

## Safety guarantees

Tidy only creates folders and moves files into them; it never edits, overwrites or deletes a file. That rule is broken down into six promises, each enforced in code and covered by tests, not left to convention.

1. **Contents are never changed.** The engine opens files read-only, and only to sniff type or read metadata. A same-volume move is a rename, which changes only the directory entry. Timestamps are kept on cross-volume copies.
2. **Nothing is overwritten.** Every rename uses a no-replace call: `renameat2` with `RENAME_NOREPLACE` on Linux, which fails with `EEXIST` instead of replacing ([man7](https://www.man7.org/linux/man-pages/man2/renameat2.2.html)); `renamex_np` with `RENAME_EXCL` on macOS; `MoveFileExW` without the replace flag on Windows. Plain `std::fs::rename` is banned in the codebase by a lint, because it replaces an existing destination ([Rust docs](https://doc.rust-lang.org/std/fs/fn.rename.html)).
3. **Nothing is deleted.** The only removal is the source copy after a verified cross-volume copy. Tidy has no delete, trash or dedupe-and-remove action; duplicates are reported, not removed.
4. **Every move is journaled before it happens.** The journal row is committed in SQLite before the rename and marked done after, so a crash at any moment leaves a record that recovery can finish or roll back ([SQLite](https://www.sqlite.org/atomiccommit.html)).
5. **Everything can be undone.** Undo checks each file still has the size, mtime and file ID it had when moved, then moves it back with the same safe procedure. Changed or missing files are reported, never forced.
6. **Protected places are never touched.** See the list below.

### Why “just mkdir and mv” still needs one check

Tidy really is `mkdir` and `mv`. The only extra work is refusing the cases where a plain `mv` would destroy something.

- **A plain move replaces a same-named file without asking.** GNU `mv`’s default replaces existing files at the destination ([GNU coreutils](https://www.gnu.org/software/coreutils/manual/html_node/mv-invocation.html)), and Rust’s rename and Windows behave the same way ([Rust docs](https://doc.rust-lang.org/std/fs/fn.rename.html)). If Downloads and Documents both hold a different `Resume.pdf`, a plain move would silently destroy one of them.
- **So Tidy uses the no-clobber form of the move,** which fails if the name is already taken. When it fails, Tidy does what the user chose: add a suffix (`Resume (2).pdf`), skip the file, or ask. The plan shows every such case before anything moves.
- **A move across drives is a copy under the hood.** `mv` copies the file, then removes the original only if the copy succeeded ([GNU coreutils](https://www.gnu.org/software/coreutils/manual/html_node/mv-invocation.html)). Tidy does the same and adds one step: it checks the copy matches the original (same size and hash) before removing the original.
- **A move on the same drive changes only the folder listing,** never the file itself: same bytes, same timestamps.

### Safe move procedure

1. Re-check the source just before moving: same size, mtime and file ID as in the plan; not in use; not a cloud-only placeholder.
2. Create the destination folder if needed and write the journal row (`pending`).
3. **Same volume:** no-replace rename. Done in microseconds, contents untouched.
4. **Different volume:** a rename fails here (`EXDEV` on Linux, [man7](https://www.man7.org/linux/man-pages/man2/renameat2.2.html)), and Windows cannot move a folder across volumes and drops the file’s security descriptor on a cross-volume file move ([Microsoft](https://learn.microsoft.com/en-us/windows/desktop/api/winbase/nf-winbase-movefile)). So Tidy moves files one at a time: copy to a hidden temporary name in the destination folder, flush to disk, compare size and BLAKE3 hash with the source, rename the temporary file to its final name (no replace), copy timestamps, then remove the source.
5. Mark the journal row `done`. On any failure, mark it `failed`, leave the source where it was, and report it.
6. On the next start, the app finds any `pending` rows and resolves them: if the file is at the destination and verifies, mark done; if it is still at the source, clear the row; if a temporary copy exists, remove the temporary copy.

### Never-touch list (default, user can add to it)

- **System and app folders:** Windows (`C:\Windows`, `Program Files`, `ProgramData`, `AppData`), macOS (`/System`, `/Library`, `~/Library`, `/Applications`), Linux (`/usr`, `/etc`, `/opt`, and dot-folders such as `~/.config`, `~/.local`).
- **Anything hidden** (dot-files on macOS and Linux, hidden or system attribute on Windows).
- **Bundles and projects** treated as one unit, never opened: `.app`, `.photoslibrary`, `.fcpbundle`, folders with `.git`, `package.json`, `Cargo.toml`, `*.sln`, game install folders, virtual machine folders. Unzipped downloads and folders the user built on purpose are kept whole too; the full detection rules are in Folders kept whole.
- **Cloud sync roots** are allowed only as whole-folder scope the user explicitly picks; Tidy never moves files out of or into a sync root without saying so in the preview (see Problems).
- **Shortcuts and aliases** are moved as themselves; symlinks are never followed during a scan, to avoid loops and moving files that live elsewhere.
- **Files in use, partially downloaded files** (`.crdownload`, `.part`, `.download`), and files modified in the last few minutes.

## Folders kept whole

Before sorting any file, Tidy decides for every folder whether it is a **unit** (a folder with a purpose, like a coding project or an unzipped download) or a **pile** (loose files waiting to be sorted). Only piles are sorted file by file. Units are left in place or moved whole, never broken apart. When the signals are unclear, the folder is treated as a unit: a wrong “keep together” costs nothing, while a wrong “break apart” can ruin a project.

### How a folder is judged

The scanner checks folders top-down and stops descending as soon as it finds a unit, which also saves time on folders like `node_modules`. Signals are grouped by how certain they are.

| Level | Signals | Default verdict | User can change it? |
| --- | --- | --- | --- |
| 1. Certain | The user’s own “do not organize” mark; OS packages (macOS directories whose extension is registered as a package, such as `.app` or `.photoslibrary`); a `.git` folder or `.git` file; `pyvenv.cfg`; `CACHEDIR.TAG`; `.nomedia`; names ending `.noindex` or `.nosync`; a Windows folder customized with `desktop.ini` | Leave in place | Only by removing the mark or a warned override |
| 2. Strong | Project files: `package.json`, `Cargo.toml`, `pyproject.toml`, `pom.xml`, `build.gradle`, `CMakeLists.txt`, `Makefile`, `go.mod`, `*.sln`, `*.csproj`, `*.xcodeproj`, `project.godot`, `*.uproject`, Unity’s `Assets` plus `ProjectSettings`; app or game installs (an `.exe` with its `.dll` files, a `steamapps` folder); photo catalogs such as a Lightroom `.lrcat` | Leave in place | Yes, with a warning that apps may lose track of it |
| 3. Likely | Unzipped archives: an archive with the same name next to it (`photos.zip` and `photos/`), every file carrying the same download tag, one top-level folder with a README or installer; saved web pages (a page plus its `_files` folder) | Keep together, move whole to the matching place | Yes, one click to sort its files instead |
| 4. Made by the user | A folder name the user chose (not “New folder” or “Untitled folder”), subfolders inside, mostly one theme of files (“Japan trip 2024” full of photos) | Keep together, move whole to the matching place | Yes, one click |
| None | Default dumping grounds: the top of Desktop and Downloads, “New folder” | Sort file by file | Yes, the user can mark it as a unit |

### Where these signals come from

- **Existing “skip me” markers.** `CACHEDIR.TAG` (with its fixed signature line) tells backup tools a folder holds cache data, and its spec says tools should treat it as a hint and tell the user what was skipped ([CACHEDIR.TAG spec](https://bford.info/cachedir/)). Android’s media scanner treats every file in a folder with `.nomedia`, and every subfolder, as non-media ([Android source](https://android.googlesource.com/platform/frameworks/av/+/main/media/libmedia/MediaScanner.cpp)). macOS honors `.noindex` for Spotlight and `.nosync` for iCloud Drive ([Eclectic Light](https://eclecticlight.co/2024/07/09/excluding-folders-and-files-from-time-machine-spotlight-and-icloud-drive/)). Tidy honors all of them.
- **OS packages.** On macOS, a folder becomes a package when its extension is registered with `LSTypeIsPackage`, and Finder shows it as one document ([Apple](https://developer.apple.com/library/mac/documentation/CoreFOundation/Conceptual/CFBundles/DocumentPackages/DocumentPackages.html)). Tidy asks the OS whether a folder is a package instead of keeping its own list, so new package types are covered automatically.
- **Projects.** Git marks a repository with a `.git` folder, or a `.git` file containing `gitdir:` for worktrees and submodules ([Git](https://git-scm.com/docs/gitrepository-layout)). Python virtual environments always have `pyvenv.cfg` at their root ([PEP 405](https://peps.python.org/pep-0405/)). Developer cleanup tools find more than 20 project types the same way, by marker files ([kondo](https://github.com/tbillington/kondo/)). npkill, which deletes `node_modules` folders, still “does not decide what is safe”, flags app-owned folders with a warning, hides them by default and skips `.git` ([npkill](https://github.com/voidcosmos/npkill)). Tidy takes the same cautious stance.
- **Unzipped downloads.** On Windows, the download tag (Mark of the Web, stored in a `Zone.Identifier` stream) is copied to extracted files by many archive tools ([SANS ISC](https://isc.sans.edu/diary/Mark+of+the+Web+Some+Technical+Details/31732)). On macOS, Archive Utility passes the `com.apple.quarantine` flag on to extracted items ([Eclectic Light](https://eclecticlight.co/2020/10/29/quarantine-and-the-quarantine-flag/)). A folder whose files all share one download tag was very likely extracted in one go. File dates are a weak signal only: extracted files may keep the archive’s dates or show the extraction time, depending on the tool and the zone ([Old New Thing](https://devblogs.microsoft.com/oldnewthing/?p=10743)).
- **User customization.** A Windows folder with a custom icon or tip has a hidden `desktop.ini` and the System attribute set ([Microsoft](https://learn.microsoft.com/en-us/windows/win32/shell/how-to-customize-folders-with-desktop-ini)), a clear sign someone set it up on purpose.
- **Catalogs.** Moving photos outside Lightroom Classic breaks its links, and the photos show as missing until the user relinks them ([Adobe](https://helpx.adobe.com/lightroom-classic/desktop/manage-catalogs-and-files/locate-missing-photos.html)). Any folder a catalog points to is level 2.

### Moving a unit whole, or leaving it

- **Levels 1 and 2 stay where they are.** Projects, virtual environments, app and game installs and catalog folders often contain absolute paths or are tracked by other apps, so even a whole-folder move can break them.
- **Levels 3 and 4 can move as one folder** into the place that matches their contents (an unzipped photo export goes to Pictures, a folder of PDFs named “Biology 101” goes to School). On the same drive this is a single folder rename; across drives the unit is skipped and listed, since Windows cannot move folders across volumes in one step.
- A unit’s contents are never sorted, renamed or merged into another folder. If a folder with the same name already exists at the destination, the unit gets a “ (2)” suffix or is skipped, as for files.

### How the preview shows it

- Units appear as one row with a stacked-folder icon and a plain reason: “Kept together: looks like a coding project (has `package.json` and `.git`)” or “Kept together: looks unzipped from `photos.zip`, which is right next to it.”
- The row can be expanded to show what is inside, greyed out so it is clear nothing in it will move.
- Each row has three choices: **Leave in place**, **Move whole to…**, **Sort its files**. Sorting a level 1 or 2 unit asks for confirmation and names what may break.
- The summary counts units separately (“14 folders kept together”) so the user sees what Tidy chose not to touch.

### How the user overrides it

- **Per folder:** the choice in the preview can be remembered (“Always keep this folder together”), stored in Tidy’s settings by path and file ID so it survives renames.
- **Marker file:** “Always keep together” can also drop a small `.tidykeep` file in the folder, so the choice travels with it to another computer and works with the command-line tool. Like `CACHEDIR.TAG`, it carries a fixed first line so a random file with the same name is not mistaken for it.
- **Rules:** in settings, users can add their own patterns, such as “never sort folders that contain `.blend` files”.

### Testing the detector

Build a test corpus of real structures: cloned open-source projects in many languages, extracted archives from Windows, macOS and Linux tools, saved web pages, fake game installs, photo exports and hand-made folders. Track two numbers on every change: units broken apart (the target is zero) and piles wrongly kept together (acceptable, since the user can fix it in one click).

## Potential problems and mitigations

Most of the hard problems come from the operating systems and sync tools, not from the sorting logic.

| Problem | Why it happens | Mitigation |
| --- | --- | --- |
| Overwriting a file with the same name | Default rename calls replace the destination ([Rust docs](https://doc.rust-lang.org/std/fs/fn.rename.html)) | No-replace renames only; collisions resolved in the plan with “ (2)” or a skip, shown in preview |
| Moves across drives | Renames fail across mount points ([man7](https://www.man7.org/linux/man-pages/man2/renameat2.2.html)); Windows drops ACLs on cross-volume moves ([Microsoft](https://learn.microsoft.com/en-us/windows/desktop/api/winbase/nf-winbase-movefile)) | Copy, verify by hash, rename, remove source; warn in preview that these moves are slower |
| Crash or power loss mid-run | Process killed between steps | Journal row before each move; recovery on next launch |
| OneDrive online-only files | Files On-Demand files can be online-only (unpinned), locally available or always available (pinned) ([Microsoft](https://learn.microsoft.com/en-us/OneDrive/files-on-demand-windows)); moving them can force downloads | Read the pinned and unpinned attributes during scan; by default skip online-only files or move them within the same sync root only |
| Desktop and Documents live inside OneDrive | Known Folder Move redirects Desktop, Documents, Pictures and more into OneDrive ([Microsoft](https://learn.microsoft.com/onedrive/redirect-known-folders)) | Resolve the real path of each known folder; keep moves inside the same root so sync sees a rename, not a delete and re-upload |
| iCloud Drive “dataless” files on macOS | Optimise Mac Storage evicts local data; reading it triggers a download ([Eclectic Light](https://eclecticlight.co/2024/03/18/how-icloud-drive-works-in-macos-sonoma/)) | Detect evicted files and never read them for sniffing; classify by name and extension only; same-volume moves only |
| macOS privacy prompts | Desktop, Documents, Downloads, iCloud Drive and removable volumes are protected by TCC and need consent ([Eclectic Light](https://eclecticlight.co/2025/02/24/gaining-access-to-privacy-protected-folders/?like_comment=104074)) | Ask for folders one at a time with a short explanation screen first; avoid asking for Full Disk Access; handle denial gracefully |
| Windows 260-character path limit | MAX\_PATH is 260 unless long paths are enabled by registry and app manifest ([Microsoft](https://learn.microsoft.com/en-us/windows/win32/fileio/maximum-file-path-limitation)) | Add `longPathAware` to the manifest; use `\\?\` extended paths internally; planner refuses destinations over 260 when long paths are off |
| Illegal or reserved names | Windows bans `<>:"/\|?*`, `CON`, `NUL`, `COM1` and trailing dots or spaces ([Microsoft](https://learn.microsoft.com/nl-nl/windows/win32/fileio/naming-a-file)) | Validate every planned folder and file name for the target OS; designer flags them live |
| Case-insensitive file systems | `Report.pdf` and `report.pdf` are the same file on Windows and default macOS | Planner compares names case-folded and Unicode-normalized (NFC) when checking collisions |
| Files in use (mostly Windows) | Open files are locked by the app using them | Check before moving; on Windows use Restart Manager to name the app holding the file ([Microsoft](https://learn.microsoft.com/en-us/windows/desktop/api/RestartManager/nf-restartmanager-rmgetlist)); skip and offer Retry |
| Breaking apps that expect files in place | Some programs store paths to files (recent lists, playlists, project files) | Exclude projects and bundles; start with Desktop and Downloads; undo always available |
| Watcher misses events | OS event queues can overflow, and network drives may not report changes | Debounce events; do a full rescan on start and after overflow; File Juggler takes the same approach ([File Juggler](https://filejuggler.com/documentation/introduction-to-file-juggler)) |
| Long-running monitors stop | DropIt users report folder monitoring stopping after a while ([SourceForge](https://sourceforge.net/projects/dropit/)) | Health check for the watcher; restart it and show its status in the tray |
| Unsigned app warnings | Gatekeeper and SmartScreen warn or block unsigned downloads | Sign and notarize from the first public release (see Testing, packaging and release) |
| WebView differences | Tauri uses a different engine per OS ([Hopp](https://dev.to/gethopp/tauri-vs-electron-performance-bundle-size-and-the-real-trade-offs-1el4)) | Run UI tests on all three OSes in CI; keep animations simple |

## Efficiency strategies that keep ease of use

The rule is to make speed invisible: every optimization below happens without a setting the user has to understand.

- **Parallel scan by directory.** jwalk spreads work across directories, about 4x `walkdir` for sorted results with metadata; it does not speed up one huge folder, so the scanner also batches stat calls within a directory ([jwalk](https://github.com/Byron/jwalk)).
- **Cheapest test first.** Extension decides most files; magic bytes only when needed; EXIF only for images under a date rule; text extraction only in the optional AI phase.
- **Read as little as possible.** Sniffing reads the first few KB, never the whole file, and never opens cloud placeholders.
- **Hash only on suspicion.** Duplicate detection groups by size first, then hashes the first 64 KB, then the full file with BLAKE3 only for remaining matches ([BLAKE3](https://github.com/BLAKE3-team/BLAKE3)).
- **Prefer renames.** Planner keeps moves on the same volume where possible, since a rename is a metadata change and near-instant.
- **Batch the journal.** Group journal writes into transactions of a few hundred rows, while still committing each row’s `pending` state before its move.
- **Incremental index.** Keep the last scan in SQLite with file ID, size and mtime; on the next run rescan only changed directories, and in Keep-tidy mode react to watcher events instead of rescanning ([notify](https://docs.rs/crate/notify)).
- **Throttle the UI, not the engine.** Events go through a bounded queue; the UI redraws at screen rate and samples chips, so animation costs stay flat however many files move.
- **Be a good neighbor.** Run at low I/O and CPU priority in Keep-tidy mode, pause on battery saver, and stop when the user starts a game or full-screen app.
- **Start fast.** Show the window before the first scan; stream scan results so the preview starts filling within seconds on large folders.

## Testing, packaging and release

A tool that moves real files is tested on fake files, on every OS, with crashes injected on purpose.

### Testing

- **Planner as a pure function.** Given a scan snapshot and a ruleset, it returns a plan with no side effects. Unit and property tests (`proptest`) check invariants: every file appears at most once, no two moves share a destination, no destination is inside a protected path, every name is legal on every OS.
- **Generated fixture trees.** A test helper builds trees with tens of thousands of files, Unicode and emoji names, names differing only by case, 250-plus character paths, reserved Windows names, symlink loops, empty and zero-byte files, and fake bundles.
- **Content integrity check.** Every integration test hashes all files before and after a run and after an undo; any difference fails the build.
- **Fault injection.** Kill the process at random points during a run, fill the disk, lock files on Windows, unplug a simulated second volume, then check that recovery ends in a consistent state with no lost files.
- **CI on all three OSes.** A GitHub Actions matrix (Windows, macOS, Ubuntu) runs the engine suite on NTFS, APFS and ext4, plus a FAT32 or exFAT image for USB-drive behavior.
- **Fuzzing** of the rule parser and path builder with `cargo-fuzz`.
- **Dogfooding in dry-run mode only** until Phase 1’s gate is met; never point development builds at a real home folder.

### Packaging and signing

| OS | Formats | Signing |
| --- | --- | --- |
| Windows | MSI and NSIS installer from Tauri’s bundler | Azure Artifact Signing at about $9.99 a month, open to individuals in the USA and Canada; OV certificate elsewhere; free option for open-source projects through SignPath Foundation. SmartScreen reputation builds over releases, and EV no longer skips it ([Microsoft](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options)) |
| macOS | Signed, notarized `.dmg` (universal: Apple Silicon and Intel) | Developer ID certificate plus notarization, needs a paid Apple Developer Program membership ([Apple](https://developer.apple.com/developer-id)) |
| Linux | AppImage, `.deb`, `.rpm`, later Flatpak on Flathub | Signed release checksums |

- **Auto-update:** Tauri’s updater requires every update to be signed and the check cannot be turned off; updates can be served as a static `latest.json` on GitHub Releases ([Tauri](https://v2.tauri.app/plugin/updater/)). Updates are always opt-in with release notes, and never install mid-run.
- **Keep signing keys out of the repo,** in CI secrets only.

### Licensing and project setup

- **License:** MIT or Apache-2.0 dual license (the Rust ecosystem norm) to welcome contributors and reuse of `tidy-core`. Pick GPL-3.0 instead if the priority is that no one can ship a closed fork. Prior art splits the same way: organize is MIT ([GitHub](https://github.com/tfeldmann/organize)), DropIt is GPLv2 ([SourceForge](https://sourceforge.net/projects/dropit/)).
- **Dependencies:** run `cargo-deny` to check licenses and advisories on every pull request.
- **Privacy:** no telemetry by default; crash reports only with consent and with paths removed.
- **Contributor docs:** `CONTRIBUTING.md`, a code of conduct, issue templates, and a “good first issue” label on preset and translation work.

## Phased roadmap

Start with an engine that is proven safe on fake files, then add the app around it; the MVP is Phase 1.

*Diagram: Each phase ships only after its safety gate passes (roadmap · 5 phases, 4 safety gates)*

Phase 0: Foundations (engine and CLI, no UI) · tidy-core: scanner, classifier, rule engine, planner, SQLite journal · tidy-cli with dry run and real run, tested only on generated fixture trees · Safe-move executor: no-replace renames, journal first, recovery on restart\
Gate: a 100,000-file fixture runs and undoes on all three OSes with zero content changes\
Phase 1: MVP desktop app · Tauri app: scope, preview, run, summary; presets by type, Downloads cleanup, photos by date · Activity view with narration, Pause, Cancel, Undo all; never-touch list; cloud placeholder skips · Same-volume moves only; signed builds for Windows, macOS and Linux\
Gate: fault-injection suite passes and 5 to 10 friend and family testers report no lost files\
Phase 2: Custom designer and wider reach · Visual designer with live counts, conflict hints, export and import · Cross-volume moves with hash checks; Student, PARA-style and numbered presets · Duplicate report (no deleting), signed auto-update, first translations\
Gate: in a usability test, new users build a working custom design without help\
Phase 3: Keep tidy · Watcher on Desktop and Downloads with a settle delay, tray icon, daily digest · Watcher health checks, incremental index, low-priority background work · Accessibility audit: screen readers, keyboard, reduced motion\
Gate: a beta period of Keep-tidy use with no wrong or missed moves reported\
Phase 4: Smart sorting (optional) · On-device model suggests categories from document text; opt-in, offline, always confirmed · Rule plugins and a community gallery of shared presets

Each gate is a hard stop: no phase starts until the one before it has passed its gate on Windows, macOS and Linux. Keep-tidy waits until Phase 3 because a background mover is riskier than a cleanup the user watches.

## Research findings

Existing tools are rule engines for people who already think in rules; none offers a guided, visual, cross-platform reorganization with a preview and full undo for non-technical users. That gap is Tidy’s reason to exist.

### Prior art

| Tool | Platform and license | What it does well | Gap Tidy fills |
| --- | --- | --- | --- |
| [Hazel](https://www.noodlesoft.com/manual/hazel/hazel-overview) | macOS, paid | Watches folders; rules with conditions (name, size, date added) and actions (move, copy, rename, tag); rule preview | Mac only, paid, rules must be built by hand |
| [File Juggler](https://filejuggler.com/documentation/introduction-to-file-juggler) | Windows, paid | If-then rules on name, path, contents, size, dates; uses Windows change notifications, full scans at startup and on network drives | Windows only, rule-first, no visual structure design |
| [DropIt](https://sourceforge.net/projects/dropit/) | Windows, GPLv2 | Drag-and-drop sorting, filters by name, size, dates, regex; 21 actions; folder monitoring | Last updated 2018; a reviewer reports monitoring stops over time |
| [organize](https://github.com/tfeldmann/organize) | Cross-platform CLI, MIT, about 3.2k stars | YAML rules, EXIF and PDF text filters, a `sim` dry run, duplicate detection | Command line only, so out of reach for most of Tidy’s users |

Lessons taken: dry run before changes (organize’s `sim`), rule preview (Hazel), event-driven watching with periodic full scans (File Juggler), and a watcher that must be monitored for silent failure (DropIt reviews).

### Standards and platform facts used in this plan

- Browser folder access is experimental and not Baseline ([MDN](https://developer.mozilla.org/en-US/docs/Web/API/Window/showDirectoryPicker)).
- Tauri vs Electron in one test: 8.6 MiB vs 244 MiB bundle, about 172 MB vs 409 MB memory, startup difference negligible ([Hopp on DEV](https://dev.to/gethopp/tauri-vs-electron-performance-bundle-size-and-the-real-trade-offs-1el4)).
- Tauri capabilities restrict which commands each window can call ([Tauri security](https://v2.tauri.app/security/capabilities/)); its updater requires signed updates ([Tauri updater](https://v2.tauri.app/plugin/updater/)).
- Electron’s security guidance lists 20 practices, including context isolation and sandboxing ([Electron](https://electronjs.org/docs/latest/tutorial/security)).
- Qt’s LGPLv3 obligations: provide Qt source, allow relinking, show the license ([Qt](https://www.qt.io/development/open-source-lgpl-obligations)).
- .NET MAUI has no official Linux support ([Microsoft Q&A](https://learn.microsoft.com/en-us/answers/questions/1637588/will-net-maui-include-official-support-for-linux)); Avalonia is MIT and covers Windows, macOS and Linux ([Avalonia](https://github.com/avaloniaui/avalonia)); Flutter compiles native desktop apps but plugins must each support the platform ([Flutter](https://docs.flutter.dev/platform-integration/desktop)).
- Rust admired by 72.4% of users; usage Python 57.9%, TypeScript 43.6%, C# 27.8%, C++ 23.5%, Rust 14.8% ([Stack Overflow 2025](https://survey.stackoverflow.co/2025/technology/)).
- GNU `mv` replaces existing destination files by default, and across file systems copies then removes the original only if the copy succeeded ([GNU coreutils](https://www.gnu.org/software/coreutils/manual/html_node/mv-invocation.html)); Rust's `fs::rename` replaces an existing destination and fails across mount points ([Rust std](https://doc.rust-lang.org/std/fs/fn.rename.html)); Linux `RENAME_NOREPLACE` fails with `EEXIST` and `EXDEV` marks cross-filesystem renames ([man7](https://www.man7.org/linux/man-pages/man2/renameat2.2.html)); Windows `MoveFile` cannot move directories across volumes and resets security descriptors on cross-volume file moves ([Microsoft](https://learn.microsoft.com/en-us/windows/desktop/api/winbase/nf-winbase-movefile)).
- Windows MAX\_PATH is 260; long paths need both the registry setting and a `longPathAware` manifest ([Microsoft](https://learn.microsoft.com/en-us/windows/win32/fileio/maximum-file-path-limitation)); reserved names and characters ([Microsoft](https://learn.microsoft.com/nl-nl/windows/win32/fileio/naming-a-file)).
- OneDrive Files On-Demand states map to pinned and unpinned attributes ([Microsoft](https://learn.microsoft.com/en-us/OneDrive/files-on-demand-windows)); Known Folder Move redirects Desktop, Documents, Pictures, Screenshots and Camera Roll into OneDrive ([Microsoft](https://learn.microsoft.com/onedrive/redirect-known-folders)).
- iCloud Drive evicts local data into dataless files ([Eclectic Light](https://eclecticlight.co/2024/03/18/how-icloud-drive-works-in-macos-sonoma/)); macOS TCC protects Desktop, Documents, Downloads, iCloud Drive and removable volumes ([Eclectic Light](https://eclecticlight.co/2025/02/24/gaining-access-to-privacy-protected-folders/?like_comment=104074)).
- Restart Manager’s `RmGetList` lists processes using a file ([Microsoft](https://learn.microsoft.com/en-us/windows/desktop/api/RestartManager/nf-restartmanager-rmgetlist)).
- Linux user folders are localized and configurable via `user-dirs.dirs` ([freedesktop.org](https://www.freedesktop.org/projects/xdg-user-dirs/)).
- SQLite commits are atomic across crashes and power failures ([SQLite](https://www.sqlite.org/atomiccommit.html)).
- jwalk is about 4x walkdir for sorted results with metadata ([jwalk](https://github.com/Byron/jwalk)); infer detects types by magic number ([infer](https://docs.rs/crate/infer/latest)); BLAKE3 is an order of magnitude faster than `sha256sum` on typical desktops ([BLAKE3](https://github.com/BLAKE3-team/BLAKE3)); notify covers inotify, FSEvents and ReadDirectoryChangesW ([notify](https://docs.rs/crate/notify)).
- UX: NN/g’s 10 usability heuristics ([NN/g](https://www.nngroup.com/articles/ten-Usability-heuristics/)); Apple’s progress indicator guidance ([Apple HIG](https://developer.apple.com/design/human-interface-guidelines/progress-indicators.md)); WCAG 2.3.3 Animation from Interactions ([W3C](https://w3.org/WAI/WCAG21/Understanding/animation-from-interactions)).
- Windows signing options and SmartScreen ([Microsoft](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options)); Developer ID and notarization ([Apple](https://developer.apple.com/developer-id)).
- Johnny.Decimal areas and categories ([Johnny.Decimal](https://johnnydecimal.com/documentation/areas-and-categories)).

### Open questions for the team

- Which UI framework inside Tauri: Svelte (smaller, simpler) or React (bigger contributor pool)?
- Should Keep-tidy ship in the MVP, or only after the one-time cleanup has proven safe with testers?
- Final name and license (MIT/Apache-2.0 or GPL-3.0).
