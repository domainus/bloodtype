#!/usr/bin/env bash
# Builds Rycast.app, signed, and optionally installs it and puts `rycast` on your PATH.
# Shaped after opencode-rune's apps/desktop/scripts/build-app.sh (its Info.plist and signing),
# minus its release-only steps (notarizing, symbol splitting, code layers).
#
#   apps/desktop/scripts/build-app.sh             build target/app/Rycast.app
#   apps/desktop/scripts/build-app.sh --install   ...then quit any running Rycast, replace
#                                                 /Applications/Rycast.app, link the CLI, open it
#
# Why a bundle: macOS grants Accessibility and Input Monitoring to the app that asks. A bare
# binary run from Terminal borrows Terminal's grants; Rycast.app gets its own, under its own
# name, and can launch at login (Settings > General, or `rycast login on`).
#
# Environment:
#   RYCAST_PROFILE      cargo profile (default: release)
#   RYCAST_TARGET       cargo target triple (default: the host's)
#   RYCAST_BUNDLE_ID    (default: app.rycast.Rycast)
#   RYCAST_SIGN         codesign identity (default: "Rycast Code Signing" when your keychain has
#                       it, else "-", ad hoc). macOS ties Accessibility and Input Monitoring
#                       grants to the signature's designated requirement. Ad hoc, that is this
#                       exact build's hash, so every rebuild loses them; with the Rycast
#                       certificate it is the bundle id plus the certificate, the same for every
#                       build, so grants survive rebuilds and `brew upgrade`. Import the
#                       certificate with scripts/signing-cert.sh. A named identity that can't
#                       sign is an error, never a silent ad-hoc build.
#   RYCAST_SIGN_REQUIRED=1  refuse to build ad hoc instead of warning
#   RYCAST_APPS_DIR     where --install puts the app (default: /Applications)
#   RYCAST_CLI_DIR      where --install links `rycast` (default: the first writable of
#                       /opt/homebrew/bin and /usr/local/bin on PATH, else ~/.local/bin)
#   RYCAST_SKIP_BUILD=1 bundle the binary cargo already built
#   RYCAST_BUILD        the build number (default: the commit count of HEAD, as scripts/release.sh
#                       tags it); baked into the binary (`rycast --version`) and CFBundleVersion
set -euo pipefail

INSTALL=0
OUT=
for arg in "$@"; do
  case "$arg" in
    --install) INSTALL=1 ;;
    -h|--help) sed -n '2,32p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    -*) echo "build-app.sh: unknown flag $arg" >&2; exit 2 ;;
    *) OUT=$arg ;;
  esac
done

ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
OUT=${OUT:-$ROOT/target/app}
APP_NAME=Rycast
BUNDLE_ID=${RYCAST_BUNDLE_ID:-app.rycast.Rycast}
PROFILE=${RYCAST_PROFILE:-release}
# The self-signed certificate every release is signed with (scripts/signing-cert.sh).
IDENTITY="Rycast Code Signing"
if [ -n "${RYCAST_SIGN:-}" ]; then
  SIGN=$RYCAST_SIGN
elif security find-identity -p codesigning 2>/dev/null | grep -qF "\"$IDENTITY\""; then
  SIGN=$IDENTITY
else
  SIGN=-
fi
VERSION=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$ROOT/apps/desktop/Cargo.toml" | head -n 1)
# apps/desktop/build.rs reads the same RYCAST_BUILD, so the binary and Info.plist agree.
export RYCAST_BUILD=${RYCAST_BUILD:-$(git -C "$ROOT" rev-list --count HEAD 2>/dev/null || echo 0)}

[ "$(uname -s)" = Darwin ] || { echo "build-app.sh: builds a macOS app; run it on a Mac" >&2; exit 1; }
if [ "$SIGN" = - ]; then
  echo "build-app.sh: no \"$IDENTITY\" identity in your keychains; import it with scripts/signing-cert.sh" >&2
  [ "${RYCAST_SIGN_REQUIRED:-0}" = 1 ] && exit 1
  echo "build-app.sh: WARNING: signing AD HOC; macOS forgets Accessibility and Input Monitoring for this build" >&2
  [ -n "${GITHUB_ACTIONS:-}" ] && echo "::warning::Rycast.app is signed ad hoc; permissions won't survive the upgrade"
fi

cargo_args=(build --profile "$PROFILE" --locked -p rycast-desktop --manifest-path "$ROOT/Cargo.toml")
TARGET_DIR=${CARGO_TARGET_DIR:-$ROOT/target}
if [ -n "${RYCAST_TARGET:-}" ]; then
  cargo_args+=(--target "$RYCAST_TARGET")
  BIN="$TARGET_DIR/$RYCAST_TARGET/$PROFILE/rycast"
