#!/usr/bin/env bash
# Fastest edit-compile-run loop: the dev-fast profile (no debug info, 64 codegen units).
# Debug builds load plugins/ from the repository, so a plugin edit needs no Rust build:
# rerun "Reload Plugins" from the launcher.
#   scripts/dev-fast.sh                          # run
#   scripts/dev-fast.sh --snap out.png --scene open   # render the open panel headless
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
exec cargo run --profile dev-fast -p rycast-desktop -- "$@"
