#!/usr/bin/env bash
# Publishes a zip that scripts/release.sh built as a release of ryanmiville/bloodtype, tagged
# v<version>-<build>, with Blood-Type.zip and release.json. Runs anywhere, not only on a Mac: the
# Publish workflow (.github/workflows/publish.yml) runs it on Linux.
#
#   scripts/publish.sh <Blood-Type.zip>
#
# The zip's Info.plist says what it is: version, build number and commit. They have to agree with the
# history of origin/main.
#
# Homebrew gets it once ryanmiville/homebrew-tap's cask points at it: in a checkout of the tap, run
# `node Scripts/update-blood-type.mjs`, then commit and push Casks/blood-type.rb.
#
# Needs: a full clone, git, python3, unzip, and to publish gh (signed in, or GH_TOKEN).
# Environment:
#   BLOODTYPE_DRY_RUN=1   check the zip and print its release.json; publish nothing
set -euo pipefail

REPO=ryanmiville/bloodtype

die() { echo "publish.sh: $1" >&2; exit 1; }
[ "$#" -eq 1 ] && [ -f "$1" ] || die "usage: scripts/publish.sh <Blood-Type.zip>"
ZIP="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
[ "$(basename "$ZIP")" = Blood-Type.zip ] || die "the cask downloads Blood-Type.zip; name it that"
cd "$(dirname "$0")/.."

OUT=$(mktemp -d)
trap 'rm -rf "$OUT"' EXIT
unzip -p "$ZIP" "Blood Type.app/Contents/Info.plist" > "$OUT/Info.plist" || die "no Blood Type.app in $ZIP"
said() {
  python3 -c 'import plistlib, sys; print(plistlib.load(open(sys.argv[1], "rb")).get(sys.argv[2], ""))' "$OUT/Info.plist" "$1"
}
VERSION=$(said CFBundleShortVersionString)
BUILD=$(said CFBundleVersion)
SOURCE=$(said BloodTypeCommit)
[[ "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ && "$BUILD" =~ ^[0-9]+$ && "$SOURCE" =~ ^[0-9a-f]{40}$ ]] ||
  die "the zip doesn't say its version, build and commit; build it with scripts/release.sh"

[ "$(git rev-parse --is-shallow-repository)" = false ] || die "the build number counts every commit; run git fetch --unshallow"
git fetch --quiet origin main
git merge-base --is-ancestor "$SOURCE" origin/main || die "$SOURCE isn't on origin/main"
[ "$BUILD" = "$(git rev-list --count "$SOURCE")" ] || die "build $BUILD isn't the commit count of $SOURCE"
[ "$(git show "$SOURCE:app/server.blood" | sed -n 's/^pub const VERSION: str = "\(.*\)"$/\1/p')" = "$VERSION" ] ||
  die "$SOURCE isn't version $VERSION"
TAG="v$VERSION-$BUILD"

SHA=$(python3 -c 'import hashlib, sys; print(hashlib.sha256(open(sys.argv[1], "rb").read()).hexdigest())' "$ZIP")
printf '{"version": "%s,%s", "tag": "%s", "sha256": "%s", "source": "%s"}\n' "$VERSION" "$BUILD" "$TAG" "$SHA" "$SOURCE" | tee "$OUT/release.json"
[ "${BLOODTYPE_DRY_RUN:-0}" != 1 ] || { echo "dry run: published nothing"; exit 0; }

gh release view "$TAG" -R "$REPO" >/dev/null 2>&1 && die "$TAG is already published"
gh release create "$TAG" -R "$REPO" --target "$SOURCE" --title "Blood Type $VERSION ($BUILD)" \
  --notes "Install: \`brew install --cask ryanmiville/tap/blood-type\`" "$ZIP" "$OUT/release.json"
echo "published $TAG"
