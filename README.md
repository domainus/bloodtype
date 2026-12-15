# Rycast

A fast keyboard launcher, in the spirit of Raycast, written in Rust on [Rune](https://github.com/anomalyco/rune) and extended with JavaScript plugins that run on [Psychoscript](https://github.com/anomalyco/psychoscript), a sandboxed JavaScript interpreter written in Rust.

Press **Alt+Space** to summon the panel, type to search, **Enter** to run, **Esc** to clear the search (again to dismiss). Hold **⌘** for a moment to see **⌘1** to **⌘9** beside the first nine results; that chord opens one without moving to it.

## Run it

```sh
scripts/dev-fast.sh                               # run (debug, fast to build)
scripts/dev-fast.sh --snap out.png --scene open   # render the open panel headless
cargo build --release -p rycast-desktop           # what ships: target/release/rycast
```

### Install on a Mac

```sh
apps/desktop/scripts/build-app.sh --install
```

This builds `Rycast.app` (an agent app: no Dock icon), signs it, quits any running Rycast, installs it in `/Applications`, links `rycast` onto your `PATH` and opens it. Grant **Rycast** (not your terminal) Accessibility and Input Monitoring in System Settings → Privacy & Security, and turn on **Launch at login** in Settings → General (or `rycast login on`). Releases are signed with the self-signed "Rycast Code Signing" certificate, so those grants survive `brew upgrade`. Import it once with `scripts/signing-cert.sh import rycast-signing.p12` and your own builds sign with it too, so they share the grants; without it they're signed ad hoc, which changes with every build, so macOS forgets the grants after each rebuild.

Or install the published build from the Homebrew tap: `brew install --cask ryanmiville/tap/rycast` (then `brew upgrade --cask rycast`). Remove a copy from `build-app.sh --install` first (`/Applications/Rycast.app` and the `rycast` link): they share a bundle identifier. Releases are manual: run the Release workflow (`gh workflow run release.yml`, never automatic), or `scripts/release.sh` on an Apple Silicon Mac from a clean, pushed `main`. Either builds and zips the app, publishes it as a release here and pushes the updated `Casks/rycast.rb` to `ryanmiville/homebrew-tap`.

Linux needs `clang cmake pkg-config libfontconfig1-dev libxkbcommon-dev libwayland-dev libx11-dev libxcb1-dev libdbus-1-dev` (and a Vulkan driver, `mesa-vulkan-drivers` on a machine without a GPU).

## Drive it from the command line

With Rycast running, every launcher action is a command. `build-app.sh --install` puts `rycast` on your `PATH`; otherwise link the binary yourself (`ln -sf "$PWD/target/release/rycast" ~/.local/bin/rycast`). Then:

```sh
rycast open term          # summon the launcher with "term" typed
rycast search slack       # rank as one keystroke does, without opening it
rycast run app:com.apple.Safari
rycast hotkeys bind plugin:emoji.search cmd+ctrl+space
rycast --json status      # any command answers JSON with --json
```

All commands: [`docs/cli.md`](docs/cli.md) or `rycast help`.

## Write a plugin

```sh
scripts/new-feature.sh plugin my-plugin "My Plugin"
```

That creates `plugins/my-plugin/`. Debug builds load plugins from the repository, so edit the JavaScript and run **Reload Plugins** from the launcher. Your own plugins go in `<config dir>/rycast/plugins/<id>/`. Start with [writing a plugin](crates/rycast-plugin-spec/docs/writing-a-plugin.md) and the [API reference](crates/rycast-plugin-spec/docs/api.md).

## Contributing

Read [`AGENTS.md`](AGENTS.md) (rules) and [`ARCHITECTURE.md`](ARCHITECTURE.md) (where code goes). Run `scripts/guardrails.sh` before pushing.

## License

[MIT](LICENSE), except `crates/rycast-search` (AGPL-3.0-or-later, its own `LICENSE`). Bundled icons are [Lucide](https://lucide.dev) under the ISC license (some MIT, from Feather): [`crates/rycast-ui/assets/lucide/LICENSE`](crates/rycast-ui/assets/lucide/LICENSE).
