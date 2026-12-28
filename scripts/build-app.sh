#!/usr/bin/env bash
# Builds "Blood Type.app", signed, and optionally installs it and puts `bloodtype` on your PATH.
#
#   scripts/build-app.sh             build build/app/Blood Type.app
#   scripts/build-app.sh --install   ...then quit any running Blood Type, replace the one in
#                                          /Applications, link the CLI, open it. Signed ad hoc, it also
#                                          clears the permissions the last build was given
#   scripts/build-app.sh --demos     ...with the demo plugins (plugins/demo-*), for development;
#                                          goes with --install. Releases never have them.
#
# macOS grants Accessibility, the camera, calendars and contacts to the app that asks, so it has to be a bundle:
# a bare program run from Terminal borrows Terminal's.
#
# Environment:
#   BLOODTYPE_COMPILER       the compiler (default: blood)
#   BLOODTYPE_BUNDLE_ID      (default: app.bloodtype.BloodType)
#   BLOODTYPE_SIGN           codesign identity (default: "Blood Type Code Signing" when your keychain has
#                            it, else "-", ad hoc: macOS then forgets the app's permissions at every
#                            rebuild). Import the certificate with scripts/signing-cert.sh.
#   BLOODTYPE_SIGN_REQUIRED=1 refuse to build ad hoc instead of warning
#   BLOODTYPE_APPS_DIR       where --install puts the app (default: /Applications)
#   BLOODTYPE_CLI_DIR        where --install links `bloodtype` (default: the first writable of
#                            /opt/homebrew/bin and /usr/local/bin on PATH, else ~/.local/bin)
#   BLOODTYPE_SKIP_BUILD=1   bundle build/bloodtype as it is
#   BLOODTYPE_BUILD          the build number (default: the commit count of HEAD)
#   BLOODTYPE_PLIST_ONLY=1   print the Info.plist and stop (works anywhere)
set -euo pipefail

INSTALL=0
DEMOS=0
OUT=
for arg in "$@"; do
  case "$arg" in
    --install) INSTALL=1 ;;
    --demos) DEMOS=1 ;;
    -h|--help) sed -n '2,26p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    -*) echo "build-app.sh: unknown flag $arg" >&2; exit 2 ;;
    *) OUT=$arg ;;
  esac
done

ROOT=$(cd "$(dirname "$0")/.." && pwd)
OUT=${OUT:-$ROOT/build/app}
APP_NAME="Blood Type"
NAME=bloodtype
# macOS ties the permissions the app was given to this id.
BUNDLE_ID=${BLOODTYPE_BUNDLE_ID:-app.bloodtype.BloodType}
BIN="$ROOT/build/$NAME"
VERSION=$(sed -n 's/^pub const VERSION: str = "\(.*\)"$/\1/p' "$ROOT/app/server.blood")
[ -n "$VERSION" ] || { echo "build-app.sh: no VERSION in app/server.blood" >&2; exit 1; }
BUILD=${BLOODTYPE_BUILD:-$(git -C "$ROOT" rev-list --count HEAD 2>/dev/null || echo 0)}
COMMIT=$(git -C "$ROOT" rev-parse HEAD 2>/dev/null || true)  # scripts/publish.sh reads it back

# LSUIElement: no Dock icon and no menu bar of its own, as Raycast. The usage strings are
# what macOS shows when Blood Type first asks.
plist() {
  cat <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>$APP_NAME</string>
  <key>CFBundleDisplayName</key><string>$APP_NAME</string>
  <key>CFBundleIdentifier</key><string>$BUNDLE_ID</string>
  <key>CFBundleExecutable</key><string>$NAME</string>
  <key>CFBundleIconFile</key><string>icon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleVersion</key><string>$BUILD</string>
  <key>BloodTypeCommit</key><string>$COMMIT</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>LSUIElement</key><true/>
  <key>LSApplicationCategoryType</key><string>public.app-category.productivity</string>
  <key>CFBundleURLTypes</key><array><dict>
    <key>CFBundleURLName</key><string>$BUNDLE_ID</string>
    <key>CFBundleURLSchemes</key><array><string>bloodtype</string></array>
  </dict></array>
  <key>NSServices</key><array>
    <dict>
      <key>NSMenuItem</key><dict><key>default</key><string>Ask $APP_NAME</string></dict>
      <key>NSMessage</key><string>bloodtypeService</string>
      <key>NSUserData</key><string>ask</string>
      <key>NSPortName</key><string>$APP_NAME</string>
      <key>NSSendTypes</key><array><string>NSStringPboardType</string><string>public.utf8-plain-text</string></array>
      <key>NSRequiredContext</key><dict/>
    </dict>
    <dict>
      <key>NSMenuItem</key><dict><key>default</key><string>Search with $APP_NAME</string></dict>
      <key>NSMessage</key><string>bloodtypeService</string>
      <key>NSUserData</key><string>search</string>
      <key>NSPortName</key><string>$APP_NAME</string>
      <key>NSSendTypes</key><array><string>NSStringPboardType</string><string>public.utf8-plain-text</string></array>
      <key>NSRequiredContext</key><dict/>
    </dict>
  </array>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSSupportsAutomaticGraphicsSwitching</key><true/>
  <key>NSCameraUsageDescription</key><string>Open Camera shows a preview so you can check yourself, and takes a photo to Pictures or the clipboard.</string>
  <key>NSCameraUseContinuityCameraDeviceType</key><true/>
  <key>NSMicrophoneUsageDescription</key><string>Dictation records what you say while it is on, and turns it into text on this Mac.</string>
  <key>NSCalendarsFullAccessUsageDescription</key><string>My Schedule shows your meetings and offers to join them when they start.</string>
  <key>NSCalendarsUsageDescription</key><string>My Schedule shows your meetings and offers to join them when they start.</string>
  <key>NSContactsUsageDescription</key><string>Search Contacts finds people to call, message or email, and Create Contact adds new ones.</string>
  <key>NSAppleEventsUsageDescription</key><string>Blood Type runs system actions (lock, empty trash, dark mode) through System Events and Finder.</string>
  <key>NSBluetoothAlwaysUsageDescription</key><string>Toggle Bluetooth turns Bluetooth on and off.</string>
  <key>NSHumanReadableCopyright</key><string>MIT License</string>
</dict></plist>
PLIST
}
if [ "${BLOODTYPE_PLIST_ONLY:-0}" = 1 ]; then plist; exit 0; fi

