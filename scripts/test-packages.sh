#!/usr/bin/env bash
# Tests the app and every library, and names the packages that failed at the end. One package at a
# time per BLOOD_DB: two compilers can't share the same store.
# Optional: --shard I/N (1-indexed) runs a deterministic subset of packages for parallel CI.
set -uo pipefail
cd "$(dirname "$0")/.."

shard_index=1
shard_total=1
while [ "$#" -gt 0 ]; do
  case "$1" in
    --shard)
      shift
      IFS='/' read -r shard_index shard_total <<< "${1:-}"
      shift || true
      ;;
    --shard=*)
      IFS='/' read -r shard_index shard_total <<< "${1#--shard=}"
      shift
      ;;
    *)
      echo "test-packages.sh: unknown argument: $1" >&2
      exit 2
      ;;
  esac
done

if ! [[ "$shard_index" =~ ^[0-9]+$ && "$shard_total" =~ ^[0-9]+$ ]] || [ "$shard_total" -lt 1 ] || [ "$shard_index" -lt 1 ] || [ "$shard_index" -gt "$shard_total" ]; then
  echo "test-packages.sh: invalid --shard '${shard_index}/${shard_total}' (expected 1..N/N)" >&2
  exit 2
fi

packages=(app libs/*/)
failed=""
idx=0
for package in "${packages[@]}"; do
  if [ $((idx % shard_total + 1)) -eq "$shard_index" ]; then
    echo "::group::$package"
    blood test "${package%/}" || failed="$failed $package"
    echo "::endgroup::"
  fi
  idx=$((idx + 1))
done
[ -z "$failed" ] || { echo "::error::Tests failed in$failed"; exit 1; }
