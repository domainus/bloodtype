#!/bin/sh
# Finds and installs the programs Blood Type calls on Linux, for init.js beside it.
#
#   tools.sh status         one line each: name, `yes` or `no`, how it would be installed; then `index`
#                           and when it was last made (seconds since 1970), if Blood Type keeps one
#   tools.sh install NAME…  installs them
#   tools.sh index          makes the index of file names anew
#
# How: `home` takes Fedora's own signed package and unpacks its programs into ~/.local/bin, for systems
# whose /usr is an image (Bazzite): no password, no restart. `brew` is Homebrew. The rest are the
# system's package manager, which asks for a password through the desktop (pkexec).
set -eu

PATH="$PATH:$HOME/.local/bin"
BIN=$HOME/.local/bin
INDEX=${XDG_DATA_HOME:-$HOME/.local/share}/bloodtype/files.db
TOOLS="kdotool plocate wl-clipboard tesseract zbar"

have() { command -v "$1" >/dev/null 2>&1; }
die() { echo "$*" >&2; exit 1; }

brew_program() {
  for b in brew /home/linuxbrew/.linuxbrew/bin/brew; do if have "$b"; then echo "$b"; return; fi; done
}

manager() {
  if [ -e /run/ostree-booted ]; then
    if have dnf && have rpmkeys && have rpm2cpio && have cpio; then echo home; else echo none; fi
  elif have dnf; then echo dnf
  elif have apt-get; then echo apt
  elif have pacman; then echo pacman
  else echo none; fi
}

# How NAME gets here, or `none`.
way() {
  m=$(manager)
  case "$m:$1" in
    # These need libraries of their own, which a home folder is no place for.
    home:tesseract|home:zbar|none:tesseract|none:zbar) if [ -n "$(brew_program)" ]; then echo brew; else echo none; fi ;;
    apt:kdotool|pacman:kdotool) echo none ;;
    *) echo "$m" ;;
  esac
}

program() { case "$1" in wl-clipboard) echo wl-copy ;; zbar) echo zbarimg ;; *) echo "$1" ;; esac; }

package() {
  case "$(manager):$1" in
    apt:tesseract) echo tesseract-ocr ;;
    apt:zbar) echo zbar-tools ;;
    pacman:tesseract) echo tesseract tesseract-data-eng ;;
    *) echo "$1" ;;
  esac
}

status() {
  for t in $TOOLS; do
    if have "$(program "$t")"; then found=yes; else found=no; fi
    printf '%s\t%s\t%s\n' "$t" "$found" "$(way "$t")"
  done
  if [ -e "$INDEX" ]; then printf 'index\t%s\n' "$(stat -c %Y "$INDEX")"; fi
}

install_home() {
  dir=$(mktemp -d)
  trap 'rm -r -- "$dir"' EXIT
  cd "$dir"
  dnf -q download --repo=fedora,updates --arch "$(uname -m)" "$@" </dev/null >&2 || die "Fedora's packages couldn't be downloaded"
  # Downloading alone checks no signature.
  rpmkeys --checksig ./*.rpm >&2 || die "A package isn't signed by Fedora, so nothing was installed"
  for r in ./*.rpm; do rpm2cpio "$r" | cpio -idm --quiet; done
  mkdir -p "$BIN"
  # Only what Blood Type calls: a package brings others.
  for p in kdotool plocate updatedb wl-copy wl-paste; do
    [ -f "usr/bin/$p" ] || continue
    if ldd "usr/bin/$p" 2>/dev/null | grep -q 'not found'; then die "$p needs a library this system lacks"; fi
    install -m 755 "usr/bin/$p" "$BIN/"
  done
  cd /
}

index() {
  have updatedb || die "updatedb isn't installed"
  mkdir -p "$(dirname "$INDEX")"
  # Never through a cloud or network drive: reading one takes minutes and downloads things.
  remote=$(awk '$3 ~ /^(fuse|nfs|cifs|smb|9p|ceph|afs|autofs)/ { print $3 }' /proc/self/mounts | sort -u | tr '\n' ' ')
  # Bind mounts count: the home folder is one on image-based systems.
  set -- -l 0 -o "$INDEX" -U "$HOME" --prune-bind-mounts no -n ".git node_modules .cache" -f "$remote"
  if have ionice; then nice -n 19 ionice -c 3 updatedb "$@"; else nice -n 19 updatedb "$@"; fi
}

install_all() {
  home='' brew='' system=''
  for t in "$@"; do
    case " $TOOLS " in *" $t "*) ;; *) die "unknown tool $t" ;; esac
    case "$(way "$t")" in
      home) home="$home $t" ;;
      brew) brew="$brew $t" ;;
      none) die "This system has no package of $t that Blood Type knows of" ;;
      *) system="$system $(package "$t")" ;;
    esac
  done
  # Names from the list above, so splitting them is safe.
  # shellcheck disable=SC2086
  if [ -n "$home" ]; then (install_home $home); fi
  # shellcheck disable=SC2086
  if [ -n "$brew" ]; then "$(brew_program)" install $brew >&2; fi
  if [ -n "$system" ]; then
    have pkexec || die "Installing needs pkexec (polkit)"
    case "$(manager)" in
      dnf) add="dnf install -y$system" ;;
      apt) add="apt-get update && apt-get install -y$system" ;;
      *) add="pacman -S --needed --noconfirm$system" ;;
    esac
    # The package brings a daily index of its own; the first is made now.
    case "$system" in *plocate*) add="$add && updatedb" ;; esac
    pkexec /bin/sh -c "$add" >&2
  fi
  case "$home " in *" plocate "*) index ;; esac
}

case "${1-}" in
  status) status ;;
  install) shift; install_all "$@" ;;
  index) index ;;
  *) die "usage: tools.sh status | install NAME... | index" ;;
esac
