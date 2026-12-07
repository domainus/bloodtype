#!/usr/bin/env bash
# Zero clippy diagnostics across the workspace: the [workspace.lints] tables in Cargo.toml plus
# clippy.toml's disallowed-methods. Extra arguments pass through to cargo.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
exec cargo clippy --workspace --all-targets --no-deps "$@" -- -D warnings
