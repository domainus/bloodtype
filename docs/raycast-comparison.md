# Blood Type next to Raycast

Raycast's side is from its [manual](https://manual.raycast.com/) and [changelog](https://www.raycast.com/changelog)
as of 24 December 2026, not from using each feature. Blood Type's side is from this repository. "Pro" is Raycast's
paid plan. Matching Raycast isn't a goal ([roadmap](roadmap.md)).

## In both

New here means added in December 2026: tested, but not all of it used on a real desktop yet
([Mac](mac-check.md), [Linux](linux.md)).

| Raycast | Blood Type | On Linux |
|---|---|---|
| [Switch Windows](https://manual.raycast.com/navigation) | New: find, focus, minimize, close, fullscreen, hide or quit | Plasma and X11 |
| [Clipboard History](https://manual.raycast.com/clipboard-history) | Text; new: links, colors, pictures and files, with the text in pictures searchable | Text in pictures needs `tesseract` |
| [Script Commands](https://manual.raycast.com/script-commands) | New: Raycast's own format, all four output modes | Yes |
| [System commands](https://manual.raycast.com/system-commands) | Power, trash, dark mode; new: media keys, volume, Bluetooth, hide and quit apps | Yes, with [these programs](linux.md) |
| [Window layouts](https://manual.raycast.com/window-management) and custom sizes (Pro) | New | No |
| [File Search](https://manual.raycast.com/file-search) | Names; new: contents, kinds, recent files. It asks Spotlight and has no index of its own | `baloosearch6`, `rg` or `grep` |
| [Import and export](https://manual.raycast.com/import-export), scheduled backups (Pro) | New. The file isn't encrypted; keychain secrets stay out of it | Yes |
| [Notes](https://manual.raycast.com/notes) in a floating window | New | Yes, but Wayland can't keep the window on top by itself |
| [Focus](https://manual.raycast.com/focus) | New: apps and websites, categories, history. It can't read Firefox's tabs | Apps only |
| [Screenshots](https://manual.raycast.com/screenshots) | New: browse, and search the text in them | Yes |
| [Translate](https://manual.raycast.com/translate) | New: through Quick AI or a LibreTranslate server of yours | Yes |
| [Widgets](https://manual.raycast.com/widgets) | New: next event, now playing, weather, focus | Yes, without the calendar |
| [Auto Quit](https://manual.raycast.com/auto-quit) | New: 5 minutes to 8 hours for each app | No |
| Deeplinks | New: `bloodtype://`, which asks before it runs anything | While Blood Type is running |
| [Browser](https://manual.raycast.com/browser-extension) | New: bookmarks, history, open tabs, without a browser extension. No page contents | Bookmarks and history |
| [AI Commands](https://manual.raycast.com/ai/ai-commands), [presets](https://manual.raycast.com/ai/presets) | New: twelve ready-made ones and your own, each with its instructions and model | Yes |
| [Automations](https://manual.raycast.com/ai/automations) | New: a prompt on a schedule | Yes |
| [Dictation](https://manual.raycast.com/ai/dictation) | New: Whisper on your computer; you download the model | Yes |
| [Screen Awareness](https://manual.raycast.com/ai/screen-awareness) | Ask About This Window | No |
| Calculator | Math, units, dates, currencies, crypto, loans; new: weather and share prices (with a free key of yours) | Yes |
| Calendar | Join, details; new: copy availability, block time, email attendees, delete an event | No |
| Snippets, Quicklinks | New: tags, import and export, a library, an app to open with | Yes |

## Extensions

| Raycast | Blood Type |
|---|---|
| [Thousands of extensions](https://manual.raycast.com/extensions), all of which run | The same store. In a try of 60 popular ones on 24 December 2026, all built: 4 for the sandbox, 56 to run in Bun, with full access to your files. 12 were opened and showed their contents, 7 more showed their sign-in screen ([what works](raycast.md)) |
| Sign-in for GitHub, Linear, Notion, Slack and others | With your own access token, or for some services your own client ID. Raycast's sign-in servers are its own, so Blood Type doesn't use them |
| Menu bar commands | A list that opens from root search |
| Extensions that read the browser's page | Refused, with the reason |
| AI tools inside an extension | Left out. Quick AI has Blood Type's own commands and MCP servers |

## What Raycast still has

- **A separate AI chat window** with branches, [projects](https://manual.raycast.com/ai/projects) and
  [memory](https://manual.raycast.com/ai/personalization). Quick AI's chats are in the launcher.
- **An index of its own for files**, which finds new files sooner than Spotlight.
- **A menu bar item** for the calendar.
- **Auto Quit** that waits while something plays or records, and can be set from an app's row.
- **Encrypted backups.**
- **Themes with a picture behind the window.**
- **Flights and travel times in the calculator.** Blood Type opens FlightAware or Google Maps.

Cloud Sync, Teams and shared snippets, the Windows and iOS apps, Wrapped, and the PC game launcher need servers,
accounts or other systems. They aren't for this project.

## What Blood Type has that Raycast doesn't

- **Linux**, native on Wayland. Raycast is for macOS, Windows and iOS.
- **Everything on the command line**, with JSON answers ([cli.md](cli.md)).
- **Themes with WGSL shaders**, free, in plain files ([themes.md](themes.md)).
- **Open source**, with no account.
- **No paid tier:** themes, window management and the length of the clipboard history aren't limited by a plan.
