# To try on a Mac

The macOS side of `rycast.os` was written without a Mac: it compiles for `aarch64-apple-darwin` and
its pure parts are tested on Linux, but none of it has run. Try each line once and strike it off.

Build the probe, one command for each thing (the terminal it runs from is what macOS asks about, so
grant the permissions to that terminal):

```sh
cd blood && blood build rycast.os.probe.main -o /tmp/probe
```

First of all, that it links: the build names several frameworks and one undocumented symbol
(`_AXUIElementGetWindow`).

## Apps and files

- `/tmp/probe apps`: every app once, with localised names and bundle ids; Finder and Settings are there.
- `/tmp/probe icon /Applications/Safari.app`: finds a picture. In the app, colours and edges look right.
- `/tmp/probe launch /System/Applications/TextEdit.app ~/some.txt`, `open https://…`, `reveal ~/some.txt`.
- `/tmp/probe path`: the same `PATH` as a new terminal window.
- `/tmp/probe find notes`: under a second; nothing from `~/Library`. `complete ~/Do`, `info ~/Documents`.
- `/tmp/probe finder` with files selected: macOS asks once to control Finder, then lists them.
- `/tmp/probe trash ~/junk.txt`: Finder's Put Back works.
- The open dialog (`Files.pick`) needs the app's own loop, so only the app can show it: it comes up in
  front of the launcher, the app still draws behind it, Cancel gives nothing.

## Shortcuts, pasting, clipboard

- `/tmp/probe hotkeys cmd+alt+j f5 cmd+space`: presses of the first two arrive from any app; ⌘Space is
  refused while Spotlight has it, with the words about System Settings, and works once Spotlight's is
  unticked.
- `/tmp/probe front`, `running`, `activate PID`, `quit PID`.
- Accessibility: `trusted` says false, `access` opens the page; after granting, `trusted` says true.
- `/tmp/probe paste PID hello` types into TextEdit; `sleep 3; /tmp/probe expand 4 hello` with the caret
  after four characters replaces them, and the clipboard has what it had.
- `sleep 3; /tmp/probe selected` with text selected.
- `/tmp/probe watch-clip 30`: text, Finder files and a screenshot (⌃⇧⌘4) each show once; a password
  copied from a password manager doesn't.
- `copy-image FILE.png`, `save-image OUT.png`, `copy-files A B` then paste in Finder.
- `Login`: only from the app bundle (`login on` from the probe says `NeedsApp`). On, off, and turned off
  in System Settings → Login Items.

## Windows and menus

- `/tmp/probe windows`, `screens` (with two displays of different heights: `visible` leaves out the menu
  bar and Dock on each), `left-half PID`, `fullscreen PID` twice.
- A window with a smallest size (System Settings) ends up inside the screen.
- `/tmp/probe menus PID` lists shortcuts as the menus draw them; `menu PID File "New Window"` runs one.

## System actions

- `/tmp/probe system lock` locks at once with no permission. It calls a private function through
  `osascript`'s JavaScript; if it falls back to ⌃⌘Q, macOS asks about System Events.
- `system toggle-dark-mode`, `toggle-hidden-files`, `show-desktop`, `volume-up`, `toggle-mute`,
  `empty-trash` (also when empty), `eject-all`, `sleep-displays`, `screen-saver`; last `sleep`.

## Typing, the Hyper key, changes

- `/tmp/probe typing ';sig'`: says so when `;sig` is typed in any app; a click in between forgets it;
  accents and emoji don't break it. Typing never lags.
- `/tmp/probe grants`, then `hyper caps-lock escape 60` (it ends itself after 60 seconds): Caps Lock+J
  reaches an app as ⌃⌥⇧⌘J, a tap is Escape, Caps Lock's light stays off, and
  `hidutil property --get UserKeyMapping` is as before once it ends. Again with `left-control nothing 60`.
- Kill the probe while it runs: Caps Lock is F18 until the next start clears it. A normal quit of the app
  gives it back.
- `/tmp/probe changes system` (lock, sleep, start and quit an app), `changes power` (pull the plug),
  `changes network` (Wi-Fi off).
- `/tmp/probe folders ~/some/folder 30`, then save, rename and delete files in it: each path is said once.
- With the launcher hidden for ten minutes, a shortcut still answers at once (`stay_responsive`).

## Calendar and camera

These work only from the app bundle, whose `Info.plist` must have `NSCalendarsFullAccessUsageDescription`,
`NSCalendarsUsageDescription`, `NSCameraUsageDescription` and `NSAppleEventsUsageDescription`.

- Calendar: the question comes once; the events match Calendar's, repeating and all-day ones too; an
  edit in Calendar shows by itself; the attendees' answers and the account are right.
- Camera: the question comes once; the preview starts with video, not black; another camera can be picked;
  the light goes out when the preview closes; a photo has the right colours and way round.

## The app itself

`scripts/build-app.sh --install` makes and opens `Rycast Blood.app`; nothing of it has run on a Mac.

- It builds, signs and opens beside `Rycast.app`; no Dock icon; fonts, icons and plugins are there
  (they come from the bundle's `Resources`).
- A bare `rycast-blood` in a terminal opens the app and returns, and Accessibility names Rycast Blood,
  not the terminal. `rycast-blood status` answers.
- ⌥Space opens and closes the panel. While the Rust app holds it, `rycast-blood hotkeys list` says so.
- The panel opens on the screen with the pointer, over full-screen apps too, and gives the keyboard back
  to the app it came from. It opens where it was last dropped on that screen.
- Dragging the search bar shows dashed guides on that screen; near one the panel snaps and the line
  turns solid. Escape puts it back.
- Open Camera: the panel stays while macOS asks; ↵ puts a photo in Pictures; the light goes out when the
  view closes, when Rycast quits, and when it closes while the camera is still starting.
- Save Diagnostic Capture shows its file in Finder.
