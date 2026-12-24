#!/usr/bin/env bash
# Installs Blood Type for the current user on Linux. Made for systems whose /usr is read-only
# (Bazzite and other Fedora Atomic desktops), and works on any other. Never writes below /usr and
# never needs root. Run it again to update.
#
#   scripts/install-linux.sh              build if there is no build/bloodtype, install, start
#   scripts/install-linux.sh --dry-run    say what it would do, and change nothing
#   scripts/install-linux.sh --status     what is installed, and which helper programs are missing
#   scripts/install-linux.sh --uninstall  remove what it installed; settings and data stay
#
# Options (give the same folders to --uninstall and --status as when installing):
#   --prefix DIR         where everything goes (default: ~/.local)
#   --bin-dir DIR        the `bloodtype` command (default: PREFIX/bin)
#   --resources-dir DIR  fonts, icons, themes, plugins (default: PREFIX/lib/bloodtype/resources)
#   --binary FILE        the program to install (default: build/bloodtype). A libwgpu_native.so in the
#                        same folder is installed with it.
#   --build              build even when there is a program already
#   --autostart          start at login with an XDG autostart entry instead of a systemd user unit
#                        (chosen by itself where there is no systemctl)
#   --no-unit            don't start at login at all
#   --no-desktop         no entry in the applications menu
#   --no-start           don't start Blood Type now
#
# What goes where, from packaging/linux/:
#   PREFIX/bin/bloodtype                         a script that starts the program with its resources
#   PREFIX/lib/bloodtype/                        the program, its icon, resources
#   $XDG_DATA_HOME/applications/app.bloodtype.BloodType.desktop
#   $XDG_CONFIG_HOME/systemd/user/bloodtype.service, or $XDG_CONFIG_HOME/autostart/bloodtype.desktop
#
# Environment:
#   BLOOD_CC             the C compiler Blood uses (default: clang-19)
#   BLOODTYPE_COMPILER   the Blood compiler (default: blood)
set -euo pipefail

say() { printf 'install-linux.sh: %s\n' "$*"; }
warn() { printf 'install-linux.sh: %s\n' "$*" >&2; }
die() { warn "$*"; exit 1; }
usage() { sed -n '2,/^set -euo/p' "$0" | sed -e '$d' -e 's/^# \{0,1\}//'; }

ROOT=$(cd "$(dirname "$0")/.." && pwd)
TEMPLATES=$ROOT/packaging/linux
MARK=.bloodtype-resources  # says a resources folder is ours to replace or remove

MODE=install DRY=0 BUILD=0 DESKTOP=1 LOGIN=unit START=1
PREFIX='' BIN_DIR='' RESOURCES_DIR='' BINARY=''

while [ $# -gt 0 ]; do
  case "$1" in
    --prefix|--bin-dir|--resources-dir|--binary)
      [ -n "${2-}" ] || { warn "$1 needs a value"; exit 2; }
      case "$1" in
        --prefix) PREFIX=$2 ;;
        --bin-dir) BIN_DIR=$2 ;;
        --resources-dir) RESOURCES_DIR=$2 ;;
        --binary) BINARY=$2 ;;
      esac
      shift ;;
    --build) BUILD=1 ;;
    --autostart) LOGIN=autostart ;;
    --no-unit) LOGIN=none ;;
    --no-desktop) DESKTOP=0 ;;
    --no-start) START=0 ;;
    --uninstall) MODE=uninstall ;;
    --status) MODE=status ;;
    --dry-run) DRY=1 ;;
    -h|--help) usage; exit 0 ;;
    *) warn "unknown option $1 (--help lists them)"; exit 2 ;;
  esac
  shift
done

# --- Folders

