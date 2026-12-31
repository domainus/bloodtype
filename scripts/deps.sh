#!/usr/bin/env bash
# Stages Blood's own packages in pkg/ at the pinned release, so the workspace builds them as its
# own code: `ui`'s Linux host names the system libraries it links from inline assembly, which the
# compiler turns off in fetched packages. anomalyco/crypt vendors `ui` for the same reason.
#
# patches/<package>.patch holds what Blood Type changes in one. To add to it, edit pkg/<package> and save
# `git diff --no-index --no-prefix a b` against an untouched copy.
set -euo pipefail
cd "$(dirname "$0")/.."

tag=v0.0.22
packages=(abi ansi color http image md rational regex schedule svg syntax time tls toml ui verify walk watch xml zip)
# The JavaScript engine plugins run on: anomalyco/psychoscript's Blood version. A commit whose
# `rt_*` sessions are public, which the one anomalyco/thorn pins lacks.
engine=02a954549d25e0fe9feaaa66fe1cdd1566300155

stamp="$tag $engine ${packages[*]} $(cat patches/*.patch looks/host/*.h looks/host/metal/* | cksum)"
if [[ "$(cat pkg/.tag 2>/dev/null)" == "$stamp" ]]; then exit 0; fi
source=$(mktemp -d)
trap 'rm -rf "$source"' EXIT
git -c advice.detachedHead=false clone --quiet --depth 1 --branch "$tag" https://github.com/anomalyco/blood "$source"
rm -rf pkg
mkdir pkg
for package in "${packages[@]}"; do cp -R "$source/pkg/$package" "pkg/$package"; done
git init --quiet "$source/engine"
git -C "$source/engine" fetch --quiet --depth 1 https://github.com/anomalyco/psychoscript "$engine"
git -C "$source/engine" archive FETCH_HEAD blood/psychoscript/package.blood blood/psychoscript/src | tar xf - -C "$source"
mv "$source/blood/psychoscript" pkg/psychoscript
find pkg/psychoscript -name '*_tests.blood' -delete
# Platforms and programs Blood Type has no use for.
rm -rf pkg/ui/{android,web,terminal,examples,inbox}
# `ui.app`'s own tests need capabilities its manifest doesn't declare, and would be ours to check.
rm pkg/ui/app/*_tests.blood
sed -i.bak '/name: "tests"/d' pkg/ui/app/package.blood && rm pkg/ui/app/package.blood.bak
# `http` (with `tls` and `schedule` under it) is what Quick AI talks to OpenCode with. Its tests bring
# their own servers and capabilities, and are upstream's to run.
find pkg/http pkg/tls pkg/schedule -name '*_tests.blood' -delete
rm -rf pkg/http/{refusals,h3}
for package in http tls tls/io; do
    sed -i.bak '/unloaded:/d; /name: "tests"/d' "pkg/$package/package.blood" && rm "pkg/$package/package.blood.bak"
done
# `watch` reports theme files as they are saved (`walk` lists its folders); its tests are upstream's.
find pkg/walk pkg/watch -name '*_tests.blood' -delete
rm -rf pkg/watch/{refusals,cabi}
sed -i.bak '/unloaded:/d' pkg/watch/package.blood && rm pkg/watch/package.blood.bak
for patch in patches/*.patch; do patch --quiet --directory pkg --strip 1 < "$patch"; done
# How a theme's shaders and effects are drawn: ours, beside the hosts ui-looks.patch hooks them into.
cp looks/host/looks_plan.h pkg/ui/
cp looks/host/{looks_linux,looks_wgsl}.h pkg/ui/linux/
cp looks/host/{looks_mac,looks_msl}.h pkg/ui/mac/
# The Mac's own shaders, built from the ones ui-window-glass.patch changes: after changing them, run
# pkg/ui/mac/build-metallib.sh and copy these two back.
cp looks/host/metal/shaders{.metallib,_metallib.inc} pkg/ui/mac/
echo "$stamp" > pkg/.tag
