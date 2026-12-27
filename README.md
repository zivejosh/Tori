<img src="src-tauri/icons/128x128.png" alt="" width="96">

# Tori

Tori sorts your files into clear folders. It shows you the whole plan first, lets you watch every move, and can undo all of it.

It does two things to your disk: it creates folders, and it moves files into them. It never changes a file's contents, never replaces a file and never deletes one. Nothing leaves your computer.

> **Early draft.** Used by hand on Linux only. Have a backup before you use it on files you care about. See [docs/STATUS.md](docs/STATUS.md).

## Download

Get the newest version from the [Releases page](https://github.com/zivejosh/Tori/releases).

| Your computer | File to download | To install |
| --- | --- | --- |
| Windows 10 or 11 | `-setup.exe` | Open it. |
| Ubuntu, Debian, Linux Mint | `.deb` | `sudo apt install ./Tori_*.deb` |
| Fedora | `.rpm` | `sudo dnf install ./Tori-*.rpm` |
| Another Linux | `.AppImage` | `chmod +x Tori_*.AppImage`, then open it. |

Windows will probably warn that the publisher is unknown, because the beta is not signed. If you got the file from the page above, choose **More info**, then **Run anyway**. There is no Mac version yet.

## Run the app from its code

You need Rust through [rustup](https://rustup.rs) (or Rust 1.100 or later), Node 22 or later, and [Tauri's system packages](https://v2.tauri.app/start/prerequisites/).

```sh
cd ui
npm ci
npm run tauri dev
```

This works on your own files and moves them once you approve a plan. Start with one folder. `dev/my-files.sh` does the same with the finished, faster build.

To try every button on fake files instead, run `dev/demo-app.sh`.

## Run it from the command line

```sh
cargo run -p tori-fixtures -- /tmp/mess        # make a folder of fake files
cargo run -p tori-cli -- plan /tmp/mess        # look; nothing moves
cargo run -p tori-cli -- run /tmp/mess --yes
cargo run -p tori-cli -- undo last
```

## What it will not do

- Delete anything, not even duplicates or empty folders.
- Move files between drives.
- Sync, upload or index what is in your files.

## Help out

Something wrong, or an idea? Open an issue; there is a form for each. To change the code, start with [CONTRIBUTING.md](CONTRIBUTING.md) and [ARCHITECTURE.md](ARCHITECTURE.md). For a security problem, see [SECURITY.md](SECURITY.md).

## License

MIT or Apache 2.0, whichever you prefer.
