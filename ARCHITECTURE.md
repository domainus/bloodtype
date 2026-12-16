# Architecture

`ryanmiville/rycast` uses **progressive disclosure** in its folder layout (after `anomalyco/opencode-rune`) so contributors and agents can ship launcher features without navigating core internals.

## 1. Progressive-Disclosure Layout

Start at the top and go deeper only when a feature needs lower-level control. Every workspace member in the root `Cargo.toml` is listed once below.

### Tier 1: `plugins/`

Built-in Psychoscript JS plugins (`plugins/<id>/plugin.toml` plus CommonJS `.js` modules, typed via `plugins/rycast.d.ts`) targeting the plugin contract in `crates/rycast-plugin-spec/contract.json`, as opencode-rune's are. [Psychoscript](https://github.com/anomalyco/psychoscript) is Anomaly's sandboxed pure-Rust JavaScript interpreter; Rune's `rune-psychoscript` crate bridges it to the app. Debug builds load the repository's `plugins/` folder from disk; release builds embed every plugin with its modules precompiled to `.psbc` bytecode (`apps/desktop/build.rs`). User plugins load afterwards from `<config dir>/rycast/plugins/<id>/`. See [`crates/rycast-plugin-spec/docs/writing-a-plugin.md`](crates/rycast-plugin-spec/docs/writing-a-plugin.md); `plugins/quicklinks/` is a small, complete example.

| Path | Scope |
| --- | --- |
| `plugins/rycast.d.ts` | Generated: every contract type as TypeScript ambient declarations, plus `require` overloads for host modules. |
| `plugins/types/plugin.d.ts` | Generated: the `@rycast/plugin` module's types for editors that resolve it by path. |
| `plugins/plugin.schema.json` | Generated: the `plugin.toml` JSON schema (`#:schema` line gives editors completion). |
| `plugins/tsconfig.json` | `tsc --noEmit -p plugins/tsconfig.json` type-checks every plugin (`checkJs`). |

- **Contract surface rule:** contract additions are reusable services and contribution kinds (commands, list views, forms, preferences), never a thin JS wrapper around one Rust feature. If a feature needs a Rust engine, keep its UI in Lane B (`features/<id>/`).

### Tier 2: `features/`

**The rule:** every user-facing Rust feature lives here, one crate each, however small: its state machine, its view and the logic behind its commands. The engine under it (OS code, parsing, ranking, protocol clients) is a headless crate in `crates/`, usable by more than one feature and never reaching Rune. The app keeps only a thin adapter per feature in `apps/desktop/src/surfaces/`. This is about organization first (a feature is found in one place, and its boundary with the app is written down as its `*Host` trait); faster rebuilds come with it.

