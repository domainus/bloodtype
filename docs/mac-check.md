# To try on a Mac

The macOS side of `bloodtype.os` was written without a Mac: it compiles for `aarch64-apple-darwin` and
its pure parts are tested on Linux. On a Mac it has so far been seen to build, open, draw and list the
apps with their icons; the rest has only been read through. Try each line once and strike it off.

Build the probe, one command for each thing (the terminal it runs from is what macOS asks about, so
grant the permissions to that terminal):

```sh
blood build bloodtype.os.probe.main -o /tmp/probe
```

First of all, that it links: the build names several frameworks and one undocumented symbol
(`_AXUIElementGetWindow`).

## Apps and files

- `/tmp/probe apps`: every app once, with localised names and bundle ids; Finder and Settings are there.
- `/tmp/probe icon /Applications/Safari.app`: finds a picture. In the app, colours and edges look right.
- `/tmp/probe launch /System/Applications/TextEdit.app ~/some.txt`, `open https://…`, `reveal ~/some.txt`.
- `/tmp/probe path`: the same `PATH` as a new terminal window.
- `/tmp/probe complete ~/Do`, `info ~/Documents`.
- Search Files for a name: the first time, macOS asks once for each of Desktop, Documents and Downloads; files in a
  refused one aren't found. A file made now is found when the launcher is opened again.
- `Turn On` Find Files by What They're About: `bloodtype files newest pdfs` lists them. Turning it off leaves only
  names in `file-index` in the data folder.
- `/tmp/probe finder` with files selected: macOS asks once to control Finder, then lists them.
- `/tmp/probe trash ~/junk.txt`: Finder's Put Back works.
- `/tmp/probe facts PATH`: `system` for `/System/Applications/Chess.app`, `locked` for a file locked in Get
  Info. `instances /Applications/X.app` lists a running app, menu bar ones too. `show-info PATH` opens Get Info.
- The open dialog (`Files.pick`) needs the app's own loop, so only the app can show it: it comes up in
  front of the launcher, the app still draws behind it, Cancel gives nothing. The launcher stays, and
  typing goes to it at once when the dialog closes.
- The app's own icon is clear, not static, in System Settings > Privacy & Security > Input Monitoring.

## Shortcuts, pasting, clipboard

- `/tmp/probe hotkeys cmd+alt+j f5 cmd+space`: presses of the first two arrive from any app; ⌘Space is
  refused while Spotlight has it, with the words about System Settings, and works once Spotlight's is
  unticked.
- `/tmp/probe front`, `running`, `activate PID`, `quit PID`.
- Accessibility, which macOS 27.3 calls System & App Protection Override: `trusted` says false, `access` opens the page; after granting, `trusted` says true.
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

- Window Management: halves, quarters, thirds, next display and the resize commands land where they say, the
  same command again cycles, and Restore puts the window back. Try one app that resists (Terminal snaps to
  whole characters).
- Sixths, fourths, Resize Window (1280, 720), Move Window (100,100), and Minimize on This Display with two displays.
- Toggle Grid Overlay: the grid covers the window's display and the app stays in front. A drag fills that part, with the
  gap; Restore goes back. Cancel, the command again and half a minute each close it. With another window brought
  forward meanwhile, nothing moves and it says "Focused window changed". On a second display, above and beside the main one.
- A layout whose window opens a folder, a link and a quicklink; Other Windows set to minimize, then to close: it asks first.

## Added in December 2026

Seen to work on macOS 26.5.2 in a virtual machine, December 24, 2026:

- The launcher from the command line, and typing into TextEdit. Pasting from Clipboard History into TextEdit.
- Left and right half, Maximize, Center and Restore. Save Current Layout, then Search Window Layouts puts the windows back.
- Floating notes: drag, resize, closed and opened again in the same place.
- The Raycast Store: the offer to install Bun, the question about permissions, Install, Reinstall, and Hacker News
  with its numbered SVG icons and live stories.
