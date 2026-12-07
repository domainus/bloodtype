# Architecture

`ryanmiville/rycast` uses **progressive disclosure** in its folder layout (after `anomalyco/opencode-rune`) so contributors and agents can ship launcher features without navigating core internals.

## 1. Progressive-Disclosure Layout

Start at the top and go deeper only when a feature needs lower-level control. Every workspace member in the root `Cargo.toml` is listed once below.

### Tier 1: `plugins/`

Built-in Luau plugins (`plugins/<id>/plugin.toml` plus `--!strict` `.luau` modules) targeting the plugin contract in `crates/rycast-plugin-spec/contract.json`. Debug builds load the repository's `plugins/` folder from disk; release builds embed every plugin folder (`apps/desktop/build.rs`). User plugins load afterwards from `<config dir>/rycast/plugins/<id>/`. See [`crates/rycast-plugin-spec/docs/writing-a-plugin.md`](crates/rycast-plugin-spec/docs/writing-a-plugin.md); the smallest example is `plugins/hello/`.

| Path | Scope |
| --- | --- |
| `plugins/hello` | The smallest plugin: one command that logs a greeting, and a local module. The template for new plugins. |
| `plugins/types/plugin.luau` | Generated: the `@rycast/plugin` module and every contract type. The runtime serves this exact file. |
| `plugins/plugin.schema.json` | Generated: the `plugin.toml` JSON schema (`#:schema` line gives editors completion). |
| `plugins/.luaurc` | `strict` mode and the `@rycast` alias for luau-lsp. |

- **Contract surface rule:** contract additions are reusable services and contribution kinds (commands, list views, forms, preferences), never a thin Luau wrapper around one Rust feature. If a feature needs a Rust engine, keep its UI in Lane B (`features/<id>/`).

### Tier 2: `features/`

Decoupled Rust feature crates in a flat, parallel layer with zero cross-feature dependencies. Entrypoints take concrete types or object-safe `&dyn *Host` / `&mut dyn *Host` boundaries, so `apps/desktop` doesn't re-monomorphize leaf feature code on every edit.

| Path | Crate | Scope |
| --- | --- | --- |
| *(none yet)* | `rycast-feature-<id>` | Created by `scripts/new-feature.sh feature <id>`. See [`docs/roadmap.md`](docs/roadmap.md) for the planned ones. |

### Tier 3: `crates/`

| Path | Crate | Scope |
| --- | --- | --- |
| `crates/rycast-kernel` | `rycast-kernel` | Shell kernel: `Feature` / `KernelBuilder`, typed per-window `StateSlots` (`Slot<T>`), and the built-in `CommandRegistry`. No launcher concepts. |
| `crates/rycast-ui` | `rycast-ui` | Design-system foundation on Rune: semantic `Palette`, launcher `metrics`, shared `widgets` (`result_row`). The only place colors and sizes are chosen. |
| `crates/rycast-search` | `rycast-search` | Headless fuzzy `score` / `rank` for the search field. No Rune, no I/O; `opt-level = 3` in dev. |
| `crates/rycast-platform` | `rycast-platform` | The one place that reads the environment and the wall clock: `Paths` (config, data, cache; `RYCAST_HOME` override) and `wall_ms`. |
| `crates/rycast-plugin-spec` | `rycast-plugin-spec` | The plugin contract (`contract.json`), the `Manifest` type, and the generator for `plugins/types/plugin.luau`, `plugins/plugin.schema.json` and `docs/api.md` (`--write` / `--check`). |
| `crates/rycast-plugin-runtime` | `rycast-plugin-runtime` | App-independent Luau runtime (mlua, vendored Luau): discovers plugins, runs each in its own sandboxed VM with a host `require` (`@rycast/*`, `@self/*`), and collects contributions. |

### Tier 4: `apps/`

| Path | Crate | Scope |
| --- | --- | --- |
| `apps/desktop` | `rycast-desktop` | The `rycast_desktop` library plus the thin `rycast` binary. Root files are wiring only: `main.rs`, `lib.rs`, `app.rs` (`struct App`), `kernel.rs` (every `Feature` registers here). Domains: `launcher/` (state machine, items, view), `plugin_host/` (loads plugins, embeds built-ins), `shell/` (window, global shortcut, shell commands), `surfaces/` (feature adapters, created on first use). |

## 2. The Three-Lane Feature Rule

Pick the first lane that fits. Don't add fields to `struct App` or edit central dispatch when a feature can register through `rycast-kernel` or run as a Luau plugin.

| Lane | Location | When to use | Compile cost |
| --- | --- | --- | --- |
| **Lane A (default)** | `plugins/<id>/` | Commands, quicklinks, snippets, list and detail views, integrations with web APIs | 0 ms Rust (Luau, loaded from disk in debug) |
| **Lane B** | `features/<id>/` | OS engines (app index, clipboard watcher, window management, global hotkeys), heavy local indexing, sub-ms hot paths | Leaf crate only |
| **Lane C** | `crates/<id>/` | Reusable libraries shared across features and apps | Leaf crate only |

### Scaffolding

```sh
scripts/new-feature.sh plugin <id> [Title]    # Lane A: plugins/<id>/{plugin.toml,init.luau}
scripts/new-feature.sh feature <id> [Title]   # Lane B: features/<id>/ + apps/desktop/src/surfaces/<snake>.rs, wired in
```

