#!/usr/bin/env bash
# Builds "Blood Type.app", signed, and optionally installs it and puts `bloodtype` on your PATH.
# An installed "Rycast Blood", the app's first name, is replaced and its settings are kept.
# After the Rust app's apps/desktop/scripts/build-app.sh; the two apps live side by side, with their
# own names, bundle ids, folders and commands.
#
#   blood/scripts/build-app.sh             build blood/build/app/Blood Type.app
#   blood/scripts/build-app.sh --install   ...then quit any running Blood Type, replace the one in
#                                          /Applications, link the CLI, open it
#
# macOS grants Accessibility, the camera and calendars to the app that asks, so it has to be a bundle:
# a bare program run from Terminal borrows Terminal's.
#
# Environment:
#   BLOODTYPE_COMPILER       the compiler (default: blood)
#   BLOODTYPE_BUNDLE_ID      (default: app.rycast.BloodType)
#   BLOODTYPE_SIGN           codesign identity (default: "Rycast Code Signing" when your keychain has
#                            it, else "-", ad hoc: macOS then forgets the app's permissions at every
#                            rebuild). Import the certificate with scripts/signing-cert.sh.
#   BLOODTYPE_SIGN_REQUIRED=1 refuse to build ad hoc instead of warning
#   BLOODTYPE_APPS_DIR       where --install puts the app (default: /Applications)
#   BLOODTYPE_CLI_DIR        where --install links `bloodtype` (default: the first writable of
#                            /opt/homebrew/bin and /usr/local/bin on PATH, else ~/.local/bin)
#   BLOODTYPE_SKIP_BUILD=1   bundle blood/build/bloodtype as it is
#   BLOODTYPE_BUILD          the build number (default: the commit count of HEAD)
#   BLOODTYPE_PLIST_ONLY=1   print the Info.plist and stop (works anywhere)
set -euo pipefail

INSTALL=0
OUT=
for arg in "$@"; do
  case "$arg" in
    --install) INSTALL=1 ;;
    -h|--help) sed -n '2,27p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    -*) echo "build-app.sh: unknown flag $arg" >&2; exit 2 ;;
    *) OUT=$arg ;;
  esac
done

BLOOD_DIR=$(cd "$(dirname "$0")/.." && pwd)
ROOT=$(cd "$BLOOD_DIR/.." && pwd)
OUT=${OUT:-$BLOOD_DIR/build/app}
APP_NAME="Blood Type"
NAME=bloodtype
BUNDLE_ID=${BLOODTYPE_BUNDLE_ID:-app.rycast.BloodType}
BIN="$BLOOD_DIR/build/$NAME"
VERSION=$(sed -n 's/^pub const VERSION: str = "\(.*\)"$/\1/p' "$BLOOD_DIR/app/server.blood")
[ -n "$VERSION" ] || { echo "build-app.sh: no VERSION in app/server.blood" >&2; exit 1; }
BUILD=${BLOODTYPE_BUILD:-$(git -C "$ROOT" rev-list --count HEAD 2>/dev/null || echo 0)}

# LSUIElement: no Dock icon and no menu bar of its own, as Raycast and Tinycast. The usage strings are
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
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>LSUIElement</key><true/>
  <key>LSApplicationCategoryType</key><string>public.app-category.productivity</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSSupportsAutomaticGraphicsSwitching</key><true/>
  <key>NSCameraUsageDescription</key><string>Open Camera shows a preview so you can check yourself, and takes a photo to Pictures or the clipboard.</string>
  <key>NSCameraUseContinuityCameraDeviceType</key><true/>
  <key>NSCalendarsFullAccessUsageDescription</key><string>My Schedule shows your meetings and offers to join them when they start.</string>
  <key>NSCalendarsUsageDescription</key><string>My Schedule shows your meetings and offers to join them when they start.</string>
  <key>NSAppleEventsUsageDescription</key><string>Blood Type runs system actions (lock, empty trash, dark mode) through System Events and Finder.</string>
  <key>NSHumanReadableCopyright</key><string>MIT License</string>
</dict></plist>
PLIST
}
if [ "${BLOODTYPE_PLIST_ONLY:-0}" = 1 ]; then plist; exit 0; fi

[ "$(uname -s)" = Darwin ] || { echo "build-app.sh: builds a macOS app; run it on a Mac" >&2; exit 1; }

# The certificate the Rust app is signed with too (scripts/signing-cert.sh).
IDENTITY="Rycast Code Signing"
if [ -n "${BLOODTYPE_SIGN:-}" ]; then
  SIGN=$BLOODTYPE_SIGN