- My Schedule: the calendar question, Block Time, the event in the list, Delete Event.

Seen to work on macOS 27.3, on a real Mac with TextEdit, December 27, 2026:

- Clipboard History lists a copied picture, files and formatted text, and leaves out what is marked as a password.
- Formatted text pastes with its bold. Paste Sequentially from the command line, three copies: newest first.
- A formatted snippet by its keyword, typed with real key events: the caret lands in its place, and the clipboard
  has what it had, formatting included.
- With the launcher closed, a paste goes to the app in front now. It used to go to the one in front when the
  launcher was last open.
- Import Text Replacements. Duplicate, Open in Terminal, and Share… up to AirDrop's window; nothing was sent.
- Choose Sound Output and Input list the devices. Toggle Microphone Mute and Toggle Night Shift, both ways.
- The compact window: a bar, whole with ↓, ↵ or a letter, and its top stays where it is.
- Left Half and Restore. Switch Windows lists the windows and focuses one.
- A `bloodtype://open?query=` link. Copy Text from QR Code is offered for a picture of a code.
- A floating note, and the launcher and ⌘K as glass, dark and light.

Still to try:

- Pasting a picture and files back from Clipboard History as what they were.
- Copy bold text and a link from Safari: Clipboard History pastes them into Notes and Mail with their formatting,
  Paste as Plain Text without, Paste as Markdown (HTML only) as Markdown. With "Prefer pasting as plain text" on, ↵
  pastes plain.
- Copy a password from the password manager itself: no new file in the plugin's `clipboard` folder.
- Paste Sequentially with a hotkey: the HUD names the next one. The line break after RTF text. A new copy, a minute's
  wait and Reset Paste Sequence start over.
- A formatted snippet, pasted and by its keyword, in Mail and in Terminal.
- Choose Sound Output to another device than the one in use; the same with a microphone. A microphone without a mute
  switch goes to no volume and back.
- Toggle Wi-Fi, both ways. Share… through Mail and Messages. Open in Terminal with another terminal in Settings.
- A quicklink with `{selection}` and one with `{clipboard offset=1}`, opened over Safari.
- Copy Text from QR Code copies the code's address.
- Switch Windows: minimize, close and fullscreen a window. Play/pause, volume, and the Bluetooth prompt.
- Focus: block a site in Safari and in Chrome (macOS asks once for each), then Allow for 5 Minutes; let a session
  finish; sleep the Mac during one.
- Dictation: the microphone prompt, a model download, and the words landing in the app you were in.
- Search Bookmarks with and without Full Disk Access; Search Open Tabs in each browser.
- Paste Screenshot. An AI command on selected text, pasted back.
- Export, then Import, quit and reopen: settings are back.
- Liquid Glass over a busy window, dark and light: a toast, and the sidebars of Settings and the chat window. System, Clear and Off in Settings → Appearance; Reduce Transparency makes System solid at the next summon.
- Services: select text in Safari, TextEdit and Mail, then right-click → Services → Ask Blood Type (a chip in Quick AI) and Search with Blood Type (typed in the launcher). After an update they may take a login to show.
- Accent Color on System: change it in System Settings while the launcher shows; the same with Increase Contrast.
- Drag the launcher slowly over its guides on a trackpad: a tick as it is caught, none as it leaves.
- ⌘Y on a PDF, a Pages document, a 3D model and a zip: a drawing of the first three, the facts alone for the last.
- A snippet's keyword typed while a picture, and then files, are copied: a paste after it still gives those, and clipboard history has them once.
- A styled note, typed in: the caret's height and place in a heading, in bold and in code; an accent from a held key; Japanese input (the candidate window under the words, the words composed inside bold); ⇧⌘S with Speech's own shortcut on.
- In a note: a click on a task's box, ⌘-click on a link, ⌘K with the arrows, ↵ and esc, ⌘[ and ⌘] between notes.
- Dictation with a real microphone and Whisper: the style of Mail and of Slack, a word from the vocabulary, Press Return in a chat, Dictate to Note, Dictate to Quick AI.
- The Now Playing widget with Music and Spotify: macOS asks once for each.
- Floating notes over a full-screen app, and a `bloodtype://` link from a web page.
- From the Raycast Store: one extension with a Swift part, and one that signs in, with a real token.

