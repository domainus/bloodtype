#!/usr/bin/env bash
# Publishes "Blood Type.app" as a prerelease of ryanmiville/bloodtype, tagged blood-v<version>-<build>,
# with Blood-Type.zip and release.json. A prerelease with its own kind of tag, so the Rust app's cask
# (which takes the newest plain v… release) never picks it up. The Homebrew cask is updated by hand.
# Runs on an Apple Silicon Mac with `gh` signed in: yours, or this branch's Release workflow.
#
#   blood/scripts/release.sh [folder for the smoke pictures]
set -euo pipefail

REPO=ryanmiville/bloodtype
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
cd "$ROOT"
[ "$(uname -s)" = Darwin ] && [ "$(uname -m)" = arm64 ] || { echo "release.sh: run it on an Apple Silicon Mac" >&2; exit 1; }
[ -z "$(git status --porcelain)" ] || { echo "release.sh: commit or stash your changes first" >&2; exit 1; }

SOURCE=$(git rev-parse HEAD)
VERSION=$(sed -n 's/^pub const VERSION: str = "\(.*\)"$/\1/p' blood/app/server.blood)
BUILD=$(git rev-list --count HEAD)
TAG="blood-v$VERSION-$BUILD"
OUT=$(mktemp -d)
trap 'rm -rf "$OUT"' EXIT

BLOODTYPE_BUILD=$BUILD blood/scripts/build-app.sh
APP="blood/build/app/Blood Type.app"
blood/scripts/smoke-app.sh "$APP" ${1:+"$1"}
/usr/bin/ditto -c -k --sequesterRsrc --keepParent "$APP" "$OUT/Blood-Type.zip"
SHA=$(shasum -a 256 "$OUT/Blood-Type.zip" | cut -d' ' -f1)
printf '{"version": "%s,%s", "tag": "%s", "sha256": "%s", "source": "%s"}\n' "$VERSION" "$BUILD" "$TAG" "$SHA" "$SOURCE" | tee "$OUT/release.json"
gh release create "$TAG" -R "$REPO" --target "$SOURCE" --prerelease --title "Blood Type $VERSION ($BUILD)" \
  --notes "An early build of the Blood rewrite. It installs beside Rycast, the original Rust app." "$OUT/Blood-Type.zip" "$OUT/release.json"
echo "published $TAG"