elif security find-identity -p codesigning 2>/dev/null | grep -qF "\"$IDENTITY\""; then
  SIGN=$IDENTITY
else
  SIGN=-
fi
if [ "$SIGN" = - ]; then
  echo "build-app.sh: no \"$IDENTITY\" identity in your keychains; import it with scripts/signing-cert.sh" >&2
  [ "${BLOODTYPE_SIGN_REQUIRED:-0}" = 1 ] && exit 1
  echo "build-app.sh: WARNING: signing AD HOC; macOS forgets the app's permissions at the next build" >&2
fi

if [ "${BLOODTYPE_SKIP_BUILD:-0}" != 1 ]; then
  "$BLOOD_DIR/scripts/deps.sh"
  mkdir -p "$BLOOD_DIR/build"
  (cd "$BLOOD_DIR" && "${BLOODTYPE_COMPILER:-blood}" build bloodtype.main --release -o "$BIN")
fi
[ -x "$BIN" ] || { echo "build-app.sh: no program at $BIN" >&2; exit 1; }

APP="$OUT/$APP_NAME.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/$NAME"
# Fonts, icons, plugins and themes: the program finds them here (app/bundle.blood).
# -L: some are links to files the Rust app shares.
cp -RL "$BLOOD_DIR/resources/." "$APP/Contents/Resources/"
cp "$ROOT/apps/desktop/assets/icon.icns" "$APP/Contents/Resources/icon.icns"
cp "$ROOT/LICENSE" "$APP/Contents/Resources/LICENSE"
plist > "$APP/Contents/Info.plist"
plutil -lint "$APP/Contents/Info.plist" >/dev/null

codesign --force --sign "$SIGN" --identifier "$BUNDLE_ID" "$APP"
codesign --verify --strict "$APP"
# With a certificate this names the bundle id and the certificate, not the build, so permissions last.
codesign --display --requirements - "$APP" 2>/dev/null | sed -n 's/^designated => /designated requirement: /p'
echo "built $APP ($(du -sh "$APP" | cut -f1), signed ${SIGN/#-/ad hoc})"

[ "$INSTALL" = 1 ] || exit 0

# Until Dec 23 the app was called Rycast Blood. Its settings and data move to the new name's folders
# (never over ones already there), and the old app and its command go.
LOGIN=0
OLD_APP="${BLOODTYPE_APPS_DIR:-/Applications}/Rycast Blood.app"
if [ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$OLD_APP/Contents/Info.plist" 2>/dev/null)" = app.rycast.RycastBlood ]; then
  old="$OLD_APP/Contents/MacOS/rycast-blood"
  # Its login item goes with it; the new app gets one below if it had one.
  # The first ask only starts reading the setting; the second has it.
  "$old" login >/dev/null 2>&1 && sleep 1
  case "$("$old" login 2>/dev/null || true)" in *": on") LOGIN=1 ;; esac
  "$old" login off >/dev/null 2>&1 && sleep 1
  "$old" quit >/dev/null 2>&1 || true
  for _ in $(seq 1 50); do
    set +e; "$old" status >/dev/null 2>&1; code=$?; set -e
    [ "$code" = 3 ] && break  # 3: not running
    sleep 0.1
  done
  [ "$code" = 3 ] || { echo "build-app.sh: quit Rycast Blood, then run this again" >&2; exit 1; }
  for dir in "$HOME/Library/Application Support" "$HOME/Library/Caches"; do
    if [ -d "$dir/Rycast Blood" ] && [ ! -e "$dir/$APP_NAME" ]; then
      mv "$dir/Rycast Blood" "$dir/$APP_NAME"
      echo "moved $dir/Rycast Blood to $APP_NAME"
    fi
  done
  for dir in /opt/homebrew/bin /usr/local/bin "$HOME/.local/bin" ${BLOODTYPE_CLI_DIR:+"$BLOODTYPE_CLI_DIR"}; do
    if [ "$(readlink "$dir/rycast-blood" 2>/dev/null)" = "$old" ]; then rm "$dir/rycast-blood"; fi
  done
  rm -rf "$OLD_APP"
  echo "removed $OLD_APP, which this app replaces"
fi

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
if [ "$LOGIN" = 1 ]; then
  for _ in $(seq 1 50); do "$BIN" status >/dev/null 2>&1 && break; sleep 0.1; done
  "$BIN" login on || true
fi
