#!/usr/bin/env bash
# Run a Linux build under a private KWin compositor and session bus. Needs gcc and wgpu-native.
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ ${1:-} != --private ]]; then
    exec dbus-run-session -- bash scripts/test-gpu-recovery.sh --private
fi
work=$(mktemp -d)
app='' compositor=''
cleanup() {
    if [[ -n $app ]]; then kill "$app" 2>/dev/null || true; fi
    if [[ -n $compositor ]]; then kill "$compositor" 2>/dev/null || true; fi
    if [[ -d $work ]]; then rm -r -- "$work"; fi
}
trap cleanup EXIT
export HOME="$work" BLOODTYPE_HOME="$work/profile" XDG_RUNTIME_DIR="$work/run"
export OPENCODE_SERVER_URL=http://127.0.0.1:1
unset DISPLAY WAYLAND_DISPLAY XDG_CONFIG_HOME XDG_DATA_HOME XDG_CACHE_HOME
mkdir -m700 "$XDG_RUNTIME_DIR" "$BLOODTYPE_HOME"
gcc -Wall -shared -fPIC -x c - -o "$work/fault.so" -ldl <<'C'
#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>
void *wgpuDeviceCreateCommandEncoder(void *dev, const void *desc) {
    void *(*create)(void*,const void*) = dlsym(RTLD_NEXT, "wgpuDeviceCreateCommandEncoder");
    if (unlink(getenv("FAIL_ONCE")) == 0 || access(getenv("FAIL_ALWAYS"), F_OK) == 0) {
        fprintf(stderr, "encoder failure injected\n");
        return NULL;
    }
    return create(dev, desc);
}
int wgpuSurfacePresent(void *surface) {
    int (*present)(void*) = dlsym(RTLD_NEXT, "wgpuSurfacePresent");
    int status = present(surface);
    if (status == 1) fprintf(stderr, "presented\n");
    return status;
}
C
kwin_wayland --virtual --width 1280 --height 800 --socket isolated >"$work/kwin.log" 2>&1 &
compositor=$!
sleep 2
test -S "$XDG_RUNTIME_DIR/isolated"
export WAYLAND_DISPLAY=isolated XDG_SESSION_TYPE=wayland XDG_CURRENT_DESKTOP=KDE
export LD_LIBRARY_PATH="$PWD/build${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
export FAIL_ONCE="$work/once" FAIL_ALWAYS="$work/always"
bin=build/bloodtype
start() {
    LD_PRELOAD="$work/fault.so" "$bin" --resources resources >"$work/frames" 2>&1 &
    app=$!
    sleep 2
    grep -q '^presented' "$work/frames"
}
start
"$bin" hide
touch "$FAIL_ONCE"
"$bin" open
sleep 1
awk '/^encoder failure injected/{n++} /^presented/ && n==1 {ok=1} END{exit !(ok && n==1)}' "$work/frames"
echo "PASS transient encoder failure presents again"
"$bin" hide
touch "$FAIL_ALWAYS"
"$bin" open || true
timeout 8 tail --pid="$app" -f /dev/null
rc=0
wait "$app" || rc=$?
app=''
test "$rc" = 1
grep -q 'GPU renderer unavailable' "$work/frames"
echo "PASS persistent failure exits for service restart"
rm -- "$FAIL_ALWAYS"
start
"$bin" quit
wait "$app"
app=''
echo "PASS fresh process presents and normal quit returns zero"
