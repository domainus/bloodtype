# Blood Type next to Raycast

Raycast's side is from its [manual](https://manual.raycast.com/) and [changelog](https://www.raycast.com/changelog)
as of 27 December 2026 (version 2.18), not from using each feature. Blood Type's side is from this repository. "Pro" is Raycast's
paid plan. Matching Raycast isn't a goal ([roadmap](roadmap.md)).

## In both

New here means added in December 2026: covered by tests, but much of it not used on a real desktop yet
([Mac](mac-check.md), [Linux](linux.md)).

| Raycast | Blood Type | On Linux |
|---|---|---|
| [Switch Windows](https://manual.raycast.com/navigation) | New: find, focus, minimize, close, fullscreen, hide or quit | Plasma and X11 |
| [Clipboard History](https://manual.raycast.com/clipboard-history) | Text, links, colors, emails, pictures and files, the text in pictures searchable. New: formatting kept, Paste as…, Paste Sequentially, rename, edit, QR codes, delete by time. At most 2,000 unpinned entries | Text in pictures needs `tesseract`, QR codes `zbarimg`; formatting on Plasma and wlroots |
| [Script Commands](https://manual.raycast.com/script-commands) | New: Raycast's own format, all four output modes | Yes |
| [System commands](https://manual.raycast.com/system-commands) | Power, trash, dark mode, media keys, volume, Bluetooth, hide and quit apps; new: choose the speaker and microphone, mute the microphone, Wi-Fi, Night Shift, unhide all, Stage Manager, dismiss notifications, apps that Quit All leaves alone | Yes, with [these programs](linux.md) |
| [Window layouts](https://manual.raycast.com/window-management) and custom sizes (Pro) | New: layouts that open files and links, sixths and fourths, typed sizes and positions, a grid to drag over (Mac) | Plasma; without the grid |
| [File Search](https://manual.raycast.com/file-search) | Names; new: contents, kinds, recent files, Open in Terminal, Duplicate, Share (Mac). It asks Spotlight and has no index of its own | `baloosearch6`, `rg` or `grep` |
| [Import and export](https://manual.raycast.com/import-export), scheduled backups (Pro) | New. The file isn't encrypted; keychain secrets stay out of it | Yes |
| [Notes](https://manual.raycast.com/notes) in a floating window | New: plain Markdown files, styled as you type, with Raycast's shortcuts, a daily note, pins, counts, copy as HTML | Yes, but on Wayland it can't stay on top by itself or take an input method |
| [Focus](https://manual.raycast.com/focus) | New: apps and websites, categories, history. It can't read Firefox's tabs | Apps only |
| [Screenshots](https://manual.raycast.com/screenshots) | New: browse, and search the text in them | Yes |
| [Translate](https://manual.raycast.com/translate) | New: through Quick AI or a LibreTranslate server of yours | Yes |
| [Widgets](https://manual.raycast.com/widgets) | New: next event, now playing, weather, focus, battery, disk and memory, Caffeinate, stocks | Yes |
| [Auto Quit](https://manual.raycast.com/auto-quit) | New: 5 minutes to 8 hours for each app, set from the app's row too. It waits while the app plays or records (macOS 14.2) | No |
| Coffee, an extension | Built in as Caffeinate: until you turn it off, for a time, until a time, or while an app runs | Yes, by `systemd-inhibit` |
| Deeplinks | New: `bloodtype://`, which asks before it runs anything | While Blood Type is running |
| [Browser](https://manual.raycast.com/browser-extension) | Bookmarks, history and tabs without an extension. New: an extension ([browser.md](browser.md)) to read a page and, off until you turn it on, to use one: asked for each site and task, and again before it sends, buys, posts or deletes. Chromium browsers; Firefox forgets it on quitting; no Safari | Yes; Flatpak browsers need a permission you give |
| [AI Commands](https://manual.raycast.com/ai/ai-commands), [presets](https://manual.raycast.com/ai/presets) | New: twelve ready-made ones and your own, each with its instructions and model | Yes |
| [Automations](https://manual.raycast.com/ai/automations) | New: a prompt on a schedule | Yes |
| [AI Chat](https://manual.raycast.com/ai/ai-chat) window, [projects](https://manual.raycast.com/ai/projects), [memory](https://manual.raycast.com/ai/personalization) | New: chats shared with Quick AI, branches, projects with instructions and files. Memory is off by default, one file on this computer, and you confirm each one | Yes |
| [MCP](https://manual.raycast.com/ai/model-context-protocol), both ways | Quick AI uses OpenCode's servers, while it asks with OpenCode; new: import them from a file, and `bloodtype mcp` for other AI apps ([ai.md](ai.md)) | Yes |
| [Dictation](https://manual.raycast.com/ai/dictation) | New: Whisper on your computer; you download the model. Styles by app and your own, a vocabulary, into a note or Quick AI | Yes |
| [Screen Awareness](https://manual.raycast.com/ai/screen-awareness) | Ask About This Window | No |
| Calculator | Math, units, dates, currencies, crypto, loans; new: the phrases in Raycast's manual (all but a lone `10K`), colors, weather values, and shares by ticker (with a free key of yours) | Yes |
| Calendar | Join, details, copy availability, block time, email attendees; new: create, edit and delete events, an agenda in the menu bar, joining without being asked | Read only, from iCloud, `.ics` files and links |
| Snippets, Quicklinks | Tags, import and export, a library, an app to open with; new: the same placeholders in both, formatted snippets, import of macOS's Text Replacements | Yes |
| Root search | New: web addresses, System Settings pages, apps' other names, and more actions on an app | Yes, with Plasma's and GNOME's settings pages |
| Contacts | New: search, call, message, email, create. No editing | Read only, from iCloud |
| [Hotkeys of modifiers alone](https://manual.raycast.com/command-aliases-and-hotkeys) | New: double tap, one side, both sides, several together | X11 all; Plasma on Wayland only several together; GNOME none |
| Emoji | New: your own keywords, pins | Yes |
| Compact window | New: only the search bar until you type (Settings → General) | Yes |

## Extensions

| Raycast | Blood Type |
|---|---|
| [Thousands of extensions](https://manual.raycast.com/extensions), all of which run | The same store. In a try of 60 popular ones on 24 December 2026, all built: 4 for the sandbox, 56 to run in Bun, with full access to your files. 12 were opened and showed their contents, 7 more showed their sign-in screen ([what works](raycast.md)) |
| Sign-in for GitHub, Linear, Notion, Slack and others | With your own access token, or for some services your own client ID. Raycast's sign-in servers are its own, so Blood Type doesn't use them |
| Menu bar commands | A list that opens from root search, and in the menu bar by a setting |
| Extensions that read the browser's page | Work once the browser is connected and you say yes |
| AI tools inside an extension | Offered to Quick AI when you write `@` and the extension's name |
| Widgets of an extension | Drawn as Blood Type's cards; a chart shows its latest value |

## What Raycast still has

- **Reminders**, and a word of yours sent there from anywhere.
- **Sending the screen, or a part of it, to AI.** Ask About This Window sends text only.
- **Travel times and flight cards in the calculator.** Blood Type opens FlightAware or Google Maps.
- **Calculator history**, and shares by company name.
- **Inviting people to an event, or answering an invitation** in place. macOS has no public way; Blood Type opens Calendar.
- **Moving a window to another Space.** The same reason. On Plasma it can go to another desktop.
- **Typing `:name` for an emoji** in any app.
- **Notes with pictures**, a `/` menu, and lists you can drag.
- **Dictation styles by website.**
- **An index of its own for files**, which finds new files sooner than Spotlight.
- **Encrypted backups.**
- **Themes with a picture behind the window.**
- **Raycast Agents**, a separate app for coding agents.

Cloud Sync, Teams and shared snippets, the Windows and iOS apps, Wrapped, and the PC game launcher need servers,
accounts or other systems. They aren't for this project.

## What Blood Type has that Raycast doesn't

- **Linux**, native on Wayland. Raycast is for macOS, Windows and iOS.
- **Everything on the command line**, with JSON answers ([cli.md](cli.md)).
- **Themes with WGSL shaders**, free, in plain files ([themes.md](themes.md)).
- **Open source**, with no account.
- **No paid tier:** themes, window management and the length of the clipboard history aren't limited by a plan.
