#!/usr/bin/env bash
# Clears every macOS permission Blood Type has been given or refused, so macOS asks for each afresh.
#
#   scripts/clear-permissions.sh     quit Blood Type, clear them, open it again if it was running
#
# Run it after updating an app signed ad hoc: macOS keeps the old build's switches, which look on in
# System Settings but do nothing for the new one. `build-app.sh --install` runs it for you then.
#
# That is everything in System Settings › Privacy & Security: Accessibility, Input Monitoring, Camera,
# Calendars, Automation (System Events, Finder), files and folders, and whatever a later version asks
# for. Notifications and the login item are kept elsewhere, and stay as they are.
#
# Environment:
#   BLOODTYPE_BUNDLE_ID      (default: app.bloodtype.BloodType)
#   BLOODTYPE_APPS_DIR       where the app is (default: /Applications)
set -euo pipefail

case "${1:-}" in
  "") ;;
  -h|--help) sed -n '2,15p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
  *) echo "clear-permissions.sh: unknown argument $1" >&2; exit 2 ;;
esac
[ "$(uname -s)" = Darwin ] || { echo "clear-permissions.sh: clears macOS permissions; run it on a Mac" >&2; exit 1; }

BUNDLE_ID=${BLOODTYPE_BUNDLE_ID:-app.bloodtype.BloodType}
APP="${BLOODTYPE_APPS_DIR:-/Applications}/Blood Type.app"
BIN="$APP/Contents/MacOS/bloodtype"
[ -x "$BIN" ] || { echo "clear-permissions.sh: no app at $APP" >&2; exit 1; }

stopped() { local code=0; "$BIN" status >/dev/null 2>&1 || code=$?; [ "$code" = 3 ]; }  # 3: not running

# Quit first: taking Accessibility from an app that is watching the keyboard can freeze all input.
REOPEN=0
if ! stopped; then
  REOPEN=1
  "$BIN" quit >/dev/null 2>&1 || true
  for _ in $(seq 1 50); do stopped && break; sleep 0.1; done
  stopped || { echo "clear-permissions.sh: Blood Type didn't quit; quit it and run this again" >&2; exit 1; }
fi

# tccutil refuses a bundle id macOS doesn't know, as it may not just after an update.
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "$APP" || true
STATUS=0
tccutil reset All "$BUNDLE_ID" || STATUS=$?
# All only switches Input Monitoring off; by name, the app leaves the list too.
tccutil reset ListenEvent "$BUNDLE_ID" || STATUS=$?

[ "$REOPEN" = 0 ] || open "$APP"
exit "$STATUS"
