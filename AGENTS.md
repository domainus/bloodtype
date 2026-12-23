# Rycast (`rycast`)

`ryanmiville/rycast` is **Rycast**, a fast keyboard launcher (a Raycast alternative) written in Rust on the [Rune](https://github.com/anomalyco/rune) GUI library, extended with JavaScript plugins that run on [Psychoscript](https://github.com/anomalyco/psychoscript). The repository's shape follows [`anomalyco/opencode-rune`](https://github.com/anomalyco/opencode-rune).

## Layout (Progressive Disclosure)

Start at the top and go deeper only when a feature needs lower-level control. [`ARCHITECTURE.md`](ARCHITECTURE.md) has the crate inventory, dependency graph and the "Which file do I touch?" guide.

- **`plugins/`** (Tier 1, the default): Psychoscript JS plugins (`plugins/<id>/*.js`, CommonJS, typed via `plugins/rycast.d.ts`) targeting the plugin contract (`crates/rycast-plugin-spec/contract.json`). Debug builds load them from this folder, so a plugin change needs no Rust build. Scaffold one with `scripts/new-feature.sh plugin <id>`.
- **`features/`** (Tier 2): every user-facing Rust feature, one crate each (`rycast-feature-*`: Open Camera, Quick AI, the calculator, file search, Settings), with zero cross-feature dependencies and an object-safe `&mut dyn *Host` boundary to the app. The rule is organization, not only build time: a feature someone uses (its state machine, its view, its commands' logic) lives here however small; the engine under it (OS code, parsing, ranking, protocol clients) stays a headless crate in `crates/`. Scaffold one with `scripts/new-feature.sh feature <id>`.
- **`crates/`** (Tier 3): the control protocol, socket and CLI (`rycast-control`), the shell kernel (`rycast-kernel`), the UI foundation (`rycast-ui`), headless search (`rycast-search`), the headless calculator (`rycast-calc`, see [`docs/calculator.md`](docs/calculator.md)), headless Quick AI over the local OpenCode service (`rycast-ai`), platform paths and time (`rycast-platform`), and the plugin contract and Psychoscript runtime (`rycast-plugin-spec`, `rycast-plugin-runtime`).
- **`apps/`** (Tier 4): `apps/desktop` (`rycast-desktop`): the shared desktop library (`rycast_desktop`) plus the thin `rycast` binary, organized into root wiring files (`app.rs`, `kernel.rs`, `lib.rs`, `main.rs`) and domain folders (`control/`, `launcher/`, `plugin_host/`, `shell/`, and `surfaces/`, one thin adapter per feature: its kernel slot, `*Host` impl and the parts that belong to the launcher). New feature state goes in `rycast_kernel::StateSlots` through a `Feature` registered in `kernel.rs`, never in new fields on `App`.

- **`blood/`**: Blood Type, Rycast rewritten in Blood: a separate app installed beside this one. It has its own rules (tests included); start at [`blood/README.md`](blood/README.md).

Rune comes from `anomalyco/rune` as a git dependency pinned in the root `Cargo.toml` (Rune vendors its own patched crates, so no `[patch.crates-io]` is needed). Keep every `anomalyco/rune` dependency on the same rev (enforced by `scripts/arch-check.sh`); pin only revs on Rune's `dev` branch.

## No tests

Application code only. This repo has no automated tests of any kind (adopted from opencode-rune: "Application code is truth, tests are a poor replica"):

- No unit tests, `#[test]` or `#[cfg(test)]` code, `tests.rs` / `*_tests.rs` files, `tests/` folders, mocks, golden or snapshot files, or CI test steps.
- Don't spend time writing, fixing or running tests. Verify a change by building and running the app: live, or headless with Rune's agent tooling (`scripts/dev-fast.sh --snap out.png --scene open`).
- Scenes (`AppSpec::scenes` in `apps/desktop/src/shell/window.rs`) are app features for looking at the app, not tests: don't turn them into assertions.

## Working here

- **Before pushing (cheap guardrails):** run `scripts/guardrails.sh`. Needs Bun or Node.js 18+ and exits non-zero on any failure. Full rule list in [`ARCHITECTURE.md`](ARCHITECTURE.md) §4:
  - `arch-check`: resolved downward crate layers (`cargo metadata`), zero cross-feature deps, headless-crate isolation (`rycast-search`, `rycast-platform` and `rycast-plugin-spec` never reach Rune or Psychoscript; `rycast-plugin-runtime` never reaches the app's kernel or UI), `#![forbid(unsafe_code)]` in every crate root, `<= 10` root `.rs` files in `apps/desktop/src/`, `struct App` `<= 6` fields, zero tests, `<= 600` lines per `.rs` file (a ratchet: files over it may only shrink, `file-size.mjs`), zero `use crate::*;`, `rycast-feature-*` naming, workspace completeness and a single Rune rev.
  - `external-open`: every link, file, app launch, Open With and reveal goes through `apps/desktop/src/shell/opens.rs`, which only records them in headless and preview runs (also `clippy.toml`).
  - `private-strings`: no personal paths, tailnet hostnames, CGNAT IPs or personal email addresses in tracked files.
  - `plugin-check`: every `plugins/<id>/plugin.toml` has `id` equal to its folder and a `contract`; every `.js` module is CommonJS (no ESM `import`/`export`); `require` names only `@rycast/*`, `@rune/*`, `@self/*` or `./*`.
  - `tables-check`: `cargo run -p rycast-plugin-spec -- --check` (the generated TypeScript declarations, `plugin.toml` schema and API docs match `contract.json`) and `cargo run -p rycast-control -- --check` (every control command has a CLI spelling; `docs/cli.md` is current).
- **Slow / compile checks (run separately):** `scripts/clippy.sh` (zero clippy diagnostics, `-D warnings`); `npx -p typescript tsc --noEmit -p plugins/tsconfig.json` type-checks every plugin against the contract.
- **Fast local loop:** `scripts/dev-fast.sh` (see [`docs/fast-builds.md`](docs/fast-builds.md)).
- **Changing the plugin contract:** edit `crates/rycast-plugin-spec/contract.json`, run `cargo run -p rycast-plugin-spec -- --write`, then implement the new service or contribution in `crates/rycast-plugin-runtime`. Never hand-edit `plugins/rycast.d.ts`, `plugins/types/`, `plugins/plugin.schema.json`, `crates/rycast-plugin-spec/docs/api.md` or `crates/rycast-plugin-spec/src/generated.rs`.
- Convention: keep personal paths, hostnames and credentials out of code, scripts and commits.

## Reference apps

Rycast is not chasing Raycast feature parity. For how a launcher feature should behave and stay fast, read [Tinycast](https://github.com/abue-ammar/tinycast) (`Tinycast/Features/<Feature>/`, Swift) and [`docs/roadmap.md`](docs/roadmap.md).

- **Cite it:** when behaviour follows Tinycast or Raycast, cite the file or doc in a comment at the site (e.g. `Tinycast/Features/Launcher/...`).
- **Don't copy bugs or platform limits:** keep a difference where theirs is plainly a bug or macOS-only, and say so in a comment.

## Drivable from the CLI

Every user-facing action is also a `rycast <command>` (after Anomaly's Spaceman `ctl` and Hex control CLIs). See [`docs/cli.md`](docs/cli.md). The same commands are Quick AI's tools and plugins' `Rycast.Run(command, args)`: one table, three spellings.

- **New action, new command:** add a `Command` variant (its wire name is the CLI's words dotted, `hotkeys.bind`) and its `name` in `crates/rycast-control/src/proto.rs`, a row in `table.rs` (CLI usage, and whether Quick AI and plugins may send it: read, act or hidden) and a parse arm in `cli.rs`, and answer it in `apps/desktop/src/control/` by calling the same function the UI calls. Never a second implementation for the CLI, a tool or a plugin. Then `cargo run -p rycast-control -- --write` and `cargo run -p rycast-plugin-spec -- --write` (the command's TypeScript for plugins).
- **Two layers for plugins:** an OS capability (clipboard, selection, HTTP, files, processes) is a plugin service with its own permission; anything Rycast itself does is a command plugins reach through `Rycast.Run`. Never both: a service that repeats a command (or the reverse) goes.
- Anything reachable by an action id (`app:`, `cmd:`, `plugin:`, `item:`, `file:<path>`, `ask:<mcp server>`) already runs through `rycast run <id>`, so a new built-in or plugin command needs no new control command.
- Breaking a `Command` or `Reply` bumps `CONTROL_VERSION`. Secrets never cross the socket.
- Drive the live app instead of screenshots where you can: `rycast open term`, `rycast launcher`, `rycast pick 1`, `rycast submit`, `rycast --json status`.

## Speed

A launcher is judged in milliseconds. The summon-to-first-frame path and every keystroke's search are budgets, not afterthoughts:

- Nothing blocks the UI thread: indexing, icon loading and plugin I/O run off-thread and arrive as events.
- `rycast-search` and `rycast-calc` stay headless and are built at `opt-level = 3` even in dev; `rycast-search` stays allocation-light.
- Measure before and after a change that touches these paths (Rune prints frame timings for `--snap` runs) and put the numbers in the commit message.
- `perf/rycast.bench.ts` measures launch, summon, per-keystroke search and idle cost with [strobe](https://github.com/anomalyco/strobe) (`strobe.json` holds the app profile): `bunx @hona/strobe bench perf/rycast.bench.ts --head . --check --runs 10` for numbers, `--base origin/main --head .` for a before/after verdict.

## Explicit state machines

No implicit state machines. Any behaviour with modes or phases is an explicit state machine: summon and dismiss, search and selection, plugin load and reload, indexing, permissions, popovers and dialogs, request and retry.

- **No encoded state:** don't encode state in combinations of `bool`s, `Option`s, timestamps, counters or `pending`/`loading` flags.
- **Shape:**
  - One `enum` whose variants carry only the data valid in that state, so illegal states can't be represented.
  - One transition function, `step(&mut State, Event) -> Effects`. Effects (I/O, timers, window moves, focus) are returned for the caller to run, not performed inside the transition.
  - Timers and async completions arrive as events.
- **Example:** `apps/desktop/src/launcher/mod.rs` (`Phase`, `Event`, `Effect`, `step`).
- **Touched code:** if you touch code that contains an implicit state machine, convert it in the same change.