Decoupled Rust feature crates in a flat, parallel layer with zero cross-feature dependencies. Entrypoints take object-safe `&dyn *Host` / `&mut dyn *Host` boundaries (views are generic over the host only where Rune's callbacks need its type), so `apps/desktop` doesn't re-monomorphize leaf feature code on every edit.

| Path | Crate | Scope | Engine (`crates/`) | Adapter (`apps/desktop/src/surfaces/`) |
| --- | --- | --- | --- | --- |
| `features/calculator` | `rycast-feature-calculator` | The calculator in root search: the grammar rebuilt from every plugin's `ctx.AddCalc` sets (last good copy kept, rejections reported), the answer row, `rycast calc`, and dates read for form fields | `rycast-calc` | `calculator.rs` |
| `features/camera` | `rycast-feature-camera` | Open Camera: the camera's state machine, frames from the camera's thread into a Rune `NativeSurface`, photos to Pictures or the clipboard, the preview stage | `rycast-os` `camera` | `camera.rs` (pushes the preview, ⌘K actions, keys, `rycast camera`) |
| `features/file-search` | `rycast-feature-file-search` | Root search's file rows (an explicit lookup state machine, asked once typing pauses) and the `Files` service's search, ranked by Rycast's matcher | `rycast-os` `files`, `rycast-search` | `file_search.rs` |
| `features/hyper-key` | `rycast-feature-hyper-key` | The Hyper Key (from Tinycast): one key held (Caps Lock or one side of a modifier) acts as ⌃⌥⇧⌘ everywhere, so hotkeys bound on that chord fire from it; the on/off state machine, the saved choice, `rycast hyper`. Isolated so it can go: this crate, its adapter and `rycast-os`'s `hyper.rs` + `macos/hyper.rs`, plus a line each in `kernel.rs`, `app.rs`, `shell/core.rs`, `control/mod.rs` and Settings' `hotkey_cards` | `rycast-os` `hyper` (the event tap, Caps Lock → F18 via `hidutil`) | `hyper_key.rs` (the worker thread, the Accessibility watch, its card in Settings → Hotkeys) |
| `features/window-position` | `rycast-feature-window-position` | Where the launcher opens (after Tinycast and Raycast): home at 18% down the display, a drag by the search bar or foot with dotted guides it snaps to, the dropped spot per display (saved), Reset Window Position / `rycast window reset`; the drag state machine, snap math and the guides' view | Rune `displays()`, `AppHandle::place` | `window_position.rs` (the drag handler, the guide overlay, the store doc `window-position`) |
| `features/quick-ai` | `rycast-feature-quick-ai` | Quick AI: the OpenCode service and the answer in flight (explicit state machine), workers for the event stream and the MCP tool bridge, chats on disk, the model pick, MCP servers, Save as Command, plugins' `MCP.Call`, the transcript and OpenCode's permission card | `rycast-ai` | `quick_ai/` (opening it, `rycast ai`, Chat History, the ⌘P menu, `@` rows, keys and ⌘K actions) |
| `features/settings` | `rycast-feature-settings` | The Settings window: General (launch at login), Hotkeys (the shortcut editor's recorder), Extensions (permissions, preferences), Aliases | `rycast-kernel` `HotkeyRegistry`, `rycast-catalog` | `settings.rs` (opens the window; the host reaches hotkeys, plugins, catalog and theme) |
| `features/welcome` | `rycast-feature-welcome` | The first-run card in root search: the tour (explicit state machine, saved), its four lessons (⌘K, aliases, hotkeys, Quick AI) ticking off as they are used | none | `welcome.rs` (what the app shows learned, summon and ⌘K hooks, the saved tour) |

Created by `scripts/new-feature.sh feature <id>`; add a row here. See [`docs/roadmap.md`](docs/roadmap.md) for planned features.

### Tier 3: `crates/`

| Path | Crate | Scope |
| --- | --- | --- |
| `crates/rycast-kernel` | `rycast-kernel` | Shell kernel: `Feature` / `KernelBuilder`, typed per-window `StateSlots` (`Slot<T>`), the built-in `CommandRegistry`, and the `HotkeyRegistry` (many global chords → action ids; features add defaults, the user's overrides win, plugin chords are only suggestions). No launcher concepts. |
| `crates/rycast-ui` | `rycast-ui` | Design-system foundation on Rune: `theme` (named colour tokens, the built-in themes and the TOML theme file format) resolved into a `Palette`, launcher `metrics`, shared `widgets` (`result_row`, `action_bar`, `answer_card`, `keys`, `button`, `card`), and `lucide`: the whole Lucide icon set (ISC, `assets/lucide/`, regenerated by `scripts/gen-lucide.py`) that built-in commands, ⌘K actions and plugins' `{ symbol }` images draw. The only place colors and sizes are chosen. |
| `crates/rycast-catalog` | `rycast-catalog` | Headless: the merged item list root search ranks (apps, built-in and plugin commands, plugin items) in named slices, each item keyed by its action id (`app:…`, `cmd:…`, `plugin:…`, `item:…`), plus usage history and aliases. Wraps `rycast-search`. |
| `crates/rycast-store` | `rycast-store` | Headless: small JSON files in the data folder (usage, aliases, hotkeys, grants, preferences, each plugin's `Store`, the app snapshot), written atomically by one writer thread. No database. |
| `crates/rycast-os` | `rycast-os` | Every OS engine behind small traits, with `macos/` and `linux/` backends: app discovery and launch, the camera (AVFoundation frames as NV12 bytes, stills as PNG; a moving `TestCard` for headless scenes), clipboard (and its watcher), key monitor for text expansion, the Hyper Key's modifying event tap, accessibility (windows, menus, selected text), synthetic input, file search, system actions, processes, HTTP (system `curl`) and the OAuth loopback (PKCE). The only crate allowed `unsafe`. Every call may block: callers run it off the UI thread. |
| `crates/rycast-calc` | `rycast-calc` | Headless calculator (`docs/calculator.md`): one small expression language over exact fractions, units, dates and zones; plugins add names and phrases as data (`ctx.AddCalc`), a chart parser finds every reading, the one using the most phrase words wins. No Rune, no I/O, no clock (the desktop passes one in); `opt-level = 3` in dev. |
| `crates/rycast-search` | `rycast-search` | Headless launcher search, ported from Tinycast's matcher: folding and romanization into a `Profile` once per index change, a word-start-weighted alignment per keystroke, rule-by-rule `rank` / `by_usage`, and `Visits` frecency. No Rune, no I/O, no clock; `opt-level = 3` in dev. **AGPL-3.0-or-later** (its own `LICENSE`), unlike the rest of the repo. |
| `crates/rycast-ai` | `rycast-ai` | Headless Quick AI: finds the local OpenCode service (`service.json`, or starts `opencode serve --service`), its session API and `/api/event` stream read into session events, a dependency-free localhost HTTP/SSE/WebSocket client, Rycast's client-hosted MCP server protocol (OpenCode's `/api/experimental/client-mcp`), and the chats Rycast keeps (with the 5-minute new-chat rule). Every call may block: callers run it off the UI thread. |
| `crates/rycast-control` | `rycast-control` | Headless: the control protocol (`Command` / `Reply`, `CONTROL_VERSION`; wire names are the CLI's words dotted, `hotkeys.bind`), the owner-only Unix socket in the data folder (`control.sock` plus a `control.lock` that makes the app single-instance) and the `rycast <command>` CLI. One `table::COMMANDS` row per command gives its CLI spelling (`rycast help`, [`docs/cli.md`](docs/cli.md), `--write` / `--check`) and who else may send it: Quick AI as a tool (`tools`), plugins through `Rycast.Run` (`plugins`; read, act or hidden for each). The protocol's types derive `ts-rs`, so `rycast-plugin-spec` types every command plugins may send. |
| `crates/rycast-platform` | `rycast-platform` | The one place that reads the environment and the wall clock: `Paths` (config, data, cache; `RYCAST_HOME` override) and `wall_ms`. |
| `crates/rycast-plugin-spec` | `rycast-plugin-spec` | The plugin contract (`contract.json`), the `Manifest` type, and the generator for `plugins/rycast.d.ts`, `plugins/types/plugin.d.ts`, `plugins/plugin.schema.json` and `docs/api.md` (`--write` / `--check`), including `Rycast.Run`'s commands from `rycast-control`'s table. |
| `crates/rycast-plugin-runtime` | `rycast-plugin-runtime` | App-independent plugin runtime on `rune-psychoscript`: discovers plugins, runs each as its own sandboxed `Script` (VM), registers the `@rycast/plugin` host module, calls the plugin's setup with `ctx`, collects contributions, and polls timers and Promises on the frame clock. |

### Tier 4: `apps/`

| Path | Crate | Scope |
| --- | --- | --- |
| `apps/desktop` | `rycast-desktop` | The `rycast_desktop` library plus the thin `rycast` binary. Root files are wiring only: `main.rs`, `lib.rs`, `app.rs` (`struct App`), `kernel.rs` (every `Feature` registers here). Domains: `catalog/` (app scan on every open, icons cached to disk, built-in commands), `images/` (draws plugins' `Image`s anywhere the UI shows an icon: URLs downloaded once to the cache folder by an explicit per-URL state machine, files, file and app icons and plugin assets decoded on Rune's `ImageCache` threads, masks, tints, colours and Markdown images), `control/` (the control socket's lifecycle; answers each `rycast <command>` on the UI thread with the same functions keys and hotkeys call), `launcher/` (state machine, rows, plugin views on a back stack, ⌘K actions, scenes), `plugin_host/` (loads plugins, publishes their contributions, permission gate, service engines, background tasks, `Rycast.Run` through the control answer, reloads a plugin whose `Store` file changed outside Rycast), `shell/` (shared `core`, actions by id, hotkey registration, window), `theme/` (system/light/dark appearance, the theme each uses, the user's theme files watched for changes, Settings' Appearance card; every view draws with `theme::palette`), `surfaces/` (one thin adapter per `features/*` crate: its kernel slot, `*Host` impl, and the parts that belong to the launcher). |

## 2. The Three-Lane Feature Rule

Pick the first lane that fits. Don't add fields to `struct App` or edit central dispatch when a feature can register through `rycast-kernel` or run as a JS plugin.

| Lane | Location | When to use | Compile cost |
| --- | --- | --- | --- |
| **Lane A (default)** | `plugins/<id>/` | Commands, quicklinks, snippets, list and detail views, integrations with web APIs | 0 ms Rust (JS, loaded from disk in debug) |
| **Lane B** | `features/<id>/` | A user-facing feature built in Rust: its own view, state machine or hot path (Open Camera, Quick AI, Settings, the calculator's answer row, file search's rows) | Leaf crate only |
| **Lane C** | `crates/<id>/` | Engines and reusable libraries: OS code (`rycast-os`: app index, clipboard watcher, accessibility, camera, file index), parsers, ranking, protocol clients; headless where it can be | Leaf crate only |

### Scaffolding

```sh
scripts/new-feature.sh plugin <id> [Title]    # Lane A: plugins/<id>/{plugin.toml,init.js}
scripts/new-feature.sh feature <id> [Title]   # Lane B: features/<id>/ + apps/desktop/src/surfaces/<snake>.rs, wired in
```

- **Lane A:** runs immediately with `scripts/dev-fast.sh`; no Rust edits.
- **Lane B:** generates `rycast-feature-<id>` with `#![forbid(unsafe_code)]`, an explicit state machine (`<Pascal>Phase` / `<Pascal>Event` / `<Pascal>Effect` + `step`), a `<Pascal>State`, and an object-safe `<Pascal>Host` trait; generates the desktop adapter `apps/desktop/src/surfaces/<snake>.rs` declaring `static <UPPER>: Slot<<Pascal>State>`, implementing `<Pascal>Host for App` through `kernel.slots`, and registering the slot in `Feature<App>::register`; and wires the crate into the root `Cargo.toml`, `apps/desktop/Cargo.toml`, `surfaces/mod.rs` and `kernel.rs::build()`. Then add a row to the Tier 2 table above.

## 3. Where New Code Goes ("Which file do I touch?")

| Adding… | Lane A (Psychoscript JS) | Lane B (Rust feature) |
| --- | --- | --- |
| **Launcher command** | `ctx.AddCommand({ id, title, run })` in `plugins/<id>/init.js` | `b.add_command(CommandEntry::new("<feature>.<name>", "Title", run))` in the adapter's `Feature::register`; shell-wide commands live in `apps/desktop/src/shell/commands.rs` |
| **Per-window state** | Closure state in `init.js` | `static X: Slot<State> = Slot::new();` in the adapter, `b.register_slot(&X)` in `Feature::register`, read with `app.kernel.slots.get(&X)` / `get_mut(&X)`. Never a new `App` field. |
| **A new plugin capability** (service, contribution kind, field) | Edit `contract.json`, run `cargo run -p rycast-plugin-spec -- --write`, implement it in `crates/rycast-plugin-runtime/src/host.rs`, adapt it in `apps/desktop/src/plugin_host/` | n/a |
| **Colors, type, sizes** | Contract tokens (to come) | `rycast_ui::{Palette, metrics, type_}` and `rycast_ui::widgets` |
| **Ranking or matching** | n/a | `crates/rycast-search` |
| **Calculator units, constants, phrases** | `ctx.AddCalc({ id, names, phrases })` (`docs/calculator.md`) | Core language and built-in functions: `crates/rycast-calc`; the answer row: `features/calculator` |
| **Launcher behaviour** (summon, dismiss, keys, selection) | n/a | `apps/desktop/src/launcher/mod.rs`: add an `Event` / `Effect` and a `step` arm; run effects in `launcher/view.rs::dispatch` |

How the shell dispatches: `shell/hotkeys.rs` registers every `HotkeyRegistry` binding with the OS once the window exists; a chord runs its action id through `shell::actions::run` (`launcher.summon` sends `Event::Summon` through `launcher::view::dispatch`). The view ranks the catalog (`launcher::items::rows`, then plugin fallbacks) on each frame; Enter sends `Event::Submit`, whose `Effect::Run` runs the row's action id (`shell::actions::run`: built-in command, app launch, plugin command or item). Background work (app scans, icons, service calls, clipboard and key engines) reports through `shell::core::Inbox`, drained on the frame clock.

How the CLI drives it: `rycast <command>` (`main.rs` → `rycast_control::main`) sends one JSON `Request` over `<data>/control.sock`. The app's socket thread (`rycast_control::transport::serve`, started by `control::window_ready`) hands it to the UI thread as `Msg::Control` through the same `Inbox`; `control::answer` runs it with the launcher's own functions (`launcher::view::dispatch`, `on_enter`, `escape`, `shell::actions::run`, `shell::hotkeys::bind`, …) and replies. `rycast` with no command takes the lock first; if another Rycast holds it, it asks that one to open and exits. Runs with Rune's flags (`--snap`, `--script`) start no socket.

How `Rycast.Run(command, args)` flows: it is an asynchronous service call like any other; the gate looks the command up in `rycast-control`'s table (plugins may send it? it changes something, so it needs `rycast`?), then `plugin_host::rycast` hands it to `control::handle` with a responder that settles the plugin's Promise with the reply. A headless `ai.ask` is answered later, when Quick AI's state machine sees its session finish.

How a plugin service call flows: the runtime builds each service object from `contract.json`; a synchronous method (`Store`, `Preferences.Get`, `Toast`) is answered from `plugin_host::services`; an asynchronous one goes through the inbox to `plugin_host::engines`, where the permission gate (`gate.rs`: declared in `plugin.toml`? granted? else ask) runs it in `exec.rs` on a worker thread, which settles the plugin's Promise.

## 4. Dependency Layers & Guardrails

Dependencies flow strictly downward so the workspace stays wide and shallow for parallel compilation:

```mermaid
flowchart TB
  subgraph T4["Tier 4: apps/"]
    DESKTOP["apps/desktop<br/>(rycast-desktop lib + rycast bin)"]
  end
  subgraph T2["Tier 2: features/ (no cross-feature deps)"]
    FEATS["features/*<br/>(rycast-feature-*)"]
  end
  subgraph T3["Tier 3: crates/"]
    KERNEL["rycast-kernel"]
    UI["rycast-ui"]
    RT["rycast-plugin-runtime"]
    SPEC["rycast-plugin-spec"]
    CAT["rycast-catalog"]
    STORE["rycast-store"]
    OS["rycast-os"]
    SEARCH["rycast-search"]
    CALC["rycast-calc"]
    PLAT["rycast-platform"]
    CTL["rycast-control"]
    AI["rycast-ai"]
  end
  RUNE["anomalyco/rune"]
  PSY["rune-psychoscript<br/>(anomalyco/psychoscript)"]

  DESKTOP --> FEATS
  DESKTOP --> KERNEL & UI & RT & CAT & STORE & OS & SEARCH & PLAT & CTL & AI & CALC
  CTL --> PLAT
  AI --> STORE & PLAT
  CAT --> SEARCH
  OS --> PLAT
  FEATS --> KERNEL & UI
  RT --> SPEC
  SPEC --> CTL
  RT --> PSY
  PSY --> RUNE
  KERNEL --> RUNE
  UI --> RUNE
```

### Running guardrails

```sh
scripts/guardrails.sh   # cheap: seconds. Bun or Node.js 18+.
scripts/clippy.sh       # slow: zero clippy diagnostics, -D warnings
```

### Rules enforced by `scripts/guardrails/arch-check.mjs`

1. **Strict downward layers:** from the resolved graph (`cargo metadata`, normal and build deps, transitive). `crates/*` never reach `features/*` or `apps/*`; `features/*` never reach `apps/*`.
2. **Zero cross-feature dependencies:** `features/*` never reach a sibling feature. Features talk through `rycast-kernel` or plugins.
   - **2b. Core-crate isolation (`CORE_ISOLATION`):** `rycast-search`, `rycast-calc`, `rycast-platform`, `rycast-catalog`, `rycast-store`, `rycast-os`, `rycast-control`, `rycast-ai` and `rycast-plugin-spec` never reach any `rune*` crate or Psychoscript; `rycast-plugin-runtime` stays app-independent (never reaches `rycast-kernel` or `rycast-ui`); `rycast-kernel` and `rycast-ui` never reach each other, the plugin runtime or `rune-psychoscript`.
3. **`#![forbid(unsafe_code)]`** in every workspace crate's `src/lib.rs` (or `src/main.rs` for binary-only crates). OS FFI crates go in `UNSAFE_ALLOW` with a reason: today only `rycast-os`.
4. **`apps/desktop/src/` root breadth:** at most 10 `.rs` files; domains live in folders.
5. **`struct App` field ceiling:** at most `APP_FIELD_CEILING` (6) fields. Ceilings only go down. Feature state goes in `StateSlots`.
6. **Zero automated tests** (see `AGENTS.md`).
7. *(Moved to `file-size.mjs`, below.)*
8. **No `use crate::*;`** in `apps/desktop/src/`.
9. **Structure:** `features/<id>` is named `rycast-feature-<id>`; every `{apps,crates,features}/*/Cargo.toml` is a workspace member; every `anomalyco/rune` dependency and patch pins the same rev.

### Other guardrails

- **`scripts/guardrails/file-size.mjs`:** every `.rs` file under `apps/`, `crates/`, `features/` stays `<= 600` lines, and never past 800. Files that were already over 600 are listed in `scripts/file-size-exceptions.txt` with their size then: they may shrink, never grow. When one shrinks the check lowers its entry itself (and drops it under 600): commit the list with the change.
- **`scripts/guardrails/external-open.mjs`:** every outside open (link, file, app, Open With, reveal) goes through `apps/desktop/src/shell/opens.rs`, which records instead of opening in runs that only look at the app (`--snap`, `--script`, `--video`, `rycast preview`, `RYCAST_OPENS=FILE`). Also in `clippy.toml`'s `disallowed-methods`.
- **`scripts/guardrails/private-strings.mjs`:** no personal home folders (`/Users/<name>`, `/home/<name>`), tailnet hostnames, CGNAT IPs or personal email addresses in any tracked text file.
- **`scripts/guardrails/plugin-check.mjs`:** plugin `id` equals its folder; `contract = "MAJOR.MINOR"`; the entry exists; every `.js` module is CommonJS (no ESM `import`/`export`); `require` names only `@rycast/*`, `@rune/*`, `@self/*` or `./*`.
- **`scripts/guardrails/tables-check.mjs`:** `cargo run -q -p rycast-plugin-spec -- --check` and `cargo run -q -p rycast-control -- --check` (every control `Command` has a CLI spelling whose example parses back to it, and `docs/cli.md` is current). `RYCAST_GUARDRAILS_NO_CARGO=1` skips it and says so; CI never sets it.
- **`clippy.toml`:** `std::env::var`, `std::env::var_os` and `SystemTime::now` are disallowed outside `rycast-platform` (and `build.rs`).

### Conventions (enforced by review, not scripts)

- **Non-generic (`dyn`) crate boundaries** for features, so edits in the app don't recompile feature code.
- **Explicit state machines** (`AGENTS.md`).
- **Speed budgets** on summon and search (`AGENTS.md`).
- **Rune `dev` branch policy:** pin `anomalyco/rune` only to revs on its `dev` branch.
