#!/usr/bin/env bash
# Which display the launcher opens on, and that it outlives the one it is on: a Linux build under a
# private KWin with two displays, which draws to no screen. Needs KWin, kscreen-doctor and wgpu-native.
# usage: scripts/test-displays.sh [PROGRAM [ARGUMENT...]]
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ ${1:-} != --private ]]; then
    if [[ $# = 0 ]]; then set -- build/bloodtype --resources resources; fi
    exec env -u DISPLAY -u WAYLAND_DISPLAY dbus-run-session -- bash scripts/test-displays.sh --private "$@"
fi
shift
program=$1
work=$(mktemp -d)
app='' compositor=''
cleanup() {
    if [[ -n $app ]]; then kill "$app" 2>/dev/null || true; fi
    if [[ -n $compositor ]]; then kill "$compositor" 2>/dev/null || true; fi
    wait
    rm -r -- "$work"
}
trap cleanup EXIT
export HOME="$work" BLOODTYPE_HOME="$work/profile" XDG_RUNTIME_DIR="$work/run"
export OPENCODE_SERVER_URL=http://127.0.0.1:1 QT_LOGGING_RULES="js.debug=true" QT_FORCE_STDERR_LOGGING=1
unset XDG_CONFIG_HOME XDG_DATA_HOME XDG_CACHE_HOME
mkdir -m700 "$XDG_RUNTIME_DIR" "$BLOODTYPE_HOME"
kwin_wayland --virtual --output-count 2 --width 1920 --height 1080 --no-lockscreen --socket displays >"$work/kwin.log" 2>&1 &
compositor=$!
sleep 2
export WAYLAND_DISPLAY=displays XDG_SESSION_TYPE=wayland XDG_CURRENT_DESKTOP=KDE QT_QPA_PLATFORM=wayland
export LD_LIBRARY_PATH="$PWD/build${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
cat >"$work/where.js" <<'JS'
const found = workspace.windowList().filter((w) => w.layer > 2 && w.frameGeometry.width > 600 && /blood/i.test(w.resourceClass + w.caption));
print("WHERE " + (found.map((w) => w.output.name).join(",") || "nowhere") + " pointer " + workspace.screenAt(workspace.cursorPos).name);
JS
cat >"$work/away.js" <<'JS'
const w = workspace.windowList().find((w) => w.normalWindow && /blood/i.test(w.resourceClass + w.caption));
workspace.sendClientToScreen(w, workspace.screens.find((s) => s.name === "Virtual-1"));
workspace.activeWindow = w;
JS
kwin() { busctl --user call org.kde.KWin "$@"; }
# A script's file, then a name KWin hasn't had.
run_in_kwin() {
    local id
    id=$(kwin /Scripting org.kde.kwin.Scripting loadScript ss "$1" "$2" | cut -d' ' -f2)
    kwin "/Scripting/Script$id" org.kde.kwin.Script run
}
asked=0 failed=0
# The display that shows the launcher, by KWin's word, then the pointer's.
where() {
    run_in_kwin "$work/where.js" "where$asked"
    sleep 0.2
    # As many answers as questions, or this one is missing.
    if [[ $(grep -c 'WHERE ' "$work/kwin.log") != "$asked" ]]; then echo "no answer from KWin"; return; fi
    grep -o 'WHERE .*' "$work/kwin.log" | tail -1
}
expect() {
    local said
    # KWin takes a script's name once.
    asked=$((asked + 1))
    said=$(where)
    if [[ "$said " = "WHERE $2 "* ]]; then echo "PASS $1"; else echo "FAIL $1: wanted $2, got $said"; failed=1; fi
}
opens_on() {
    "$program" open >/dev/null
    sleep 0.7
    expect "$1" "$2"
    "$program" hide >/dev/null
    sleep 0.3
}
# The summon hotkey, as Plasma sends it.
press() {
    local about=(org.kde.kglobalaccel /component/bloodtype org.kde.kglobalaccel.Component) name
    name=$(busctl --user call "${about[@]}" shortcutNames | cut -d'"' -f2)
    busctl --user call "${about[@]}" invokeShortcut s "$name" >/dev/null
}
summons() {
    press
    sleep 0.7
    expect "$1" "$2"
    press
    sleep 0.3
    expect "$1, and away again" nowhere
}
screens() { kscreen-doctor "$@" >/dev/null 2>&1; sleep 1; }
# kscreen-doctor's first change of priority is lost when nothing asked for the displays before.
second_is_main() { screens output.Virtual-1.priority.1; screens output.Virtual-1.priority.1; }
"$@" >"$work/app.log" 2>&1 &
app=$!
sleep 3
"$program" hide >/dev/null
"$program" hotkeys bind launcher.summon cmd+space >/dev/null
opens_on "the pointer's display" Virtual-0
expect "nothing shows once it is hidden" nowhere
second_is_main
"$program" window screen main >/dev/null
opens_on "the main display, away from the pointer" Virtual-1
screens output.Virtual-1.disable
opens_on "the display left when its own is gone" Virtual-0
screens output.Virtual-1.enable output.Virtual-1.position.1920,0
second_is_main
opens_on "its display once that is back" Virtual-1
"$program" window screen mouse >/dev/null
opens_on "the pointer's display again" Virtual-0
# Settings is a window like any app's. Moved away from the pointer, it is the one in front there.
"$program" settings >/dev/null
sleep 1
run_in_kwin "$work/away.js" away
sleep 0.5
"$program" window screen window >/dev/null
opens_on "the active window's display, away from the pointer" Virtual-1
"$program" window screen mouse >/dev/null
opens_on "the pointer's display, away from the active window" Virtual-0
# KWin moves the pointer off a display that goes, and leaves it there when that is back.
screens output.Virtual-0.disable
screens output.Virtual-0.enable output.Virtual-0.position.0,0 output.Virtual-1.position.1920,0
summons "the hotkey, where the pointer went" "Virtual-1 pointer Virtual-1"
screens output.Virtual-1.disable
screens output.Virtual-1.enable output.Virtual-1.position.1920,0
summons "the hotkey, where the pointer went back to" "Virtual-0 pointer Virtual-0"
# Unplugged while the launcher shows: whether it stays or closes, the next summon has to show it.
"$program" open >/dev/null
sleep 0.5
screens output.Virtual-0.disable
"$program" hide >/dev/null
opens_on "the other display after its own went while it showed" Virtual-1
screens output.Virtual-0.enable output.Virtual-0.position.1920,0
for turn in 1 2 3; do
    screens output.Virtual-1.disable
    opens_on "round $turn, one display gone" Virtual-0
    screens output.Virtual-1.enable output.Virtual-1.position.3840,0
done
if ! kill -0 "$app"; then echo "FAIL Blood Type stopped"; tail -5 "$work/app.log"; failed=1; fi
exit "$failed"
