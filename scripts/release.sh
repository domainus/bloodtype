#!/usr/bin/env bash
# Publishes "Blood Type.app" as a release of ryanmiville/bloodtype, tagged v<version>-<build>, with
# Blood-Type.zip and release.json. Runs on an Apple Silicon Mac with `gh` signed in: yours, or the
# manual-only Release workflow (.github/workflows/release.yml).
#
# Homebrew gets it once ryanmiville/homebrew-tap's cask points at it: in a checkout of the tap, run
# `node Scripts/update-blood-type.mjs`, then commit and push Casks/blood-type.rb.
#
#   scripts/release.sh [folder for the smoke pictures]
set -euo pipefail

REPO=ryanmiville/bloodtype
ROOT=$(cd "$(dirname "$0")/.." && pwd)
cd "$ROOT"
[ "$(uname -s)" = Darwin ] && [ "$(uname -m)" = arm64 ] || { echo "release.sh: run it on an Apple Silicon Mac" >&2; exit 1; }
[ -z "$(git status --porcelain)" ] || { echo "release.sh: commit or stash your changes first" >&2; exit 1; }

SOURCE=$(git rev-parse HEAD)
VERSION=$(sed -n 's/^pub const VERSION: str = "\(.*\)"$/\1/p' app/server.blood)
BUILD=$(git rev-list --count HEAD)
TAG="v$VERSION-$BUILD"
OUT=$(mktemp -d)
trap 'rm -rf "$OUT"' EXIT

BLOODTYPE_BUILD=$BUILD scripts/build-app.sh
APP="build/app/Blood Type.app"
scripts/smoke-app.sh "$APP" ${1:+"$1"}
/usr/bin/ditto -c -k --sequesterRsrc --keepParent "$APP" "$OUT/Blood-Type.zip"
SHA=$(shasum -a 256 "$OUT/Blood-Type.zip" | cut -d' ' -f1)
printf '{"version": "%s,%s", "tag": "%s", "sha256": "%s", "source": "%s"}\n' "$VERSION" "$BUILD" "$TAG" "$SHA" "$SOURCE" | tee "$OUT/release.json"
gh release create "$TAG" -R "$REPO" --target "$SOURCE" --title "Blood Type $VERSION ($BUILD)" \
  --notes "Install: \`brew install --cask ryanmiville/tap/blood-type\`" "$OUT/Blood-Type.zip" "$OUT/release.json"
echo "published $TAG"