- **Lane A:** runs immediately with `scripts/dev-fast.sh`; no Rust edits.
- **Lane B:** generates `rycast-feature-<id>` with `#![forbid(unsafe_code)]`, an explicit state machine (`<Pascal>Phase` / `<Pascal>Event` / `<Pascal>Effect` + `step`), a `<Pascal>State`, and an object-safe `<Pascal>Host` trait; generates the desktop adapter `apps/desktop/src/surfaces/<snake>.rs` declaring `static <UPPER>: Slot<<Pascal>State>`, implementing `<Pascal>Host for App` through `kernel.slots`, and registering the slot in `Feature<App>::register`; and wires the crate into the root `Cargo.toml`, `apps/desktop/Cargo.toml`, `surfaces/mod.rs` and `kernel.rs::build()`. Then add a row to the Tier 2 table above.

## 3. Where New Code Goes ("Which file do I touch?")

| Adding… | Lane A (Luau) | Lane B (Rust feature) |
| --- | --- | --- |
| **Launcher command** | `ctx:AddCommand({ id, title, run })` in `plugins/<id>/init.luau` | `b.add_command(CommandEntry::new("<feature>.<name>", "Title", run))` in the adapter's `Feature::register`; shell-wide commands live in `apps/desktop/src/shell/commands.rs` |
| **Per-window state** | Locals in `init.luau` | `static X: Slot<State> = Slot::new();` in the adapter, `b.register_slot(&X)` in `Feature::register`, read with `app.kernel.slots.get(&X)` / `get_mut(&X)`. Never a new `App` field. |
| **A new plugin capability** (service, contribution kind, field) | Edit `contract.json`, run `cargo run -p rycast-plugin-spec -- --write`, implement it in `crates/rycast-plugin-runtime/src/host.rs`, adapt it in `apps/desktop/src/plugin_host/` | n/a |
| **Colors, type, sizes** | Contract tokens (to come) | `rycast_ui::{Palette, metrics, type_}` and `rycast_ui::widgets` |
| **Ranking or matching** | n/a | `crates/rycast-search` |
| **Launcher behaviour** (summon, dismiss, keys, selection) | n/a | `apps/desktop/src/launcher/mod.rs`: add an `Event` / `Effect` and a `step` arm; run effects in `launcher/view.rs::dispatch` |

How the shell dispatches: `shell/window.rs` registers the `alt+space` global shortcut, which sends `Event::Summon` through `launcher::view::dispatch`; the view ranks `launcher::items::all` (kernel commands, then plugin commands) with `rycast-search` on each frame; Enter sends `Event::Submit`, whose `Effect::Run` calls the command (`CommandEntry::run` or `PluginHost::run`).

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
    SEARCH["rycast-search"]
    PLAT["rycast-platform"]
  end
  RUNE["anomalyco/rune"]
  MLUA["mlua (Luau)"]

  DESKTOP --> FEATS
  DESKTOP --> KERNEL & UI & RT & SEARCH & PLAT
  FEATS --> KERNEL & UI
  RT --> SPEC
  RT --> MLUA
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
   - **2b. Core-crate isolation (`CORE_ISOLATION`):** `rycast-search`, `rycast-platform`, `rycast-plugin-spec` and `rycast-plugin-runtime` never reach any `rune*` crate; `rycast-kernel` and `rycast-ui` never reach each other or the plugin runtime.
3. **`#![forbid(unsafe_code)]`** in every workspace crate's `src/lib.rs` (or `src/main.rs` for binary-only crates). OS FFI crates go in `UNSAFE_ALLOW` with a reason.
4. **`apps/desktop/src/` root breadth:** at most 10 `.rs` files; domains live in folders.
5. **`struct App` field ceiling:** at most `APP_FIELD_CEILING` (6) fields. Ceilings only go down. Feature state goes in `StateSlots`.
6. **Zero automated tests** (see `AGENTS.md`).
7. **Hard 800-line cap** on every `.rs` file under `apps/`, `crates/`, `features/`.
8. **No `use crate::*;`** in `apps/desktop/src/`.
9. **Structure:** `features/<id>` is named `rycast-feature-<id>`; every `{apps,crates,features}/*/Cargo.toml` is a workspace member; every `anomalyco/rune` dependency and patch pins the same rev.

### Other guardrails

- **`scripts/guardrails/plugin-check.mjs`:** plugin `id` equals its folder; `contract = "MAJOR.MINOR"`; every `.luau` starts with `--!strict`; `require` names only `@rycast/<module>` or `@self/<path>`.
- **`scripts/guardrails/tables-check.mjs`:** `cargo run -q -p rycast-plugin-spec -- --check`. `RYCAST_GUARDRAILS_NO_CARGO=1` skips it and says so; CI never sets it.
- **`clippy.toml`:** `std::env::var`, `std::env::var_os` and `SystemTime::now` are disallowed outside `rycast-platform` (and `build.rs`).

### Conventions (enforced by review, not scripts)

- **Non-generic (`dyn`) crate boundaries** for features, so edits in the app don't recompile feature code.
- **Explicit state machines** (`AGENTS.md`).
- **Speed budgets** on summon and search (`AGENTS.md`).
- **Rune `dev` branch policy:** pin `anomalyco/rune` only to revs on its `dev` branch.
