#!/usr/bin/env bash
# Open the desktop app on a fake home folder full of fake files, so that you
# can press every button. Your real folders are not shown or touched.
#
#   dev/demo-app.sh
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
[ -d ui/node_modules ] || (cd ui && npm ci)
(cd ui && npm run tauri -- build --debug --no-bundle)
cargo build -q -p tori-fixtures

home="$(mktemp -d /tmp/tori-demo.XXXXXX)"
mkdir -p "$home"/{.config,Desktop,Documents,Pictures,Videos,Music}
target/debug/tori-fixtures "$home/Downloads"
cat > "$home/.config/user-dirs.dirs" <<'DIRS'
XDG_DESKTOP_DIR="$HOME/Desktop"
XDG_DOWNLOAD_DIR="$HOME/Downloads"
XDG_DOCUMENTS_DIR="$HOME/Documents"
XDG_PICTURES_DIR="$HOME/Pictures"
XDG_VIDEOS_DIR="$HOME/Videos"
XDG_MUSIC_DIR="$HOME/Music"
DIRS
echo "The fake home folder is $home"
exec env -u XDG_CONFIG_HOME -u XDG_DATA_HOME -u XDG_CACHE_HOME HOME="$home" TMPDIR=/tmp \
  target/debug/tori-desktop
