#!/usr/bin/env bash
# Run a command inside the Tori dev container.
#
# Only this repository is mounted, so a development build cannot see, let alone
# move, anything in your real home folder.
#
#   dev/run.sh cargo test --workspace
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
image=localhost/tori-dev
podman image exists "$image" || podman build -t "$image" -f "$root/dev/Containerfile" "$root/dev"
exec podman run --rm --init --shm-size=1g \
  -v "$root:/work:z" \
  -v tori-cargo:/root/.cargo/registry \
  -v tori-target:/target \
  -e CARGO_TARGET_DIR=/target \
  "$image" "$@"