## The window in front, as context

`sleep 3; probe window` (`libs/os/probe`) prints what is read from the app you switch to, and how long it took.

- Mail, Notes, TextEdit: title, text in reading order, the selection, the field you type in.
- Safari, Chrome, Firefox: `url` is the page's address and `text` the page, not the tabs and toolbar.
  Chrome may take up to two seconds the first time; its windows still animate and tile afterwards.
- Slack, VS Code (Electron): text comes, also the first time.
- A password field on a web page and in a native app: its contents appear nowhere. 1Password is refused.
- Ask About This Window from the launcher and from a hotkey: a chip named after the window, a click on it
  opens the text, ⌫ removes it, nothing is sent before ↵.
- Demo Draft a Reply (`scripts/build-app.sh --install --demos`) with a hotkey: the reply lands in the app you were in.
- Without Accessibility: it says so and System Settings opens at the list.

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

- Hotkeys of modifiers alone, with Input Monitoring on. In Settings, Hotkeys, record a double tap of ⌥, Right ⌘
  alone, both ⇧ and ⌥⌘ together; each shows as key caps. Each runs from any app. None runs while you type fast, use
  ⌘C or ⌥-click, hold the key longer than about a third of a second, or type in a password field.
- With Input Monitoring off, the recorder's "Modifiers on their own" row has Grant; after granting it works
  without a restart. Nothing asks for the permission before.
- A double tap of ⌥ beside Right ⌥ alone is refused with a reason; so is the Hyper Key's own key.
- With Caps Lock as the Hyper Key, the other hotkeys of modifiers still work. Caps Lock tapped alone counts as
  ⌃⌥⇧⌘ together.

## Menu bar agenda

- My Schedule → "Show events in the menu bar": the item shows its icon, title and menu, in light and dark; the
  countdown changes with the minute; nothing runs in between (Activity Monitor).
- Its rows with the launcher closed: Join, Dismiss, an event, Open My Schedule, Open Calendar.
- "Never", switching the plugin off and quitting each take the item away.
- macOS 26 may hide it until System Settings → Menu Bar allows Blood Type.

## Calendar and camera

These work only from the app bundle, whose `Info.plist` must have `NSCalendarsFullAccessUsageDescription`,
`NSCalendarsUsageDescription`, `NSCameraUsageDescription` and `NSAppleEventsUsageDescription`.

- Calendar: the question comes once; the events match Calendar's, repeating and all-day ones too; an
  edit in Calendar shows by itself; the attendees' answers and the account are right.
- Writing to a calendar made for the test, with no second question: Create Event (timed, all-day of two days,
  link, notes, reminder), Block Time, Edit Event (move it to another calendar, clear the location, change the
  reminder), and Delete. Of a repeating event, only the one picked changes or goes.
- "Join without asking" joins as the meeting starts; "Browser for Google Meet" opens that browser.
- Camera: the question comes once; the preview starts with video, not black; another camera can be picked;
  the light goes out when the preview closes; a photo has the right colours and way round.

## Root search, contacts and app rows

- `github.com` typed in root search and Enter opens it in the default browser.
- System Settings results (`full disk`, `displays`) open their page, those under Privacy & Security too; a
  third-party pane in `/Library/PreferencePanes` opens.
- Search Contacts asks for Contacts when it is first opened, never before. After Don't Allow it says where to turn it
  on. Call, message, email and Open in Contacts
  reach the right app and person. Create Contact makes a card Contacts shows.
