#!/usr/bin/env bash
# Scaffolds a new plugin (Lane A, the default) or Rust feature crate (Lane B). See ARCHITECTURE.md §2.
#   scripts/new-feature.sh plugin <id> [Title]    # plugins/<id>/{plugin.toml,init.luau}
#   scripts/new-feature.sh feature <id> [Title]   # features/<id>/ + desktop adapter, wired into Cargo and kernel.rs
# <id> is lowercase kebab-case: ^[a-z][a-z0-9-]*$, at most 64 characters, no trailing or repeated hyphens.
set -euo pipefail
ROOT="$(git rev-parse --show-toplevel)"
exec bash "$ROOT/scripts/guardrails/run-js.sh" "$ROOT/scripts/new-feature.mjs" "$@"