else
  BIN="$TARGET_DIR/$PROFILE/rycast"
fi
if [ "${RYCAST_SKIP_BUILD:-0}" != 1 ]; then
  cargo "${cargo_args[@]}"
fi
[ -x "$BIN" ] || { echo "build-app.sh: no binary at $BIN" >&2; exit 1; }

APP="$OUT/$APP_NAME.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/rycast"
cp "$ROOT/apps/desktop/assets/icon.icns" "$APP/Contents/Resources/icon.icns"
cp "$ROOT/LICENSE" "$APP/Contents/Resources/LICENSE"

# LSUIElement: an agent app (no Dock icon, no menu bar of its own), as Raycast and Tinycast are.
# Rune also switches to the accessory policy at launch; the key keeps the Dock icon from
# flashing up before it does. The usage strings are what macOS shows when Rycast first drives
# another app (system actions run AppleScript against System Events and Finder).
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>$APP_NAME</string>
  <key>CFBundleDisplayName</key><string>$APP_NAME</string>
  <key>CFBundleIdentifier</key><string>$BUNDLE_ID</string>
  <key>CFBundleExecutable</key><string>rycast</string>
  <key>CFBundleIconFile</key><string>icon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleVersion</key><string>$RYCAST_BUILD</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>LSUIElement</key><true/>
  <key>LSApplicationCategoryType</key><string>public.app-category.productivity</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSSupportsAutomaticGraphicsSwitching</key><true/>
  <key>NSCameraUsageDescription</key><string>Open Camera shows a preview so you can check yourself, and takes a photo to Pictures or the clipboard.</string>
  <key>NSCameraUseContinuityCameraDeviceType</key><true/>
  <key>NSCalendarsFullAccessUsageDescription</key><string>My Schedule shows your meetings and offers to join them when they start.</string>
  <key>NSCalendarsUsageDescription</key><string>My Schedule shows your meetings and offers to join them when they start.</string>
  <key>NSAppleEventsUsageDescription</key><string>Rycast runs system actions (lock, empty trash, dark mode) through System Events and Finder.</string>
  <key>NSHumanReadableCopyright</key><string>MIT License</string>
</dict></plist>
PLIST
plutil -lint "$APP/Contents/Info.plist" >/dev/null

codesign --force --sign "$SIGN" --identifier "$BUNDLE_ID" "$APP"
codesign --verify --strict "$APP"
# With a certificate the designated requirement reads `identifier "app.rycast.Rycast" and
# certificate leaf/root = H"<certificate hash>"`: no build hash, so it is the same every build.
codesign --display --requirements - "$APP" 2>/dev/null | sed -n 's/^designated => /designated requirement: /p'
echo "built $APP ($(du -sh "$APP" | cut -f1), signed ${SIGN/#-/ad hoc})"

[ "$INSTALL" = 1 ] || exit 0

# Quit the running Rycast (whichever binary it is: the control protocol is the same), and wait
# for its socket to close so the new one doesn't hand its launch to the old one.
"$BIN" quit >/dev/null 2>&1 || true
for _ in $(seq 1 50); do
  set +e; "$BIN" status >/dev/null 2>&1; code=$?; set -e
  [ "$code" = 3 ] && break  # 3: not running (crates/rycast-control/src/cli.rs, exit::NOT_RUNNING)
  sleep 0.1
done

APPS_DIR=${RYCAST_APPS_DIR:-/Applications}
DEST="$APPS_DIR/$APP_NAME.app"
mkdir -p "$APPS_DIR"
rm -rf "$DEST"
/usr/bin/ditto "$APP" "$DEST"
echo "installed $DEST"

on_path() { case ":$PATH:" in *":$1:"*) return 0 ;; *) return 1 ;; esac; }
CLI_DIR=${RYCAST_CLI_DIR:-}
if [ -z "$CLI_DIR" ]; then
  for dir in /opt/homebrew/bin /usr/local/bin; do
    if [ -d "$dir" ] && [ -w "$dir" ] && on_path "$dir"; then CLI_DIR=$dir; break; fi
  done
fi
CLI_DIR=${CLI_DIR:-$HOME/.local/bin}
mkdir -p "$CLI_DIR"
ln -sf "$DEST/Contents/MacOS/rycast" "$CLI_DIR/rycast"
echo "linked $CLI_DIR/rycast -> $DEST/Contents/MacOS/rycast"
on_path "$CLI_DIR" || echo "note: $CLI_DIR isn't on your PATH; add it to use \`rycast\` from a shell" >&2

/usr/bin/open "$DEST"
