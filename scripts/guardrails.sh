#!/usr/bin/env bash
# The quick checks to run before pushing (a second or so; needs Bun or Node.js 18+, and Python 3):
#   - file-size       no .blood file over 600 lines
#   - private-strings no personal paths, hostnames or addresses in tracked files
#   - plugin-check    plugin manifests, CommonJS only, what `require` may name
#   - contract-check  the files generated from contract/ and the command table are up to date
# `blood check app` and `blood test libs/<name>` are separate: they compile. So is scripts/complexity.sh, which needs
# the compiler and a linter.
set -euo pipefail
ROOT="$(git rev-parse --show-toplevel)"
cd "$ROOT"
exec bash "$ROOT/scripts/guardrails/run-js.sh" "$ROOT/scripts/guardrails/run.mjs" "$@"
