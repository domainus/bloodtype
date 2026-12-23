#!/usr/bin/env bash
# Checks a packaged "Rycast Blood.app" before it ships: it knows its version, and draws the launcher
# and Settings offscreen. Uses a throwaway RYCAST_BLOOD_HOME, so it never touches your settings.
#
#   blood/scripts/smoke-app.sh "blood/build/app/Rycast Blood.app" [folder for the pictures]
set -euo pipefail

exe="$1/Contents/MacOS/rycast-blood"
[ -x "$exe" ] || { echo "smoke: no program at $exe" >&2; exit 1; }
home=$(mktemp -d "${TMPDIR:-/tmp}/rycast-blood-smoke.XXXXXX")
trap 'rm -rf "$home"' EXIT
pictures=${2:-$home}
mkdir -p "$pictures"

# macOS has no `timeout`: a watcher stops a run that hangs.
run() {
  RYCAST_BLOOD_HOME="$home/home" "$exe" "$@" >"$home/log" 2>&1 &
  local pid=$! code=0
  (sleep 60; kill -KILL "$pid" 2>/dev/null) &
  local watcher=$!
  wait "$pid" || code=$?
  kill "$watcher" 2>/dev/null || true
  [ "$code" = 0 ] || { echo "smoke: \`rycast-blood $*\` ended with $code" >&2; tail -n 40 "$home/log" >&2; exit 1; }
}

run --version
version=$(head -n 1 "$home/log")
[ -n "$version" ] || { echo "smoke: --version printed nothing" >&2; exit 1; }
for scene in open "emoji|enter" "demo issue|enter"; do
  name=$(printf '%s' "$scene" | tr -c 'a-z' '-')
  run --snap "$pictures/$name.png" --scene "$scene"
  size=$(wc -c <"$pictures/$name.png" 2>/dev/null || echo 0)
  [ "$size" -gt 10000 ] || { echo "smoke: the scene $scene drew no picture ($size bytes)" >&2; exit 1; }
done
echo "smoke: $version starts and draws"