- An app's row, with an app that has nothing to lose: Hide, Quit, Force Quit, Restart (it comes back once
  it has quit), Show Package Contents, Copy Bundle Identifier. An app that asks to save stays, and Restart says so.
- The hotkey of an app in front hides it, and shows it when pressed again; with "Hide active apps with hotkeys" off
  in Settings, General it stays.
- Unhide All Hidden Apps, Toggle Stage Manager (at once, without logging out), Dismiss Notifications. Quit
  All Apps skips the ones named in System's settings.
- Auto Quit leaves an app that plays sound or records open: Music, a video in Safari, a call. macOS 14.2 on.

## Calculator, colours, shares and weather

- `#12F999`: a swatch beside the answer; ⌘K, Copy Color As…, a format: the clipboard has it.
- `10 ft in m`, ⌘K: Copy Question and Answer, Put Answer in Search Bar and Swap Units do that.
- `humidity in paris`: the answer comes about half a second after typing stops. Offline, no row.
- With a Twelve Data key in Settings → Extensions → Stocks: `25 $AAPL`, `$AAPL in EUR`.
- Settings → Extensions → Units: 1 rem as 20 pixels, then `2rem in px` is 40 px without a restart.

## The app itself

`scripts/build-app.sh --install` makes and opens `Blood Type.app`.

