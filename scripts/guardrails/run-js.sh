#!/usr/bin/env bash
# Runs a guardrail .mjs script with Bun if present, else Node.js 18+.
set -euo pipefail
if command -v bun >/dev/null 2>&1; then exec bun "$@"; fi
if command -v node >/dev/null 2>&1; then exec node "$@"; fi
echo "guardrails: need Bun or Node.js 18+ on PATH" >&2
exit 1