[ "$(uname -s)" = Darwin ] || { echo "build-app.sh: builds a macOS app; run it on a Mac" >&2; exit 1; }

# Made by scripts/signing-cert.sh.
IDENTITY="Blood Type Code Signing"
if [ -n "${BLOODTYPE_SIGN:-}" ]; then
  SIGN=$BLOODTYPE_SIGN
elif security find-identity -p codesigning 2>/dev/null | grep -qF "\"$IDENTITY\""; then
  SIGN=$IDENTITY
else
  SIGN=-
fi
if [ "$SIGN" = - ]; then
  echo "build-app.sh: no \"$IDENTITY\" identity in your keychains; make and import one with scripts/signing-cert.sh" >&2
  [ "${BLOODTYPE_SIGN_REQUIRED:-0}" = 1 ] && exit 1
  echo "build-app.sh: WARNING: signing AD HOC; macOS forgets the app's permissions at the next build" >&2
fi

if [ "${BLOODTYPE_SKIP_BUILD:-0}" != 1 ]; then
  "$ROOT/scripts/deps.sh"
  mkdir -p "$ROOT/build"
  (cd "$ROOT" && "${BLOODTYPE_COMPILER:-blood}" build bloodtype.main --release -o "$BIN")
fi
[ -x "$BIN" ] || { echo "build-app.sh: no program at $BIN" >&2; exit 1; }

APP="$OUT/$APP_NAME.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/$NAME"
# Fonts, icons, plugins and themes: the program finds them here (app/bundle.blood).
# -L: the plugins and docs among them are links.
cp -RL "$ROOT/resources/." "$APP/Contents/Resources/"
rm -rf "$APP/Contents/Resources/raycast/"{test,fixtures} "$APP/Contents/Resources/browser-extension/test"
rm -rf "$APP/Contents/Resources/plugins"/{linux-tools,icloud}
[ "$DEMOS" = 1 ] || rm -rf "$APP/Contents/Resources/plugins"/demo-*
cp "$ROOT/icon/icon.icns" "$APP/Contents/Resources/icon.icns"
cp "$ROOT/LICENSE" "$APP/Contents/Resources/LICENSE"
plist > "$APP/Contents/Info.plist"
plutil -lint "$APP/Contents/Info.plist" >/dev/null

codesign --force --sign "$SIGN" --identifier "$BUNDLE_ID" "$APP"
codesign --verify --strict "$APP"
# With a certificate this names the bundle id and the certificate, not the build, so permissions last.
codesign --display --requirements - "$APP" 2>/dev/null | sed -n 's/^designated => /designated requirement: /p'
echo "built $APP ($(du -sh "$APP" | cut -f1), signed ${SIGN/#-/ad hoc})"

[ "$INSTALL" = 1 ] || exit 0

# Quit the running one, and wait for its socket to close, or the new one hands its launch to it.
"$BIN" quit >/dev/null 2>&1 || true
for _ in $(seq 1 50); do
  set +e; "$BIN" status >/dev/null 2>&1; code=$?; set -e
  [ "$code" = 3 ] && break  # 3: not running
  sleep 0.1
done

APPS_DIR=${BLOODTYPE_APPS_DIR:-/Applications}
DEST="$APPS_DIR/$APP_NAME.app"
mkdir -p "$APPS_DIR"
rm -rf "$DEST"
/usr/bin/ditto "$APP" "$DEST"
echo "installed $DEST"
if [ "$SIGN" = - ]; then
  # Useless to this build, and in the way: they show as granted.
  BLOODTYPE_BUNDLE_ID=$BUNDLE_ID BLOODTYPE_APPS_DIR=$APPS_DIR "$ROOT/scripts/clear-permissions.sh" ||
    echo "build-app.sh: couldn't clear the last build's permissions; run scripts/clear-permissions.sh" >&2
fi

on_path() { case ":$PATH:" in *":$1:"*) return 0 ;; *) return 1 ;; esac; }
CLI_DIR=${BLOODTYPE_CLI_DIR:-}
if [ -z "$CLI_DIR" ]; then
  for dir in /opt/homebrew/bin /usr/local/bin; do
    if [ -d "$dir" ] && [ -w "$dir" ] && on_path "$dir"; then CLI_DIR=$dir; break; fi
  done
fi
CLI_DIR=${CLI_DIR:-$HOME/.local/bin}
mkdir -p "$CLI_DIR"
ln -sf "$DEST/Contents/MacOS/$NAME" "$CLI_DIR/$NAME"
echo "linked $CLI_DIR/$NAME -> $DEST/Contents/MacOS/$NAME"
on_path "$CLI_DIR" || echo "note: $CLI_DIR isn't on your PATH; add it to use \`$NAME\` from a shell" >&2

/usr/bin/open "$DEST"
