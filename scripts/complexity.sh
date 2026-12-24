#!/usr/bin/env bash
# Cyclomatic complexity: how many ways there are through each function. A new function may have at most 20.
# The ones that were over it already are in scripts/guardrails/complexity.json, and may not get worse.
#
#   scripts/complexity.sh            both of these
#   scripts/complexity.sh js         JavaScript and TypeScript: Bun or Node.js, and the network the first time
#   scripts/complexity.sh blood      Blood: its compiler, and pkg/ from scripts/deps.sh
#   scripts/complexity.sh --update   write down what got simpler (it never raises a number)
set -euo pipefail
ROOT="$(git rev-parse --show-toplevel)"
cd "$ROOT"
exec bash "$ROOT/scripts/guardrails/run-js.sh" "$ROOT/scripts/guardrails/complexity.mjs" "$@"
