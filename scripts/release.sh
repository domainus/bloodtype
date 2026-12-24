#!/usr/bin/env bash
# Builds "Blood Type.app" for release, checks it and publishes it. Runs on an Apple Silicon Mac: yours,
# or the manual-only Release workflow (.github/workflows/release.yml).
#
#   scripts/release.sh [folder]         build build/Blood-Type.zip and publish it (scripts/publish.sh)
#   scripts/release.sh --zip [folder]   only build build/Blood-Type.zip. Needs no sign-in and pushes
#                                       nothing: the Publish workflow (.github/workflows/publish.yml)
#                                       can take it from there
#
# The folder, if given, gets the pictures from the smoke check.
#
# Builds what is committed, on origin/main: the zip says which commit it is, and only one of main's can
# be published. The version is VERSION in app/server.blood; the build number is the commit count of
# HEAD, so it only grows.
set -euo pipefail

die() { echo "release.sh: $1" >&2; exit 1; }
PUBLISH=1
PICTURES=
for arg in "$@"; do
  case "$arg" in
    --zip) PUBLISH=0 ;;
    -*) die "usage: scripts/release.sh [--zip] [folder for the smoke pictures]" ;;
    *) PICTURES=$arg ;;
  esac
done

cd "$(dirname "$0")/.."
APP="build/app/Blood Type.app"
ZIP=build/Blood-Type.zip
[ "$(uname -s)" = Darwin ] && [ "$(uname -m)" = arm64 ] || die "run it on an Apple Silicon Mac"
[ -z "$(git status --porcelain)" ] || die "commit or stash your changes first"
[ "$(git rev-parse --is-shallow-repository)" = false ] || die "the build number counts every commit; run git fetch --unshallow"
git merge-base --is-ancestor HEAD origin/main || die "HEAD isn't on origin/main; pull first"

rm -f "$ZIP"
BLOODTYPE_BUILD=$(git rev-list --count HEAD) scripts/build-app.sh
scripts/smoke-app.sh "$APP" ${PICTURES:+"$PICTURES"}
/usr/bin/ditto -c -k --sequesterRsrc --keepParent "$APP" "$ZIP"
echo "zipped $PWD/$ZIP"
[ "$PUBLISH" = 1 ] || exit 0
scripts/publish.sh "$ZIP"
