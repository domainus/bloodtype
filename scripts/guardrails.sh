#!/usr/bin/env bash
# Single entry point for every cheap guardrail. Run before pushing:
#   - arch-check   (crate layers, isolation, forbid unsafe, App field ceiling, no tests, 800-line cap, workspace structure)
#   - plugin-check (JS plugin manifests, CommonJS only, require paths)
#   - tables-check (generated plugin contract files are up to date)
#
# Slow compile/lint checks stay separate: scripts/clippy.sh.
# Usage: scripts/guardrails.sh
set -euo pipefail
ROOT="$(git rev-parse --show-toplevel)"
cd "$ROOT"
exec bash "$ROOT/scripts/guardrails/run-js.sh" "$ROOT/scripts/guardrails/run.mjs" "$@"
