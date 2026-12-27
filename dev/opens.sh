#!/usr/bin/env bash
# Start a program on a screen nobody sees, and fail unless Tori's window shows.
# The window appears only once the interface has loaded.
#
#   dev/opens.sh tori-desktop
#
# Needs xvfb and xdotool. Tori gets an empty home folder, so nothing of yours
# is touched.
set -euo pipefail
home="$(mktemp -d)"
export home APPIMAGE_EXTRACT_AND_RUN=1
# Tori's helpers may still be closing and writing; what is left is in /tmp.
trap 'rm -rf "$home" 2> /dev/null || true' EXIT
# shellcheck disable=SC2016 # the inner shell expands these
xvfb-run -a bash -c '
  HOME="$home" XDG_DATA_HOME="$home/data" XDG_CONFIG_HOME="$home/config" XDG_CACHE_HOME="$home/cache" "$1" &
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
