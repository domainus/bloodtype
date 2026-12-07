# Fast builds

Rune is a large dependency; these keep the edit-compile-run loop short.

- **Plugins first.** A plugin change needs no Rust build: debug builds read `plugins/` from the repository. Run **Reload Plugins** from the launcher to pick it up.
- **`dev-fast` profile** (`scripts/dev-fast.sh`): no debug info, 64 codegen units. Dependencies build at `opt-level = 1` except the hot ones (`rune`, `rune-text`, `rycast-search`) at 3, so the dev app stays usable.
- **Leaf crates.** Put new Rust work in a `features/<id>` crate behind a `&mut dyn <Name>Host` boundary. Editing it rebuilds that crate and the app's link, not every feature.
- **`release-quick`** (`cargo build --profile release-quick -p rycast-desktop`): optimised in minutes, for timing a change before a full fat-LTO `release` build.
- **Headless checks.** `scripts/dev-fast.sh --snap out.png --scene open` renders a frame without a window and prints frame timings. Add scenes in `apps/desktop/src/shell/window.rs`.
