# Rycast

A fast keyboard launcher, in the spirit of Raycast, written in Rust on [Rune](https://github.com/anomalyco/rune) and extended with JavaScript plugins that run on [Psychoscript](https://github.com/anomalyco/psychoscript), a sandboxed JavaScript interpreter written in Rust.

Press **Alt+Space** to summon the panel, type to search, **Enter** to run, **Esc** to dismiss.

## Run it

```sh
scripts/dev-fast.sh                               # run (debug, fast to build)
scripts/dev-fast.sh --snap out.png --scene open   # render the open panel headless
cargo build --release -p rycast-desktop           # what ships: target/release/rycast
```

Linux needs `clang cmake pkg-config libfontconfig1-dev libxkbcommon-dev libwayland-dev libx11-dev libxcb1-dev libdbus-1-dev` (and a Vulkan driver, `mesa-vulkan-drivers` on a machine without a GPU).

## Drive it from the command line

With Rycast running, every launcher action is a command. Put the binary on your `PATH` (`ln -sf "$PWD/target/release/rycast" ~/.local/bin/rycast`), then:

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

[MIT](LICENSE)
