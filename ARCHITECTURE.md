# Architecture

Blood Type is one Blood workspace (`workspace.blood`): a program, `app/`, over headless packages in `libs/`. Most features don't need either, because they are JavaScript plugins.

## Where does it go?

Pick the first row that fits.

| Adding… | Where |
| --- | --- |
| A command, a list or form screen, an integration with a web API, quicklink-like items | A plugin: `plugins/<id>/` (`scripts/new-plugin.sh <id>`) |
| Calculator units, constants, phrases | `ctx.AddCalc` in a plugin ([`docs/calculator.md`](docs/calculator.md)); the language itself is `libs/calc` |
| Something plugins should be able to do | A service or contribution in `contract/contract.json`, answered in `app/services.blood`, and in `app/serve.blood` when it waits |
| An action of Blood Type's own | A command in `libs/control`, answered in `app/answers.blood` with the function the UI calls |
| Something only the operating system can do | `libs/os`: a function over `std.sys` when a file or program is enough, else a service with a `Native` layer |
| Launcher behaviour (summon, dismiss, keys, the pick) | An event and an arm in `libs/launcher/phase.blood`; the app runs the effects |
| A native screen or state | Its own file in `app/`, with its machine, joined to `State` in `app/model.blood` |
| Colours, type, sizes, a shared widget | `libs/kit`, the only place they are chosen |
| Ranking or matching | `libs/search` |
| A theme | `resources/themes/<id>.toml` ([`docs/themes.md`](docs/themes.md)) |

A plugin service is reusable, never a thin wrapper around one feature.

## `app/`

`State` and every `Msg` are in `model.blood`. `update.blood` is the only code that changes the state, and it performs no I/O: what waits becomes a `Job`, a worker does it off the UI thread, and the result returns as a message (`Landed`). `view.blood` and the `*_view.blood` files draw the state with `kit`. `main.blood` provides the real services and opens the windows.

Workers: `worker.blood` (disk, processes, pictures, in order), `serve.blood` (what plugins ask for that waits), `plugin_worker.blood` (runs the plugins' sandboxes), `ai_worker.blood` (OpenCode).

## `libs/`

| Package | What it is | Uses |
| --- | --- | --- |
| `search` | The matcher and ranking (`index.blood` says how). No I/O, no clock. `blood bench libs/catalog` times it | |
| `catalog` | Every app, command and plugin item in one list, with aliases, favorites and usage | `search` |
| `views` | A plugin's lists, grids, details and forms, read from the JSON it returns | `catalog` |
| `launcher` | What the panel is doing and what it lists: its state machine, rows, actions, chords | `catalog`, `search`, `views` |
| `kit` | The look: themes, colours, type, metrics, widgets, Markdown, icons | `launcher`, `fx`, `wgsl` |
| `fx`, `wgsl` | A theme's effects as numbers for their shaders; a theme's own WGSL checked, and as Metal | |
| `ics` | Calendar files (`.ics`) read as events, with repeating ones worked out in their time zones. Pure | |
| `calc` | The calculator: exact arithmetic, units, dates, zones, and phrases that plugins add as data | |
| `plugins` | Plugins in sandboxes that reach nothing: what they add and ask for comes out as data | `catalog` |
| `control` | The commands and replies, the socket, the command line, and Quick AI's tools | |
| `ai` | Quick AI: the chat's state machine, the OpenCode client, chats on disk | `control`, `platform`, `store` |
| `store` | The user's data as small JSON documents; a save is a value handed to a worker | |
| `uninstall` | What an app leaves behind and which of it may go, and the uninstall screen's machine | `platform`, `search`, `walk` |
| `os` | Everything asked of macOS or Linux; the only package that calls native frameworks | `platform` |
| `recall` | Files found by name, by the text in them and by what they are about: one mapped index, a word model, and rules that read kinds, times and sizes. `app/recall.blood` runs what makes the index as a process of its own | `search`, `zip` |
| `platform` | Where files live, and the session's environment, read once | |

Each `package.blood` declares what its package may reach (`deps`, `caps`), and the compiler holds it to that: a package without the `Fs` capability can't touch a file.

## Plugins

`resources/runtime.js` is loaded in front of each plugin in a sandbox of its own, with no host functions at all. A service call is written down, `libs/plugins` hands it to the app as data, `app/gate.blood` checks the permission (declared in `plugin.toml`? granted? else ask), and the answer settles the plugin's promise. `BloodType.Run` goes to the same `answers.blood` as the command line.

Built-in plugins are in `plugins/`, linked from `resources/`; the user's load after them from `<config>/plugins/`.

## Drawing

The window, layout and text come from Blood's `ui` package, patched in `patches/`. `ui` blends in linear light, so translucent colours are mixed in `kit` (`Palette.over`) to look as designed. Theme shaders and effects are planned in `app/looks.blood` and drawn by `looks/host/`: `looks_linux.h` on wgpu and `looks_mac.h` on Metal, both following `looks_plan.h`. After changing a shader in `looks/`, regenerate the C headers with `looks/to-headers`, a small build tool on `naga` that needs Cargo. Glass is laid by the same patched hosts (`patches/ui-window-glass.patch`): `NSGlassEffectView` on macOS, and on Linux the `ext-background-effect-v1` protocol, whose C files `wayland-scanner` 1.26.0 made from wayland-protocols. That patch changes `ui`'s own Metal shaders, so `looks/host/metal/` has them built: a patch can't carry a binary.

## Generated files

`python3 scripts/gen-contract.py` writes `plugins/bloodtype.d.ts`, `plugins/types/plugin.d.ts`, `plugins/plugin.schema.json`, `docs/api.md`, `docs/cli.md` and `libs/plugins/method.blood`. `scripts/guardrails.sh` fails while any is out of date.
