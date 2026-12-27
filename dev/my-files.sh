#!/usr/bin/env bash
# Open the finished app on your own files. This one really moves them, once you
# approve a plan. Every run can be undone from "Past runs".
#
#   dev/my-files.sh
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
[ -d ui/node_modules ] || (cd ui && npm ci)
(cd ui && npm run tauri -- build --no-bundle)
exec target/release/tori-desktop
