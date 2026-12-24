# Blood Type on Linux and Bazzite

Blood Type runs natively on Wayland. The target is [Bazzite](https://bazzite.gg) with KDE Plasma; other distributions and X11 sessions use the same program.

> [!IMPORTANT]
> The Wayland code (hotkeys, typing, windows, system actions) and the installer were written on a Mac. It builds, passes its tests, draws its window to a file and installs on Ubuntu 24.04 in a container, which has no Plasma and no systemd session. **None of it has run on Bazzite, or on any Plasma or GNOME Wayland session yet.** What follows describes what the code does; the [checklist](#to-try-on-bazzite) lists what someone has to see work.

## Desktops

| Session | What to expect |
| --- | --- |
| KDE Plasma, Wayland (Bazzite's default) | The one this is written for. Every feature below has a way to work. |
| GNOME, Wayland (Bazzite's GNOME images) | The launcher, clipboard, dark mode, hidden files, volume and power. No global hotkeys, no bringing apps forward, no Show Desktop, no turning displays off. Pasting needs `ydotool` or `dotool`. |
| wlroots compositors (Sway and others) | As GNOME, except that pasting works through `wtype`. Dark mode sets GNOME's preference; there is no hidden files switch. |
| X11 | As before, through `xdotool`, `xclip`, `xset` and the X server's own key grabs. |
| Steam Game Mode | Not supported: see [below](#game-mode-and-steam-deck). |

Blood Type takes a session for Wayland when `WAYLAND_DISPLAY` is set, and for X11 otherwise. It knows Plasma and GNOME by `XDG_CURRENT_DESKTOP`.

Not on Linux yet, whatever the desktop: the Hyper Key, text expansion, a list of running apps, ejecting every disk, and Open Camera.

## What it needs

Blood Type calls small programs for what a Wayland app may not do by itself. A missing one only turns off its own feature. `scripts/install-linux.sh --status` lists which are on your `PATH`.

| Feature | Programs on Wayland | Notes |
| --- | --- | --- |
| Global hotkeys | `gdbus` (glib2), and Plasma's KGlobalAccel | Plasma only. A chord another app holds is refused. |
| The app in front, bringing it forward | [`kdotool`](https://github.com/jinliu/kdotool) | Plasma only. Fedora packages it from 43 on. Bazzite's package list doesn't name it. |
| Pasting into apps | the first that works of `wtype`, `kwin-input`, `ydotool`, `dotool` | See [Pasting on Plasma](#pasting-on-plasma). Terminals get Ctrl+Shift+V, where `kdotool` (or `xdotool` on X11) can say which app is in front. |
| Pressing Backspace and arrows | the first that works of `wtype`, `kwin-input`, `ydotool`, `dotool` | |
| Clipboard | `wl-copy`, `wl-paste` (wl-clipboard) | Clipboard history looks at the clipboard at intervals. |
| Turn displays off | `kscreen-doctor` | |
| Dark mode | `plasma-apply-colorscheme` on Plasma, `gsettings` elsewhere | Plasma: swaps `Light` and `Dark` in the scheme's name, or uses Breeze. |
| Hidden files | `kreadconfig6` and `kwriteconfig6` on Plasma, `gsettings` on GNOME | Plasma: file dialogs only. Dolphin has its own setting (Ctrl+H), which Blood Type leaves alone. |
| Show Desktop | `gdbus`, and KWin's own shortcut | Plasma only. |
| Lock, sleep, restart, shut down, log out | `loginctl`, `systemctl` | |
| Screen saver | `xdg-screensaver` | |
| Trash | `gio` | |
| Volume | `wpctl` (WirePlumber) | |
| File search | `plocate` or `locate` | As fresh as its last `updatedb`. |
| Choosing files | `zenity` or `kdialog` | |
| Saved secrets | `secret-tool` (libsecret), and a wallet that answers it | |
| Notifications | `notify-send` | |

On X11, `xdotool` (typing, windows), `xclip` (clipboard) and `xset` (displays) take the place of the Wayland tools.

## Pasting on Plasma

KWin doesn't speak the protocol `wtype` uses, so on Plasma one of these has to do it.

**`kwin-input`** ([SamuelCGilbert/kwin-input](https://github.com/SamuelCGilbert/kwin-input)) needs neither root nor `/dev/uinput`.

- Chords such as Ctrl+V need **KWin 6.6.6 or newer**; before that KWin drops the Ctrl and types a plain `v`. Check with `kwin_wayland --version`. Blood Type uses `kwin-input` only on 6.6.6+ and falls through to `ydotool` or `dotool` on older KWin.
- KWin only trusts a program named in a desktop entry with the right keys. Its `make install` writes `~/.local/share/applications/kwin-input.desktop`. **Log out and in again** afterwards.
- `make install` puts the program in `~/.local/opt/kwin-input/bin`. Link it to where Blood Type looks: `ln -s ~/.local/opt/kwin-input/bin/kwin-input ~/.local/bin/`.
- That trust has no prompt: any program you run can then use `kwin-input` to type for you and see your screen.

**`ydotool`** is part of Bazzite's package list. It types through the kernel, so it works in every session, but its daemon `ydotoold` must run and you must be allowed to use its socket.

Fedora's package has a system service, `ydotool.service` (`systemctl list-unit-files 'ydotool*'` shows yours). It runs as root, which gives it `/dev/uinput`, and by default only root can use its socket. Hand the socket to yourself:

```sh
sudo mkdir -p /etc/systemd/system/ydotool.service.d
sudo tee /etc/systemd/system/ydotool.service.d/socket.conf >/dev/null <<CONF
[Service]
ExecStart=
ExecStart=/usr/bin/ydotoold --socket-path=/tmp/.ydotool_socket --socket-own=$(id -u):$(id -g)
CONF
sudo systemctl daemon-reload
sudo systemctl enable ydotool.service
sudo systemctl restart ydotool.service
```

`ydotool` looks in `$XDG_RUNTIME_DIR` first, so tell Blood Type where the socket is:

```sh
mkdir -p ~/.config/systemd/user/bloodtype.service.d
printf '[Service]\nEnvironment=YDOTOOL_SOCKET=/tmp/.ydotool_socket\n' > ~/.config/systemd/user/bloodtype.service.d/ydotool.conf
systemctl --user daemon-reload && systemctl --user restart bloodtype
```

Any program you run can then type for you. `ydotool` presses the key where V is on a US keyboard, so with a layout that has V elsewhere (Dvorak) it presses the wrong one.

## Install

There is no package yet: build it, then run the installer.

### On Bazzite

Bazzite's `/usr` is read-only and has no compilers or headers. Build in a [Distrobox](https://docs.bazzite.gg/Installing_and_Managing_Software/), which shares your home folder, and install on the host. Use the Fedora release Bazzite is built on, so the program finds the same libraries on the host.

```sh
distrobox create --name bloodtype-build --image registry.fedoraproject.org/fedora-toolbox:$(rpm -E %fedora)
distrobox enter bloodtype-build
```

In the box:

```sh
sudo dnf install git curl patch unzip clang19 mesa-vulkan-drivers wayland-devel libxkbcommon-devel \
  libxcb-devel harfbuzz-devel freetype-devel fontconfig-devel

# wgpu-native v29, which draws the window (aarch64 has its own file)
curl -fsSLO https://github.com/gfx-rs/wgpu-native/releases/download/v29.0.1.1/wgpu-linux-x86_64-release.zip
sudo unzip wgpu-linux-x86_64-release.zip 'include/*' 'lib/*' -d /usr/local

# Blood, once
curl -fsSLO https://github.com/anomalyco/blood/raw/HEAD/tools/install/install.sh
sh install.sh --version 0.0.19
export PATH="$HOME/.blood/bin:$PATH"

# Blood Type, from a clone of this repository
export BLOOD_CC=clang-19
scripts/deps.sh
mkdir -p build
blood build bloodtype.main --release -o build/bloodtype
cp /usr/local/lib/libwgpu_native.so build/
build/bloodtype --resources resources --snap /tmp/bloodtype.png --scene open
exit
```

Look at `/tmp/bloodtype.png` before you go on. Without one of the header packages the build still succeeds, but the program can't open a window or draw.

Then on the host, in the same folder:

```sh
scripts/install-linux.sh --dry-run   # says what it would do
scripts/install-linux.sh
```

The package list comes from the headers the code includes. It hasn't been tried on a fresh box.

### On other distributions

Install the same packages under your distribution's names, build as above without the box, and run `scripts/install-linux.sh`. With no `build/bloodtype` it builds one itself, using `BLOOD_CC` (`clang-19` when unset).

### What the installer does

It writes only to your home folder, never to `/usr`, and refuses to run as root.

| Path | What |
| --- | --- |
| `~/.local/bin/bloodtype` | The command: a script that starts the program with its resources |
| `~/.local/lib/bloodtype/` | The program, `libwgpu_native.so` if it was beside the build, the icon, `resources/` |
| `~/.local/share/applications/bloodtype.desktop` | The menu entry |
| `~/.config/systemd/user/bloodtype.service` | Starts it with your desktop session, and again if it crashes |

`XDG_DATA_HOME` and `XDG_CONFIG_HOME` move the last two. `--help` lists the options: `--prefix`, `--bin-dir`, `--resources-dir`, `--binary`, `--build`, `--autostart`, `--no-unit`, `--no-desktop`, `--no-start`.

- **Update:** `git pull`, build in the box again, and run the installer again.
- **Remove:** `scripts/install-linux.sh --uninstall`, with the same folder options. Your settings (`~/.config/bloodtype`) and data (`~/.local/share/bloodtype`) stay.

### Starting at login

The service does this. Launch at Login in Settings turns it on and off (`systemctl --user enable` and `disable`), from the next login, and running the installer again keeps your choice. With `--no-unit`, the switch writes a standard autostart entry instead, which runs the installed wrapper (or finds the resources beside the program). Running the installer again removes such an entry. If you want an autostart entry and no service, install with `--autostart`.

```sh
systemctl --user status bloodtype
journalctl --user -u bloodtype -e
```

### With `ujust` or `just`

[`packaging/linux/ujust/bloodtype.just`](../packaging/linux/ujust/bloodtype.just) wraps the installer: `install-bloodtype`, `uninstall-bloodtype`, `status-bloodtype`. Each passes its options on.

```sh
just --justfile packaging/linux/ujust/bloodtype.just install-bloodtype --dry-run
```

To have them in every folder, import the file by its full path in your own `~/.config/just/justfile` and run `just -g install-bloodtype`:

```just
import '/path/to/bloodtype/packaging/linux/ujust/bloodtype.just'
```

`ujust` itself reads recipes from the image, in the read-only `/usr/share/ublue-os/just`. Adding to it is for people who build their own image: import the file from the image's `60-custom.just`, and ship the checkout with it, for the recipes run `scripts/install-linux.sh` beside them.

## Homebrew, Flatpak and Distrobox

- **`/usr` is read-only** on Bazzite. Put programs in `~/.local/bin` or install them with Homebrew. Layering with `rpm-ostree install` works for what has to be on the host, such as `kdotool`, but it slows updates and Bazzite advises against it in general.
- **Homebrew** lives in `/home/linuxbrew/.linuxbrew`. The service has `/home/linuxbrew/.linuxbrew/bin` at the end of its `PATH`, so helpers from `brew install wl-clipboard` are found and the system's own programs win. Started from a terminal or the menu, Blood Type has that session's `PATH` instead.
- **Flatpak apps** appear in the launcher like any other, from the menu entries Flatpak exports.
- **Blood Type as a Flatpak** isn't offered. A sandbox hides the host's programs, and nearly every feature above is one. It would need the session bus for KGlobalAccel and KWin, and leave to run host commands (`org.freedesktop.Flatpak`), which amounts to no sandbox.
- **In a Distrobox** Blood Type can draw its window and reach the session bus, but it finds only the box's programs and menu entries, and `systemctl` and `loginctl` may not reach the host. Build there; run on the host.

## Game Mode and Steam Deck

Bazzite's Deck and HTPC images can start in Steam's Game Mode. That session is gamescope, not Plasma: it has no KWin and no KGlobalAccel, so hotkeys, window switching and Show Desktop have nothing to talk to, and gamescope decides which window is seen. Don't expect the launcher to work there.

Switch to **Desktop Mode**, which is Plasma on Wayland, and everything above applies. A Deck has no physical keyboard: use one, or have Steam Input send Ctrl+Shift+Space. `echo $XDG_SESSION_TYPE $XDG_CURRENT_DESKTOP` in a terminal says where you are.

In a virtual machine, turn on 3D acceleration or install a software Vulkan driver (`mesa-vulkan-drivers`): the window needs Vulkan.

## Troubleshooting

**The hotkey does nothing.** On Linux the default is Ctrl+Shift+Space, because Plasma gives Alt+Space to KRunner and GNOME gives it to the window menu. Pick another, or free it in System Settings → Shortcuts:

```sh
bloodtype hotkeys                                # what is bound, and what was refused
bloodtype hotkeys bind launcher.summon ctrl+alt+space
```

**No global hotkeys on GNOME or wlroots.** They have no KGlobalAccel. Bind a key to `bloodtype toggle` in the desktop's own keyboard settings; give the command's full path, `~/.local/bin/bloodtype` written out.

**"Global shortcuts on Wayland need `gdbus`".** Install glib2's tools; Bazzite should have them. **"…need KDE Plasma's KGlobalAccel"** means nothing answered on the session bus:

```sh
gdbus introspect --session --dest org.kde.kglobalaccel --object-path /kglobalaccel | head
```

**"Pasting into apps on Wayland needs…"** None of the tools worked. Try each by hand, with a text field in front:

```sh
sleep 3; kwin-input key ctrl+v
sleep 3; YDOTOOL_SOCKET=/tmp/.ydotool_socket ydotool key 29:1 47:1 47:0 29:0
```

- `kwin-input` fails: log out and in after installing it. If you installed both its package and `make install`, delete the desktop entry of the one you don't use, for KWin trusts only one path.
- It types `v`: your KWin is older than 6.6.6. Blood Type checks the KWin version and skips `kwin-input` there; use `ydotool` or update KWin. If the manual command above types `v`, the command itself needs a newer KWin.
- `ydotool` can't connect: `systemctl status ydotool` and `ls -l /tmp/.ydotool_socket`, which should be yours.
- `ydotoold` can't open `/dev/uinput`: `sudo modprobe uinput`, and check that it runs as root.

**It behaves as on X11 in a Wayland session**, asking for `xdotool` or `xclip`. The service started without `WAYLAND_DISPLAY`:

```sh
systemctl --user show-environment | grep -E 'WAYLAND_DISPLAY|XDG_CURRENT_DESKTOP|DISPLAY'
systemctl --user import-environment WAYLAND_DISPLAY DISPLAY XDG_CURRENT_DESKTOP XDG_SESSION_TYPE
systemctl --user restart bloodtype
```

Desktops do this at login; if it's needed every time, use `--autostart` instead of the service.

**A helper works in a terminal but not in Blood Type.** The service has its own `PATH`. Link the program into `~/.local/bin`, or add an `Environment=` line with `systemctl --user edit bloodtype`.

**The window has no text or icons, or doesn't open.** Start it as `bloodtype`, not `~/.local/lib/bloodtype/bloodtype`. If the installer named missing libraries, build in a box of the host's own Fedora release, and copy `libwgpu_native.so` beside the build. `vulkaninfo --summary` says whether there is a Vulkan driver.

## To try on Bazzite

Strike a line off once someone has seen it work, and say on which image, Plasma and KWin version.

Build and install:

- The Distrobox build, with that package list, gives a program that draws the `--snap` picture.
- `scripts/install-linux.sh` on the host names no missing libraries, and `bloodtype status` answers.
- `systemd-analyze --user verify ~/.config/systemd/user/bloodtype.service` and `desktop-file-validate ~/.local/share/applications/bloodtype.desktop` have no complaints.
- After logging in again it runs. After `bloodtype quit` it stays quit; after `pkill -SEGV -f lib/bloodtype/bloodtype` it comes back.
- Stopping the service leaves apps opened from the launcher running, and the clipboard keeps its content.
- Installing again over a running one works; `--uninstall` leaves only settings and data.
- With the service, Launch at Login in Settings shows on, turning it off makes `systemctl --user is-enabled bloodtype` say `disabled` while Blood Type keeps running, and no autostart entry appears.
- With `--no-unit`, Launch at Login in Settings writes an autostart entry that starts the installed wrapper, and the switch reads it back.

Plasma on Wayland:

- The summon hotkey works from a Wayland app, an XWayland app and a full-screen game.
- A new chord works at once and the old one is free again. A chord in use is refused with a reason.
- Pasting from clipboard history lands in the app you came from: with `kwin-input` alone, then with `ydotool` alone.
- Copying text, a picture and files; a password copied from KeePassXC stays out of the history.
- `bloodtype actions plugin:system.` lists the system actions. Run each: displays off, dark mode both ways, hidden files, Show Desktop, lock, sleep, trash, volume.
- Log out with Blood Type started by the service: it asks logind to terminate the caller's session (`loginctl terminate-session auto`).

Elsewhere:

- GNOME on Wayland: it opens, what the table promises works, and the rest says why it doesn't.
- An X11 session: hotkeys, pasting and window switching as before.
- A Deck image: Desktop Mode works, and going to Game Mode and back leaves one running Blood Type.
