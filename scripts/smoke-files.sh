#!/usr/bin/env bash
# Checks that a built program starts its file reader and finds a file: opens Search Files offscreen with a
# throwaway BLOODTYPE_HOME, and looks for the file's name in the index that made.
#
#   scripts/smoke-files.sh build/bloodtype [--resources resources]
set -euo pipefail

top=$(mktemp -d "${TMPDIR:-/tmp}/bloodtype-files.XXXXXX")
trap 'rm -rf "$top"' EXIT
mkdir -p "$top/files/letters" "$top/own/data"
echo "Dear landlord, about the lease" >"$top/files/letters/zebra-lease.txt"
printf '{"files": {"folders": "%s"}}' "$top/files" >"$top/own/data/preferences.json"

BLOODTYPE_HOME="$top/own" "$@" --snap "$top/files.png" --scene "search files|enter|wait|zebra|wait"
grep -aq 'zebra-lease\.txt' "$top/own/data/file-index/index.bin" 2>/dev/null || { echo "smoke: the file reader made no index" >&2; ls -la "$top/own/data" >&2; exit 1; }
echo "smoke: the file reader finds files"
