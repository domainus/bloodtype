#!/usr/bin/env bash
# Stages Blood's own packages in pkg/ at the pinned release, so the workspace builds them as its
# own code: `ui`'s Linux host names the system libraries it links from inline assembly, which the
# compiler turns off in fetched packages. anomalyco/crypt vendors `ui` for the same reason.
#
# patches/<package>.patch holds what Rycast changes in one. To add to it, edit pkg/<package> and save
# `git diff --no-index --no-prefix a b` against an untouched copy.
set -euo pipefail
cd "$(dirname "$0")/.."

tag=v0.0.19
packages=(abi color image regex svg ui verify xml)

stamp="$tag $(cat patches/*.patch | cksum)"
if [[ "$(cat pkg/.tag 2>/dev/null)" == "$stamp" ]]; then exit 0; fi
source=$(mktemp -d)
trap 'rm -rf "$source"' EXIT
git -c advice.detachedHead=false clone --quiet --depth 1 --branch "$tag" https://github.com/anomalyco/blood "$source"
rm -rf pkg
mkdir pkg
for package in "${packages[@]}"; do cp -R "$source/pkg/$package" "pkg/$package"; done
# Platforms and programs Rycast has no use for.
rm -rf pkg/ui/{android,web,terminal,examples,inbox}
# `ui.app`'s own tests need capabilities its manifest doesn't declare, and would be ours to check.
rm pkg/ui/app/*_tests.blood
sed -i.bak '/name: "tests"/d' pkg/ui/app/package.blood && rm pkg/ui/app/package.blood.bak
for patch in patches/*.patch; do patch --quiet --directory pkg --strip 1 < "$patch"; done
echo "$stamp" > pkg/.tag
