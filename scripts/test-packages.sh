#!/usr/bin/env bash
# Tests the app and every library, and names the packages that failed at the end. One package at a
# time: two compilers can't share the store.
set -uo pipefail
cd "$(dirname "$0")/.."
# `libs/ai` tries every order things can happen in: seconds on a fast Mac, but GitHub's took over the
# usual 30. One that hangs still fails, later.
export BLOOD_TEST_TIMEOUT_MS="${BLOOD_TEST_TIMEOUT_MS:-180000}"

failed=""
for package in app libs/*/; do
  echo "::group::$package"
  blood test "${package%/}" || failed="$failed $package"
  echo "::endgroup::"
done
[ -z "$failed" ] || { echo "::error::Tests failed in$failed"; exit 1; }
