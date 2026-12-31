# Blood Type

> [!CAUTION]
> **This is experimental personal software.** I build it for myself. You are free to use it, but I make no guarantees or promises about anything: it may break or change at any time, and there may be no support or fixes. Use it at your own risk.

A fast keyboard launcher for macOS, with Linux support in progress, in the spirit of Raycast, written in [Blood](https://github.com/anomalyco/blood) and extended with JavaScript plugins that run on [Psychoscript](https://github.com/anomalyco/psychoscript).

Press **⌥Space** to summon the panel, type to search, **↵** to run, **esc** to clear the search (again to dismiss). **⌘K** lists everything the picked row can do. Hold **⌘** for a moment to see **⌘1** to **⌘9** beside the first nine results; that chord opens one without moving to it.

It finds apps, files and commands, answers math, units, dates and currencies as you type, and comes with plugins for clipboard history, screenshots, emoji, snippets, quicklinks, scripts, open windows and window layouts, bookmarks and history, focus sessions, your calendar, system actions and the pages of System Settings. Files are found through an index of its own, without Spotlight, a few milliseconds after each key even among a million; also by what they are about, asked in plain words ("the pdf about my lease from last spring"), with an 8 MB word model that stays on your computer, once you turn it on in Search Files. Notes float over your work, and widgets show what is next, the weather, the battery and more. On a Mac, text selected in any app can be handed over from its Services menu. **Caffeinate** keeps the computer awake. Quick AI answers through your own [OpenCode](https://opencode.ai), and can use the launcher itself; Claude Code, Codex or Antigravity can answer instead. AI commands rewrite or explain the text you selected, automations ask on a schedule, and dictation writes down what you say on your own computer. The tools of your MCP servers there run from the launcher too, with no model (**Search MCP Tools**, or `@linear`). An answer that used them can be kept as a command (⌘K → **Save as Command**), which can have the model answer again from fresh data.

## Install on a Mac

You need Apple Silicon and macOS 26 or later. With [Homebrew](https://brew.sh):

```sh
brew install --cask ryanmiville/tap/blood-type
```

That puts `Blood Type.app` in `/Applications` and the `bloodtype` command on your `PATH`. Open the app once to start it. To update, run `brew update && brew upgrade --cask blood-type`; to remove it, `brew uninstall --cask blood-type` (with `--zap`, your settings go too).

### Or build it from source

This also needs the Xcode Command Line Tools (`xcode-select --install`).

```sh
# Blood, once
curl -fsSLO https://github.com/anomalyco/blood/raw/HEAD/tools/install/install.sh
sh install.sh --version 0.0.22
export PATH="$HOME/.blood/bin:$PATH"

# Blood Type
git clone https://github.com/ryanmiville/bloodtype
cd bloodtype
scripts/build-app.sh --install
```

That builds `Blood Type.app`, puts it in `/Applications`, links the `bloodtype` command and opens the app. To update, run `git pull && scripts/build-app.sh --install`. Add `--demos` to include the demo plugins. Keep one copy or the other: before switching to Homebrew, quit Blood Type and delete the app and the `bloodtype` link. Your settings stay.

### Permissions

macOS asks for System & App Protection Override (called Accessibility before macOS 27.3) and Input Monitoring when something first needs them: pasting, text expansion, window management, the Hyper Key. Grant them to **Blood Type**, not your terminal. Builds are signed ad hoc unless your keychain has the certificate `scripts/signing-cert.sh` makes, and macOS forgets those permissions at each ad hoc build, Homebrew's included. The old switches stay on in System Settings but do nothing, so after a Homebrew upgrade run `scripts/clear-permissions.sh`: it clears every permission Blood Type has, and macOS asks again. `scripts/build-app.sh --install` does it for you.

Some of the macOS side has not been tried on a Mac yet: [`docs/mac-check.md`](docs/mac-check.md) lists what.

## On Linux and Bazzite

This fork adds Wayland-native support, aimed at [Bazzite](https://bazzite.gg) with KDE Plasma: global hotkeys, pasting, windows and system actions through the desktop's own services and tools. GNOME gets the hotkeys too. On Linux the default summon chord is **Ctrl+Shift+Space** (Alt+Space belongs to KRunner and GNOME's window menu). It has been built, installed and used on Bazzite with Plasma; some of it nobody has tried yet. After building on Linux, this installs it into `~/.local`, never touching `/usr`:

```sh
scripts/install-linux.sh
```

[`docs/linux.md`](docs/linux.md) has the build steps, what each feature needs on Plasma, GNOME and X11, what has been seen to work and what is still to try.

## Drive it from the command line

Every launcher action is also a command:

```sh
bloodtype open term          # summon the launcher with "term" typed
bloodtype search slack       # rank as one keystroke does, without opening it
bloodtype run app:com.apple.Safari
bloodtype hotkeys bind plugin:emoji.search cmd+ctrl+space
bloodtype --json status      # any command answers JSON with --json
```

All of them: [`docs/cli.md`](docs/cli.md) or `bloodtype help`.

## Write a plugin

A plugin is a folder with a `plugin.toml` and some JavaScript. Yours go in `~/Library/Application Support/Blood Type/plugins/<id>/`, and **Reload Extensions** picks up edits. Or ask Quick AI to write one.

Start with [writing a plugin](docs/writing-a-plugin.md); the [API reference](docs/api.md) has every service. [`plugins/quicklinks`](plugins/quicklinks) is a small, complete example. On Linux the folder is `~/.config/bloodtype/plugins/<id>/`.

**Raycast Store**, a command in the launcher, browses Raycast's extensions and installs them. It needs [Bun](https://bun.sh). One that fits becomes an ordinary plugin; one that needs more of Node runs in Bun, outside the sandbox, and the store says so first. [`docs/raycast.md`](docs/raycast.md) says what works. [`docs/raycast-comparison.md`](docs/raycast-comparison.md) sets Blood Type next to Raycast itself.

## Make it look different

The windows are Liquid Glass on macOS, and blurred glass on Plasma. Settings → Appearance has the built-in themes and an editor. A theme is a TOML file of colours, shapes and type, and can put WGSL shaders and effects on any part of the window: [`docs/themes.md`](docs/themes.md).

## Work on it

```sh
scripts/deps.sh                                  # Blood's own packages, into pkg/
blood check app
blood test libs/launcher                         # or any other package
blood build bloodtype.main -o build/bloodtype
build/bloodtype --resources resources            # run it
build/bloodtype --resources resources --snap out.png --scene open   # draw it into a file
```

[`AGENTS.md`](AGENTS.md) has the rules and [`ARCHITECTURE.md`](ARCHITECTURE.md) where code goes. Run `scripts/guardrails.sh` and `scripts/complexity.sh` before pushing. It also builds and runs on Linux, which is how it is developed without a Mac at hand: that needs Clang 19 (`BLOOD_CC=clang-19`), a Vulkan driver, wgpu-native, and the Wayland, XCB and HarfBuzz development packages ([`docs/linux.md`](docs/linux.md) names them for Fedora).

## License

[MIT](LICENSE). What others made is under licences as free, kept beside it:

- [`libs/search/readings.blood`](libs/search/ANY-ASCII-LICENSE) holds [any_ascii](https://github.com/anyascii/anyascii)'s table of how other scripts read in Latin letters (ISC).
- [`looks/fx`](looks/fx/LICENSE) holds rune-fx's shaders, and [`libs/fx`](libs/fx) its other half (MIT).
- How a file search is read ([`libs/os/files.blood`](libs/os/NANOLIGHT-LICENSE), [`libs/launcher/lookup.blood`](libs/launcher/lookup.blood)) follows [Nanolight](https://github.com/justrach/nanolight) (MIT).
- The word model that finds files by what they are about ([`resources/meaning`](resources/meaning/LICENSE)) is [Minish](https://github.com/MinishLab/model2vec)'s blink-8M-int8 (MIT).
- Icons are [Lucide](https://lucide.dev) ([ISC](resources/lucide/LICENSE), some MIT from Feather), fonts are under the [SIL Open Font License](resources/fonts), the marks of Google's apps ([`resources/brands`](resources/brands)) are from [Simple Icons](https://simpleicons.org) (CC0; the trademarks are Google's), and emoji data under the [Unicode License](plugins/emoji/UNICODE-LICENSE.txt).
