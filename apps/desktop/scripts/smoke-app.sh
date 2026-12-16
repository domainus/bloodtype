#!/usr/bin/env bash
# Checks a packaged Rycast.app before it ships: the binary starts, knows its version, and draws the
# launcher and Settings headless (Rune's `--snap`, which release builds keep) without a panic.
# Runs with a throwaway RYCAST_HOME, so it never reads or changes your settings, and with
# RYCAST_OPENS, so nothing it does opens a link or an app. scripts/release.sh runs it before it
# zips and publishes. After anomalyco/opencode packages/desktop `apps/desktop/scripts/smoke-app.sh`.
#
#   apps/desktop/scripts/smoke-app.sh target/app/Rycast.app
#
# Environment: RYCAST_SMOKE_SECONDS, how long one headless picture may take (default 90).
set -euo pipefail

[ "$#" -eq 1 ] || { echo "usage: $0 <Rycast.app>" >&2; exit 2; }
exe="$1/Contents/MacOS/rycast"
[ -x "$exe" ] || { echo "smoke: no executable at $exe" >&2; exit 1; }
limit=${RYCAST_SMOKE_SECONDS:-90}
home=$(mktemp -d "${TMPDIR:-/tmp}/rycast-smoke.XXXXXX")
trap 'rm -rf "$home"' EXIT

fail() {
  echo "smoke: $1" >&2
  [ -f "$home/log" ] && tail -n 40 "$home/log" >&2
  exit 1
}

# Runs the app with its arguments for at most $limit seconds, output in $home/log.
run() {
  RYCAST_HOME="$home/home" RYCAST_OPENS="$home/opens.jsonl" "$exe" "$@" >"$home/log" 2>&1 &
  local pid=$! waited=0
  while kill -0 "$pid" 2>/dev/null; do
    if [ "$waited" -ge "$limit" ]; then
      kill -KILL "$pid" 2>/dev/null || true
      fail "\`rycast $*\` still running after ${limit}s"
    fi
    sleep 1
    waited=$((waited + 1))
  done
  wait "$pid" || fail "\`rycast $*\` exited with status $?"
  ! grep -q "panicked" "$home/log" || fail "\`rycast $*\` panicked"
}

run --version
version=$(head -n 1 "$home/log")
[ -n "$version" ] || fail "\`rycast --version\` printed nothing"

for scene in open settings; do
  run --snap "$home/$scene.png" --settle --scene "$scene"
  size=$(wc -c <"$home/$scene.png" 2>/dev/null || echo 0)
  [ "$size" -gt 10000 ] || fail "the $scene scene drew no picture ($size bytes)"
done

if [ -s "$home/opens.jsonl" ]; then
  fail "a headless run tried to open something: $(cat "$home/opens.jsonl")"
fi
echo "smoke: $version starts, and draws the launcher and Settings headless"
