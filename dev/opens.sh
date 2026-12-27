#!/usr/bin/env bash
# Start a program on a screen nobody sees, and fail unless Tori's window shows.
# The window appears only once the interface has loaded.
#
#   dev/opens.sh tori-desktop
#
# Needs xvfb and xdotool. Tori gets an empty home folder, so nothing of yours
# is touched. It cannot reach desktop or system services either: without a
# screen, as on GitHub's machines, some of them hang, and Tori waits for them.
set -euo pipefail
home="$(mktemp -d)"
mkdir -m 700 "$home/run"
# Tori's helpers may still be closing and writing; what is left is in /tmp.
trap 'rm -rf --one-file-system "$home" 2> /dev/null || true' EXIT
# shellcheck disable=SC2016 # the inner shell expands these
env DBUS_SESSION_BUS_ADDRESS=disabled: DBUS_SYSTEM_BUS_ADDRESS=disabled: \
  APPIMAGE_EXTRACT_AND_RUN=1 \
  HOME="$home" XDG_DATA_HOME="$home/data" XDG_CONFIG_HOME="$home/config" \
  XDG_CACHE_HOME="$home/cache" XDG_RUNTIME_DIR="$home/run" \
  xvfb-run -a bash -c '
  "$1" &
  app=$!
  for _ in $(seq 60); do
    kill -0 $app || { echo "$1 closed by itself"; exit 1; }
    if xdotool search --onlyvisible --name "^Tori$" > /dev/null 2>&1; then
      echo "$1 opened its window"
      kill $app
      wait $app || true
      exit 0
    fi
    sleep 0.5
  done
  echo "$1 never showed its window"
  kill $app
  exit 1
' _ "$1"