# Absolute, for they are written into files. The refused characters are special in a desktop entry, a
# systemd unit or the wrapper script.
folder() {
  local dir=$1
  case "$dir" in /*) ;; *) dir=$PWD/$dir ;; esac
  while [ "$dir" != / ] && [ "${dir%/}" != "$dir" ]; do dir=${dir%/}; done
  case "$dir" in
    *[\"\'\\\$\`%]*|*$'\n'*) die "can't install to a path with quotes, \\, \$, \` or %: $dir" ;;
    */../*|*/..|*/./*|*/.) die "give the path without . or ..: $dir" ;;
    /|/usr|/usr/*|/bin|/bin/*|/lib|/lib/*|/lib64|/lib64/*|/sbin|/sbin/*|/etc|/etc/*)
      die "$dir belongs to the system; choose a folder in your home" ;;
  esac
  printf '%s\n' "$dir"
}

[ -n "${HOME-}" ] || die "HOME is not set"
PREFIX=$(folder "${PREFIX:-$HOME/.local}")
BIN_DIR=$(folder "${BIN_DIR:-$PREFIX/bin}")
LIB_DIR=$PREFIX/lib/bloodtype
RESOURCES_DIR=$(folder "${RESOURCES_DIR:-$LIB_DIR/resources}")
DATA_HOME=$(folder "${XDG_DATA_HOME:-$HOME/.local/share}")
CONFIG_HOME=$(folder "${XDG_CONFIG_HOME:-$HOME/.config}")

case "$LIB_DIR/ $BIN_DIR/" in
  "$RESOURCES_DIR"/*|*" $RESOURCES_DIR"/*) die "--resources-dir needs a folder of its own" ;;
esac

COMMAND=$BIN_DIR/bloodtype
# The desktop portal knows the app by this file's name (APP_ID in libs/os/portal_hotkeys.blood).
MENU_ENTRY=$DATA_HOME/applications/app.bloodtype.BloodType.desktop
# What it was called before.
OLD_MENU_ENTRY=$DATA_HOME/applications/bloodtype.desktop
UNIT=$CONFIG_HOME/systemd/user/bloodtype.service
AUTOSTART=$CONFIG_HOME/autostart/bloodtype.desktop

[ "$DRY" = 1 ] || [ "$(uname -s)" = Linux ] || die "installs on Linux; on a Mac use scripts/build-app.sh"
[ "$(id -u)" != 0 ] || die "run it as yourself, not root: it installs for one user"

# --- Doing things, or only saying them

run() {
  if [ "$DRY" = 1 ]; then printf 'would run:'; printf ' %q' "$@"; printf '\n'; else "$@"; fi
}

# The same, where a failure is worth a word but not the installation.
try() { run "$@" || warn "failed, going on: $*"; }

# Puts a file in place in one step, so a program that is running keeps its old one.
put() {  # MODE FROM TO
  if [ "$DRY" = 1 ]; then echo "would write: $3"; return; fi
  mkdir -p "$(dirname "$3")"
  cp "$2" "$3.new"
  chmod "$1" "$3.new"
  mv -f "$3.new" "$3"
}

fill() {  # MODE TEMPLATE TO
  local text filled
  text=$(cat "$TEMPLATES/$2")
  text=${text//@BIN_DIR@/"$BIN_DIR"}
  text=${text//@LIB_DIR@/"$LIB_DIR"}
  text=${text//@RESOURCES_DIR@/"$RESOURCES_DIR"}
  filled=$(mktemp "${TMPDIR:-/tmp}/bloodtype.XXXXXX")
  printf '%s\n' "$text" >"$filled"
  put "$1" "$filled" "$3"
  rm -f "$filled"
}

remove() { if [ -e "$1" ] || [ -L "$1" ]; then run rm -f "$1"; fi; }
have() { command -v "$1" >/dev/null 2>&1; }
user_systemd() { have systemctl && systemctl --user show-environment >/dev/null 2>&1; }

# Whether RESOURCES_DIR may be replaced: missing, empty, or put there by this script.
ours() { [ ! -e "$RESOURCES_DIR" ] || [ -e "$RESOURCES_DIR/$MARK" ] || [ -z "$(ls -A "$RESOURCES_DIR")" ]; }

# An autostart entry that starts what was installed. Blood Type's own Launch at Login writes the same
# file, naming the wrapper when it exists or the program itself.
our_autostart() { [ -f "$AUTOSTART" ] && grep -qF -e "Exec=\"$COMMAND\"" -e "Exec=\"$LIB_DIR/bloodtype\"" "$AUTOSTART"; }

# Quits a running Blood Type and waits for its socket to close, or a new one would hand over to it.
quit_running() {
  [ -x "$COMMAND" ] || return 0
  if [ "$DRY" = 1 ]; then echo "would quit a running Blood Type"; return; fi
  "$COMMAND" quit >/dev/null 2>&1 || true
  local code
  for _ in $(seq 1 50); do
    code=0
    "$COMMAND" status >/dev/null 2>&1 || code=$?
    [ "$code" = 0 ] || [ "$code" = 1 ] || return 0  # 3: not running; others: it can't start
    sleep 0.1
  done
  warn "the running Blood Type didn't quit; quit it yourself to use the new one"
}

refresh_menu() { if have update-desktop-database; then try update-desktop-database -q "$DATA_HOME/applications"; fi; }

# Only one that starts this copy: the name isn't ours alone.
remove_old_entry() { if grep -qsF "$COMMAND" "$OLD_MENU_ENTRY"; then remove "$OLD_MENU_ENTRY"; fi; }

# --- Commands

status() {
  local name path
  for path in "$COMMAND" "$LIB_DIR/bloodtype" "$RESOURCES_DIR" "$MENU_ENTRY" "$UNIT" "$AUTOSTART"; do
    if [ -e "$path" ]; then echo "present  $path"; else echo "absent   $path"; fi
  done
  if [ -e "$UNIT" ] && user_systemd; then
    echo "service  $(systemctl --user is-enabled bloodtype.service 2>/dev/null || true), $(systemctl --user is-active bloodtype.service 2>/dev/null || true)"
  fi
  echo "session  ${XDG_SESSION_TYPE:-unknown}, ${XDG_CURRENT_DESKTOP:-unknown desktop}"
  echo "helper programs on this PATH (docs/linux.md says what each is for):"
  for name in gdbus kdotool wl-copy wl-paste wtype kwin-input ydotool dotool kscreen-doctor \
    plasma-apply-colorscheme kreadconfig6 kwriteconfig6 gsettings loginctl systemctl gio wpctl \
    xdotool xclip plocate secret-tool notify-send; do
    if have "$name"; then echo "  yes  $name"; else echo "  no   $name"; fi
  done
  if [ -x "$COMMAND" ]; then "$COMMAND" status || true; fi
}

uninstall() {
  ours || die "$RESOURCES_DIR wasn't put there by this script; remove it yourself"
  quit_running
  if [ -e "$UNIT" ]; then
    if user_systemd; then try systemctl --user disable --now bloodtype.service; fi
    remove "$UNIT"
    if user_systemd; then try systemctl --user daemon-reload; fi
  fi
  if our_autostart; then remove "$AUTOSTART"; fi
  remove_old_entry
  if [ -e "$MENU_ENTRY" ]; then remove "$MENU_ENTRY"; refresh_menu; fi
  remove "$COMMAND"
  if [ -e "$RESOURCES_DIR" ]; then run rm -rf "$RESOURCES_DIR"; fi
  remove "$LIB_DIR/bloodtype"
  remove "$LIB_DIR/libwgpu_native.so"
  remove "$LIB_DIR/icon.png"
  if [ -d "$LIB_DIR" ] && [ "$DRY" = 0 ]; then rmdir "$LIB_DIR" 2>/dev/null || warn "kept $LIB_DIR: it holds other files"; fi
  say "removed. Your settings and data are still in $CONFIG_HOME/bloodtype and $DATA_HOME/bloodtype"
}

build() {
  local compiler=${BLOODTYPE_COMPILER:-blood} cc=${BLOOD_CC:-clang-19}
  if [ "$DRY" = 0 ]; then
    have "$compiler" || die "no $BINARY, and no Blood compiler (\`$compiler\`) to build it: docs/linux.md says how to install it, or pass --binary"
    have "$cc" || die "no $BINARY, and no C compiler \`$cc\` to build it: install Clang 19 or set BLOOD_CC. On Bazzite, build in a Distrobox (docs/linux.md)"
    have git || die "building needs git"
  fi
  run "$ROOT/scripts/deps.sh"
  run mkdir -p "$ROOT/build"
  (cd "$ROOT" && run env BLOOD_CC="$cc" "$compiler" build bloodtype.main --release -o "$BINARY")
}

copy_resources() {
  ours || die "$RESOURCES_DIR has files this script didn't put there; choose another --resources-dir"
  if [ "$DRY" = 1 ]; then echo "would copy: $ROOT/resources -> $RESOURCES_DIR"; return; fi
  rm -rf "$RESOURCES_DIR.new"
  mkdir -p "$RESOURCES_DIR.new"
  # -L: the plugins and docs among them are links into the checkout.
  cp -RL "$ROOT/resources/." "$RESOURCES_DIR.new/"
  rm -rf "$RESOURCES_DIR.new/raycast/"{test,fixtures} "$RESOURCES_DIR.new/browser-extension/test"
  cp "$ROOT/LICENSE" "$RESOURCES_DIR.new/LICENSE"
  : >"$RESOURCES_DIR.new/$MARK"
  rm -rf "$RESOURCES_DIR"
  mv "$RESOURCES_DIR.new" "$RESOURCES_DIR"
}

start_at_login() {
  local update=0
  if [ "$LOGIN" = unit ] && ! have systemctl; then
    say "no systemctl here: using an autostart entry"
    LOGIN=autostart
  fi
  # One way at a time.
  if [ "$LOGIN" != unit ] && [ -e "$UNIT" ]; then
    if user_systemd; then try systemctl --user disable bloodtype.service; fi
    remove "$UNIT"
    if user_systemd; then try systemctl --user daemon-reload; fi
  fi
  if [ "$LOGIN" != autostart ] && our_autostart; then remove "$AUTOSTART"; fi

  case "$LOGIN" in
    unit)
      if [ -e "$UNIT" ]; then update=1; fi
      fill 644 bloodtype.service "$UNIT"
      if [ -e "$AUTOSTART" ]; then
        warn "$AUTOSTART starts another Blood Type at login; remove it"
      fi
      if [ "$DRY" = 1 ] || user_systemd; then
        try systemctl --user daemon-reload
        # Launch at Login in Settings disables the unit: an update leaves that choice alone.
        if [ "$update" = 1 ] && ! systemctl --user is-enabled --quiet bloodtype.service 2>/dev/null; then
          say "starting at login is off, and stays off. To turn it on: systemctl --user enable bloodtype.service"
        else
          try systemctl --user enable bloodtype.service
        fi
      else
        warn "can't reach your systemd session (are you in a container?). On the host, run: systemctl --user daemon-reload && systemctl --user enable --now bloodtype.service"
      fi ;;
    autostart) fill 644 bloodtype.desktop "$AUTOSTART" ;;
  esac
}

start_now() {
  [ "$START" = 1 ] || return 0
  if [ "$LOGIN" = unit ] && { [ "$DRY" = 1 ] || user_systemd; }; then
    if [ "$DRY" = 1 ] || systemctl --user is-active --quiet graphical-session.target; then
      try systemctl --user restart bloodtype.service
    else
      say "no desktop session is running: Blood Type starts at your next login"
    fi
  else
    say "start it from the applications menu, or with $COMMAND"
  fi
}

install() {
  local missing
  BINARY=${BINARY:-$ROOT/build/bloodtype}
  case "$BINARY" in /*) ;; *) BINARY=$PWD/$BINARY ;; esac
  ours || die "$RESOURCES_DIR has files this script didn't put there; choose another --resources-dir"
  if [ "$BUILD" = 1 ] || [ ! -e "$BINARY" ]; then build; fi
  [ "$DRY" = 1 ] || { [ -f "$BINARY" ] && [ -x "$BINARY" ]; } || die "$BINARY is not a program"

  quit_running
  put 755 "$BINARY" "$LIB_DIR/bloodtype"
  if [ -e "$(dirname "$BINARY")/libwgpu_native.so" ]; then
    put 755 "$(dirname "$BINARY")/libwgpu_native.so" "$LIB_DIR/libwgpu_native.so"
  fi
  put 644 "$ROOT/icon/icon-1024.png" "$LIB_DIR/icon.png"
  copy_resources
  fill 755 bloodtype.sh "$COMMAND"
  if [ "$DESKTOP" = 1 ]; then
    remove_old_entry
    fill 644 bloodtype.desktop "$MENU_ENTRY"
    refresh_menu
  fi
  if [ "$DRY" = 0 ] && have ldd; then
    missing=$(LD_LIBRARY_PATH=$LIB_DIR ldd "$LIB_DIR/bloodtype" 2>/dev/null | sed -n 's/^[[:space:]]*\([^ ]*\) => not found.*/\1/p' | sort -u | tr '\n' ' ')
    [ -z "$missing" ] || warn "libraries the program needs and this system lacks: $missing(docs/linux.md, Troubleshooting)"
  fi
  start_at_login
  start_now
  if [ "$DRY" = 1 ]; then say "dry run: nothing was changed"; return; fi
  say "installed $COMMAND"
  case ":$PATH:" in *":$BIN_DIR:"*) ;; *) warn "$BIN_DIR isn't on your PATH; add it to use \`bloodtype\` from a shell" ;; esac
}

"$MODE"
