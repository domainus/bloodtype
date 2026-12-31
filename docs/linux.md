# Blood Type on Linux and Bazzite

Blood Type runs natively on Wayland. The target is [Bazzite](https://bazzite.gg) with KDE Plasma; other distributions and X11 sessions use the same program.

> [!NOTE]
> **What has been seen to work, in December 2026.** On a Bazzite PC (Fedora 45, Plasma on Wayland, KWin 6.8.4): the build, the installer and its service, hotkeys, and pasting with `ydotool`. On GNOME Shell in a container (Fedora 43): hotkeys through the desktop portal, summoning and typing. X11 has only been built and tested without a desktop since the Wayland work. The [checklist](#still-to-try) lists what nobody has seen yet.

## Desktops

| Session | What to expect |
| --- | --- |
| KDE Plasma, Wayland (Bazzite's default) | The one this is written for. Every feature below has a way to work. |
| GNOME, Wayland (Bazzite's GNOME images) | The launcher, global hotkeys once you agree to them, copying, dark mode, hidden files, volume and power. Clipboard history goes through XWayland, for GNOME lets no app watch the clipboard. No bringing apps forward, no Show Desktop, no turning displays off. Pasting needs `ydotool` or `dotool`. |
| wlroots compositors (Sway and others) | As GNOME, except that pasting works through `wtype`, clipboard history needs no XWayland, and global hotkeys need a portal that offers them (Hyprland's does, `xdg-desktop-portal-wlr` doesn't). Dark mode sets GNOME's preference; there is no hidden files switch. |
| X11 | As before, through `xdotool`, `xclip`, `xset` and the X server's own key grabs. |
| Steam Game Mode | Not supported: see [below](#game-mode-and-steam-deck). |

Blood Type takes a session for Wayland when `WAYLAND_DISPLAY` is set, and for X11 otherwise. It knows Plasma and GNOME by `XDG_CURRENT_DESKTOP`.

The launcher shows in the middle of a display: a Wayland app can choose the display, not the place on it. On Plasma it asks KWin which one each time it opens, so Settings → General → Open on display works as on the Mac, "Main display" being the one with priority 1 in System Settings. On other Wayland desktops the compositor chooses. A display that is unplugged or sleeps takes the launcher's window with it, and the next summon makes another. `scripts/test-displays.sh` tries all of that in a KWin of its own that draws to no screen.

Background tasks hear the computer sleep and wake, the screen lock and unlock (from logind), the power and the battery (UPower), and the network (NetworkManager), on every desktop that has those services. Apps opening, closing and coming to the front are reported on Plasma only, by a small script Blood Type keeps in KWin while a task needs it. A task on `sleep` has very little time: Blood Type doesn't hold the computer awake for it, so its work may end only after waking.

Not on Linux yet, whatever the desktop: the Hyper Key, text expansion, a list of running apps, ejecting every disk, Open Camera, Toggle Stage Manager, Dismiss Notifications and Auto Quit.

## Liquid Glass

Where the desktop blurs what is behind a window, the launcher and floating notes are glass: the desktop's blur, with the theme's tint and an edge of light that Blood Type draws. The desktop has to offer the Wayland protocol `ext-background-effect-v1`. KWin 6.8.4 does, with its Blur effect on (System Settings → Window Management → Desktop Effects). Everywhere else, GNOME and X11 included, the windows are solid. If you turn the Blur effect on or off, the launcher follows the next time it opens. Settings and the chat window are solid on Linux.

This is not all that macOS does. Its glass also bends the picture at the edges, and a Wayland app never gets to see what is behind it, so only the compositor can do that. The KWin effect [Glass](https://github.com/4v3ngR/kwin-effects-glass) does, and Blood Type works with it as it is: in December 2026 it was tried on a virtual screen with KWin 6.8.4, in place of the Blur effect. It is somebody else's work and optional. It draws the blur of every window, not only Blood Type's, and its refraction is off until you set a strength. A [Fedora package](https://copr.fedorainfracloud.org/coprs/ama1470/kwin-effects-glass/) is built anew for each KWin; until it is, the effect may stop working after an update. On Bazzite don't layer that package: it asks for KDE's development packages, which can hold up the system's updates. KWin also takes the package's `glass.so` from a folder of yours, as `kwin/effects/plugins/glass.so` under what `QT_PLUGIN_PATH` names in a drop-in for `plasma-kwin_wayland.service`.

Settings → Appearance → Liquid Glass, or `bloodtype theme glass system|clear|off`, makes it clearer or turns it off.

## What it needs

Blood Type calls small programs for what a Wayland app may not do by itself. A missing one only turns off its own feature. `scripts/install-linux.sh --status` lists which are on your `PATH`.

**Set Up Linux Tools**, a command in Blood Type, installs `kdotool`, `wl-clipboard`, `tesseract` and `zbar` for you. How depends on the system:

- **Bazzite and other Fedora Atomic images:** the first two come from Fedora's own packages. Their signatures are checked, and their programs go into `~/.local/bin`: no password, no layering, no restart. The other two come from Homebrew.
- **Fedora, Debian and Ubuntu, Arch:** the system's package manager, which asks for your password. Debian and Arch don't package `kdotool`.

To remove `kdotool` there, delete it from `~/.local/bin`. File search no longer uses `plocate`: if an earlier version installed it, `plocate` and `updatedb` in `~/.local/bin` and `~/.local/share/bloodtype/files.db` can go too.

| Feature | Programs on Wayland | Notes |
| --- | --- | --- |
| Global hotkeys | none: Plasma's KGlobalAccel, elsewhere the desktop portal | On Plasma a chord another app holds is refused. Elsewhere the desktop asks you first: see [below](#hotkeys-outside-plasma). |
| The app in front, bringing it forward | [`kdotool`](https://github.com/jinliu/kdotool) | Plasma only. Set Up Linux Tools installs it, on Fedora (43 on) and Bazzite. |
| Pasting into apps | the first that works of `wtype`, `kwin-input`, `ydotool`, `dotool` | See [Pasting on Plasma](#pasting-on-plasma). Terminals get Ctrl+Shift+V, where `kdotool` (or `xdotool` on X11) can say which app is in front. |
| Pressing Backspace and arrows | the first that works of `wtype`, `kwin-input`, `ydotool`, `dotool` | |
| Clipboard | `wl-copy` (wl-clipboard) to copy; `wl-paste` only where the compositor lets no app read the clipboard | Blood Type reads and watches the clipboard itself where it can, as on Plasma. |
| Turn displays off | `kscreen-doctor` | |
| Dark mode | `plasma-apply-colorscheme` on Plasma, `gsettings` elsewhere | Plasma: swaps `Light` and `Dark` in the scheme's name, or uses Breeze. |
| Hidden files | `kreadconfig6` and `kwriteconfig6` on Plasma, `gsettings` on GNOME | Plasma: file dialogs only. Dolphin has its own setting (Ctrl+H), which Blood Type leaves alone. |
| Show Desktop | `gdbus`, and KWin's own shortcut | Plasma only. |
| Lock, sleep, restart, shut down, log out | `loginctl`, `systemctl` | |
| Screen saver | `xdg-screensaver` | |
| Caffeinate | `systemd-inhibit`, on GNOME `gnome-session-inhibit` too | While it is on, a laptop stays awake with its lid closed, and Sleep is refused. |
| Trash | `gio` | |
| Volume, muting the microphone | `wpctl` (WirePlumber) | |
| Choosing the speaker and microphone | `pactl` (pulseaudio-utils) | It speaks to PipeWire too. |
| Wi-Fi on and off | `nmcli` (NetworkManager) | |
| Night Light | `gdbus` and KWin's own shortcut on Plasma, `gsettings` on GNOME | |
| Open in Terminal | the first of `xdg-terminal-exec`, Konsole, Ptyxis, GNOME Terminal, kitty, Alacritty, foot, WezTerm, xterm | Another one can be named in Settings → Extensions → Files. |
| File search | none | An index of its own, in `~/.local/share/bloodtype/file-index`, without network and cloud drives. |
| Searching inside files | none; `pdftotext` (Poppler) for PDFs | |
| Finding files by what they are about | none; `pdftotext` (Poppler) for what PDFs say | Without it a PDF is found by its name. |
| Switch Windows, running apps | none on Plasma; `xdotool` on X11 | Other Wayland desktops don't let an app list windows, and the command says so. |
| The app a copy came from | `kdotool` or `xdotool` | Clipboard History's Disabled Applications needs it. |
| Text in pictures | `tesseract` | Without it, pictures are read once it is installed. |
| QR codes in pictures | `zbarimg` (zbar) | Without it, Copy Text from QR Code says what to install. |
| Play, pause, next, previous | `gdbus`, and a player that speaks MPRIS | |
| Bluetooth | `bluetoothctl` | |
| Browser history, Firefox bookmarks | `sqlite3` | Open tabs are for macOS only. |
| Dictation | `pw-record` or `parecord`, and `whisper-cli` ([whisper.cpp](https://github.com/ggml-org/whisper.cpp)) | |
| Focus | `kdotool` or `xdotool` | It blocks apps, not websites. |
| Raycast extensions | [`bun`](https://bun.sh) | Parts made in Swift or for macOS alone don't run. |

| Choosing files | `zenity` or `kdialog` | |
| Saved secrets | `secret-tool` (libsecret), and a wallet that answers it | |
| Notifications | `notify-send` | |
| Moving windows, window layouts, Move to Next Desktop | none on Plasma | Plasma on Wayland only. Blood Type loads a small script into KWin for each move and takes it out again. Elsewhere the command says that it needs Plasma. |

Auto Quit and the grid overlay are for macOS only.

On X11, `xdotool` (typing, windows), `xclip` (clipboard) and `xset` (displays) take the place of the Wayland tools.

**Formatted text.** Clipboard History keeps HTML and RTF beside the text. To paste both, Blood Type offers them itself, through
the compositor's data-control protocol (Plasma, wlroots), from a small process of its own (`bloodtype --offer-clipboard`) that ends
with the next copy, as `wl-copy`'s does. On GNOME and on X11 only the plain text is pasted: `wl-copy` and `xclip` offer one form at a time.

## Hotkeys of modifiers alone

`bloodtype hotkeys bind` takes `double-alt`, `right-ctrl`, `both-shift` and `alt+cmd` (Alt and Super together). What works depends on the desktop, because a Wayland app hears no keys that aren't its own:

- **Plasma on Wayland:** several modifiers together, such as `alt+cmd`, through KGlobalAccel. KWin sets no time limit on the press. It has no double taps, and doesn't tell left from right. Bind these on the command line: the recorder in Settings can't hear them.
- **X11:** all of them, through XInput2. The recorder takes them too.
- **GNOME and other Wayland desktops:** none.

Where one can't work, Settings and `bloodtype hotkeys` say why. Blood Type never asks for root or for the `input` group.

In a hotkey, `cmd` is the Super key, as Settings shows it. It used to be registered as Ctrl, so a hotkey saved as `cmd+…` before now moves from Ctrl to Super; write `ctrl+…` for Ctrl.

## Hotkeys outside Plasma

GNOME, Hyprland and others hand out global shortcuts through the desktop portal (`org.freedesktop.portal.GlobalShortcuts`). The desktop shows the shortcuts Blood Type asks for, and you agree or change them there. On GNOME:

- **Add Keyboard Shortcuts** appears at the first start, and again when you bind a new chord. Choose **Add**. It doesn't come back at later starts.
- If you close it or choose Cancel, `bloodtype hotkeys` says the chords were refused. Start Blood Type again to be asked again.
- GNOME turns away an app it can't name, and it finds the name in the menu entry. So hotkeys need the installer's `app.bloodtype.BloodType.desktop`: don't use `--no-desktop` there.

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

## iCloud calendars and contacts

**Connect iCloud** in the launcher shows your iCloud calendars in My Schedule and your iCloud contacts in Search
Contacts, straight from Apple's servers. No Mac is needed.

1. Open **Connect iCloud** and press ↵ on the first step. Apple's page opens in your browser. Sign in, choose
   **App-Specific Passwords**, then **+**, and name it Blood Type. Your account needs two-factor authentication for this.
2. Copy the password, open **Connect iCloud** again and paste it, with the email address of your Apple Account. Apple
   refuses your own password here.

It then shows how many calendars and contacts it found. ↵ opens them.

- Both are only read. Nothing you do in Blood Type changes them.
- The password is saved in the system's keyring (this needs `secret-tool`) and sent to Apple's `icloud.com` servers only.
- Calendars are read again after 15 minutes, from 60 days ago to 400 days ahead. A copy stays in Blood Type's data folder,
  so that My Schedule opens at once and works offline. **Disconnect iCloud** (⌃X) deletes it.
- Contacts are read each time you open Search Contacts, and no copy is kept.
- If Apple stops taking the password, **Choose Calendars** says so beside the calendars.
- Calendars you only subscribe to on your Apple devices are not in iCloud's answer. Add their links to My Schedule instead.

## Calendar files

Linux has no calendar store that every app shares, so My Schedule also reads calendar files. In Settings → Extensions →
My Schedule, name folders with `.ics` files (vdirsyncer's work), single files, or links (`https:` or `webcal:`), with
commas between them. A change in a folder shows at once; a link is read again after 15 minutes. A private link is a
password to that calendar, and it is saved in Blood Type's settings as plain text. Nothing is written to a calendar.

Whether you accepted an invitation is known only where the calendar is named by your address, as Google's are.

"Show events in the system tray" needs a tray with StatusNotifierItem: Plasma has one; GNOME needs an extension. The
tray shows only an icon, with the event in its tooltip and its menu.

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
sh install.sh --version 0.0.22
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

This list was enough in a fresh Fedora 45 box. The release build takes about a minute on 16 threads.

### On other distributions

Install the same packages under your distribution's names, build as above without the box, and run `scripts/install-linux.sh`. With no `build/bloodtype` it builds one itself, using `BLOOD_CC` (`clang-19` when unset).

### What the installer does

It writes only to your home folder, never to `/usr`, and refuses to run as root.

| Path | What |
| --- | --- |
| `~/.local/bin/bloodtype` | The command: a script that starts the program with its resources |
| `~/.local/lib/bloodtype/` | The program, `libwgpu_native.so` if it was beside the build, the icon, `resources/` |
| `~/.local/share/applications/app.bloodtype.BloodType.desktop` | The menu entry, by whose name desktop portals know the app. Installing removes the `bloodtype.desktop` an older version wrote |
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

- **`/usr` is read-only** on Bazzite. Put programs in `~/.local/bin` or install them with Homebrew. Layering with `rpm-ostree install` works for what has to be on the host, but it slows updates and Bazzite advises against it in general.
- **Homebrew** lives in `/home/linuxbrew/.linuxbrew`. The service has `/home/linuxbrew/.linuxbrew/bin` at the end of its `PATH`, so helpers from `brew install wl-clipboard` are found and the system's own programs win. Started from a terminal or the menu, Blood Type has that session's `PATH` instead.
- **Flatpak apps** appear in the launcher like any other, from the menu entries Flatpak exports.
- **A browser from Flatpak** can't start Blood Type's host for [web pages](browser.md) until you let it run commands outside its sandbox. That page says how, and what it costs.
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

**No global hotkeys outside Plasma.** See [Hotkeys outside Plasma](#hotkeys-outside-plasma). `bloodtype hotkeys` gives the reason beside each chord. This says whether your desktop offers them at all:

```sh
gdbus introspect --session --dest org.freedesktop.portal.Desktop --object-path /org/freedesktop/portal/desktop | grep GlobalShortcuts
```

If it doesn't, bind a key to `bloodtype toggle` in the desktop's own keyboard settings; give the command's full path, `~/.local/bin/bloodtype` written out.

**No global hotkeys on Plasma.** Blood Type asks KGlobalAccel on the session bus, and registers again when that restarts. This says whether it answers:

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

## Seen to work

On Bazzite (Fedora 45, `45.20261221`, x86_64), Plasma on Wayland with KWin 6.8.4, December 2026. The refused and changed chords and the idle time were seen in a second KWin of its own on that PC, the rest on the desktop itself:

- The Distrobox build with that package list, its `--snap` picture, and every package's tests in the box.
- The installer names no missing libraries, and `bloodtype status` answers. The menu entry and the unit are valid. The service starts Blood Type, brings it back three seconds after a crash, and leaves it alone after `bloodtype quit`. Installing over a running one, and `--uninstall`.
- Stopping the service leaves an app opened from the launcher running.
- OpenCode's background service, when Quick AI starts it, runs in a systemd scope of its own (`systemctl --user list-units 'run-*.scope'`). Other OpenCode windows share it, so it stays when Blood Type stops or restarts.
- Claude Code, Codex and Antigravity run once for each question and are Blood Type's own: quitting, stopping the service or a crash in the middle of an answer ends them within a few seconds.
- The summon hotkey from a Wayland app and an XWayland app. A new chord works at once and the old one is free again; Alt+F4 is refused with a reason. Quitting gives the chords back to Plasma.
- Pasting lands in a Wayland app and an XWayland app, with `ydotool` alone.
- Hidden, it uses no measurable processor time (one tick of 10 ms or none in five seconds).
- A translated Raycast extension loads and shows its views.
- In a container with a Sway of its own that draws to no screen, December 27, 2026: Choose Sound Output and Input list the PC's devices, Duplicate, and the compact window. Sway keeps the window in the middle, so the bar moves up as it opens; on Plasma that is untried, as are Toggle Wi-Fi, Night Light and muting the microphone.
- Switch Windows, the media commands through MPRIS, volume and mute, dark mode both ways, Bluetooth off and on, and Dictation from a virtual microphone.

On the same PC in a KWin 6.8.4 of its own that draws to no screen, with real key and mouse events from `kwin-input`:

- Pasting from Clipboard History into KWrite with `kwin-input` alone.
- Emoji draw from the bundled Noto Emoji, whatever fonts the system has.
- Floating notes: drag, resize, close and open.
- The Raycast Store: search, a page, Install, and Hacker News with its numbered SVG icons and live stories, also with Bun 1.3 and with no keyring running.
- A Focus session: the form, the start, the time left, the end. Without `kdotool` it says that it can't block apps.
- Window commands on KWrite: halves, sixths, fourths, thirds, Center, Maximize, Restore, Move to Next and Previous Desktop, Minimize on This Display.
- Hotkeys with real keys: Super+K, and Alt and Super together. Alt+Super+X doesn't run the one for Alt+Super.
- Paste Sequentially by hotkey into KWrite, three copies, newest first.
- A daily note: Ctrl+B, Ctrl+K, Ctrl+Shift+9, Ctrl+Enter, lists going on with Enter.
- The AI chat window opens in front. Plasma's settings pages are found, and a folder with an `.ics` file shows in My Schedule.

With Plasma's KWin 6.7.6 in a container (Fedora 43), with no person or real keyboard:

- Pasting into Konsole. Copied text, a large picture and files reach the history, and a copy marked as a password shows as concealed. Hotkeys come back after KWin restarts.

With GNOME Shell in a container (Fedora 43), which had no XWayland:

- GNOME's dialog names the shortcut. Agreed to, the chord summons and hides the launcher, typing lands in it, and a restart doesn't ask again. A new chord asks again.

## Still to try

Strike a line off once someone has seen it work, and say on which image, desktop and compositor version.

- A background task on `sleep` and `wake` over a real suspend, and `power` and `{ battery }` on a laptop. (`lock`, `unlock` and app changes were seen on Bazzite, Plasma 6.8.4.)
- Set Up Linux Tools on Fedora, Debian and Arch, where it asks for a password.
- The AI chat window: typing in it, that it keeps its size, and right-click menus.
- System Settings pages in root search: Plasma's `kcm_*` pages open; GNOME's panels are listed and open.
- An app's row: Hide, Quit, Force Quit, Restart; an app's hotkey hides it when it is in front. Unhide All Hidden Apps on Plasma.
- After logging in again, Blood Type runs. With the service, Launch at Login in Settings shows on, and turning it off makes `systemctl --user is-enabled bloodtype` say `disabled` while Blood Type keeps running.
- With `--no-unit`, Launch at Login in Settings writes an autostart entry that starts the installed wrapper, and the switch reads it back.
- The summon hotkey over a full-screen game.
- X11: a double tap of Alt, Right Ctrl alone and both Shifts, recorded in Settings and pressed in another app.
- Plasma: Next Display, Resize Window and a window layout, with a maximized window, a tiled one and an app with a minimum size.
- Picking a row in clipboard history by hand.
- A password copied from KeePassXC itself stays out of the history.
- `bloodtype actions plugin:system.` lists the system actions. Run each: displays off, hidden files, Show Desktop, lock, sleep, trash.
- Log out with Blood Type started by the service: it asks logind to terminate the caller's session (`loginctl terminate-session auto`).
- Clipboard History with a real copied picture and files, and pasting them.
- Clipboard History with formatted text from Firefox and LibreOffice, pasted into both on Plasma.
- Copying formatted text while Klipper runs, then quitting Blood Type: the text should stay.
- A styled note: the caret in a heading and in code. A Wayland window has no input method yet, so words can't be composed in one.
- Dictation with Press Return on: Return comes from the same bridge as the paste (`wtype`, `kwin-input`, `ydotool` or `dotool`).
- Dictation from a real microphone, and a Focus session that blocks an app with `kdotool`. On Wayland a note is an ordinary window: KWin's Keep Above Others keeps it on top.
- A `bloodtype://` link from a web page. Blood Type must be running already.
- GNOME on a real computer: clipboard history through XWayland, pasting with `ydotool`, and the rest says why it doesn't work.
- Hyprland or another desktop with the portal's shortcuts.
- An X11 session: hotkeys, pasting and window switching as before.
- A Deck image: Desktop Mode works, and going to Game Mode and back leaves one running Blood Type.
- Web pages: a Chromium browser and Firefox connected, as a package and from Flatpak; the question in front of the browser on Plasma; a menu-bar command of a Raycast extension in the tray.
