#!/usr/bin/env bash
# Publishes a Rycast build to Ryan's Homebrew tap (`brew install --cask ryanmiville/tap/rycast`).
# Run it on an Apple Silicon Mac from a clean checkout of main that is pushed. No GitHub Actions:
# this is the whole release.
#
#   scripts/release.sh
#
# It builds Rycast.app with apps/desktop/scripts/build-app.sh (ad hoc signed, release profile),
# zips it, publishes Rycast.zip and release.json as release rycast-v<version>-<build> of
# ryanmiville/homebrew-tap (rycast's own repo is private, so brew can't download from it), then
# runs the tap's Scripts/update-rycast.mjs and pushes Casks/rycast.rb. The version comes from
# apps/desktop/Cargo.toml; the build number is the commit count of HEAD, so it only grows.
# Mirrors the tap's other casks (version "x.y.z,build", release.json with version/tag/sha256/
# source), whose releases come from workflows instead.
#
# Needs: gh (signed in), node, git, ruby (macOS has it).
# Environment:
#   RYCAST_TAP_DIR   a checkout of ryanmiville/homebrew-tap to use (default: a fresh clone)
set -euo pipefail

TAP=ryanmiville/homebrew-tap
ROOT=$(cd "$(dirname "$0")/.." && pwd)
cd "$ROOT"

[ "$(uname -s)" = Darwin ] && [ "$(uname -m)" = arm64 ] ||
  { echo "release.sh: run it on an Apple Silicon Mac" >&2; exit 1; }
for tool in gh node git ruby; do
  command -v "$tool" >/dev/null || { echo "release.sh: needs $tool" >&2; exit 1; }
done
[ -z "$(git status --porcelain)" ] || { echo "release.sh: commit or stash your changes first" >&2; exit 1; }
git fetch --quiet origin main
SOURCE=$(git rev-parse HEAD)
[ "$SOURCE" = "$(git rev-parse origin/main)" ] ||
  { echo "release.sh: HEAD isn't origin/main; pull or push first" >&2; exit 1; }

VERSION=$(sed -n 's/^version = "\(.*\)"$/\1/p' apps/desktop/Cargo.toml | head -n 1)
BUILD=$(git rev-list --count HEAD)
TAG="rycast-v$VERSION-$BUILD"
if gh release view "$TAG" -R "$TAP" >/dev/null 2>&1; then
  echo "release.sh: $TAG is already published; nothing changed since" >&2
  exit 0
fi

apps/desktop/scripts/build-app.sh
OUT=$(mktemp -d)
trap 'rm -rf "$OUT"' EXIT
/usr/bin/ditto -c -k --sequesterRsrc --keepParent target/app/Rycast.app "$OUT/Rycast.zip"
SHA=$(shasum -a 256 "$OUT/Rycast.zip" | cut -d' ' -f1)
cat > "$OUT/release.json" <<JSON
{"version": "$VERSION,$BUILD", "tag": "$TAG", "sha256": "$SHA", "source": "$SOURCE"}
JSON

gh release create "$TAG" -R "$TAP" --title "Rycast $VERSION ($BUILD)" \
  --notes "Built from ryanmiville/rycast@$SOURCE." "$OUT/Rycast.zip" "$OUT/release.json"

TAP_DIR=${RYCAST_TAP_DIR:-$OUT/tap}
[ -d "$TAP_DIR/.git" ] || gh repo clone "$TAP" "$TAP_DIR" -- --quiet
cd "$TAP_DIR"
git pull --quiet --ff-only
GH_TOKEN=$(gh auth token) node Scripts/update-rycast.mjs
ruby -c Casks/rycast.rb >/dev/null
if [ -n "$(git status --porcelain Casks/rycast.rb)" ]; then
  git add Casks/rycast.rb
  git commit --quiet -m "Update Rycast to $VERSION ($BUILD)"
  git push --quiet
fi
echo "published $TAG; brew upgrade --cask rycast (or brew install --cask ryanmiville/tap/rycast)"