- It builds, signs and opens; no Dock icon, not even for a moment, and no Blood Type menu
  bar; fonts, icons and plugins are there (they come from the bundle's `Resources`).
- `scripts/clear-permissions.sh`: Blood Type is gone from the Input Monitoring list, not just off.
- A bare `bloodtype` in a terminal opens the app and returns, and Accessibility names Blood Type,
  not the terminal. `bloodtype status` answers.
- ⌥Space opens and closes the panel. While another app holds it, `bloodtype hotkeys list` says so.
- With two displays, the panel opens on the one the mouse is on, a little above the middle, or where it was
  last dropped there; over full-screen apps too. It never shows on the other display first, and is sharp on both
  when one is Retina and the other isn't.
- Settings → General → Open on display: "Display with active window" follows the window in front, wherever the mouse is, and
  goes by the mouse with only the desktop in front; "Main display" is the one with the menu bar in System Settings →
  Displays. `sleep 3; /tmp/probe front-window` prints that window's place and how long finding it took.
- Escape, a click elsewhere and the hotkey each close it, and typing goes on in the app it came from. The
  same the first time after opening Blood Type from Finder, when Blood Type itself is the app in front.
- ⌘Q, ⌘W, ⌘H and ⌘M in the launcher don't quit, close or hide anything. ⌘A, ⌘C, ⌘X, ⌘V and ⌘Z work in its
  fields, and an input method (Japanese, or ⌥E then E) composes in place.
- ⌘, opens Settings in front with the keyboard, a Dock icon and a menu bar. Clicking another app leaves it
  open; ⌘, again brings it forward. Closing it takes the Dock icon away and gives the keyboard back, and
  the launcher still opens on every Space and over full-screen apps after that.
- With Settings open, ⌘Q quits Blood Type, as does Quit in the Dock's menu. Logging out isn't held up by it.
- Emoji & Symbols: ❤️ ☺️ ☝️ ©️ 1️⃣ are in colour (they came out grey), and symbols such as → ⌘ are still plain text.
- ↵ on something that pastes (a snippet, an emoji): it lands in the app behind. Without Accessibility it is
  copied, the HUD says so, and System Settings opens at the list.
- Dragging the search bar shows dashed guides on that screen; near one the panel snaps and the line
  turns solid. Escape puts it back.
- Open Camera: the panel stays while macOS asks, and has the keyboard again after Allow and after Don't Allow
  (`tccutil reset Camera app.bloodtype.BloodType` makes it ask again); ⌘⇧S lists the cameras; ↵ puts a photo in Pictures; the light goes out when the
  view closes, when Blood Type quits, and when it closes while the camera is still starting.
- Uninstall Application (⌘K on an app, try it on one you can spare): the list has its files with sizes and
  icons, an App Store app is locked and says why, a click checks and unchecks. After the question a
  running app quits, everything checked is in the Trash with Put Back, and the app leaves the list. A folder's
  size agrees with Finder's Get Info.
- System Settings pages: `scripts/check-settings-pages.sh` opens each one and asks whether it was right. Take
  the wrong ones out of `plugins/system-settings/pages.js`. ⌘K on an app → Notification Settings opens that
  app's page under Notifications (the script tries Notes).
- Save Diagnostic Capture shows its file in Finder.
- On macOS 15 it crashed as it drew its first picture (`scripts/smoke-app.sh`, December 23, 2026): macOS threw an
  exception on a worker's call. The same build is fine on 26, so 26 is what the README and the cask ask for.

- `bloodtype preview` from the installed app prints four PNG paths in a few seconds, with no Dock icon, window
  or question from macOS; asking Quick AI to make a small plugin with a view has it look at the picture.

## The chat window

- AI Chat Window opens in front with the keyboard in its field, a Dock icon and the traffic lights in the
  sidebar. ⌘O in Quick AI does the same, closes the launcher, and takes along what was typed.
- It reopens at the size it was closed with. Asked for again while it is behind another app, it comes forward.
- The pin keeps it over other apps' windows, and lets go again; the state is kept after a restart.
- ⇧↵ starts a line, ↵ sends, and an input method composes in place. ⌘V takes files and pictures.
- Right-clicking a chat opens its menu beside it. The paperclip and Add Files… open the system's dialog.
- An answer comes in at the same time here and in Quick AI. ⌥Space over the window keeps its chat.
- A picture sent with a question shows in both.

## Motion

Every animation inside the window was looked at frame by frame (`--film`). On a real desktop, look at:

- Summoning: the panel fades and grows in once, without a second small jump, and the first letters typed at once land in
  the field. Its shadow fits it afterwards. Escape hides it at once. Summon, hide and summon fast.
- The HUD ("Copied"): it rises in, fades out, and leaves nothing on the screen to click on.
- The pick keeps up with a held arrow key, on a 60 Hz and a 120 Hz display.
- Reduce Motion in System Settings, with Motion on System: fades stay, nothing travels. `bloodtype theme motion off`.

## Theme shaders and effects

- Dead Air: the tape effect and red glow, in the launcher and Settings.
- A theme with its own `.wgsl` file, and one with a shader on `search`, `picked` or `bar` alone.
- The window's corners and shadow stay as they are with a shader on.

## MCP servers' icons

- `@` in the launcher, against the real OpenCode: Gmail and Google Calendar have their marks, a server at a
  website of its own has that site's icon a moment later, and one that runs on the Mac keeps the `@`. So far
  only seen with a stand-in for OpenCode and a stand-in website.

## Web pages (docs/browser.md)

Seen with a headless Chrome and a played app; nothing here has been seen with a real browser and desktop.

- Connect a Browser: ↵ on Chrome, load the extension from the folder shown, and the row says Connected. Its button in
  the browser says so too. Disconnect ends the link after the browser restarts.
- Turn On… asks. Then "What does this page say?" in Quick AI: the question names the site and comes in front, though the
  browser had the keyboard. ↵ pressed in the first moment does nothing.
- The bar on the page: it is there while the tab is used, and Stop ends it.
- "Send this message" on a mail page asks a second time, with the button's name.
- Ask About This Page with a hotkey over the browser; `{browser-tab}` in an AI command.
- Firefox: the same, with the add-on loaded in about:debugging. Search Open Tabs lists its tabs.
- A Raycast extension with tools: `@its-id` in root search and in a chat, and the question of a tool that asks.
- A Raycast `menu-bar` command with its setting on: the icon, the rows, and a pick.
