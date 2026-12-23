# Blood Type

[Rycast](../README.md) rewritten in [Blood](https://github.com/anomalyco/blood). It lives beside the Rust app and
shares nothing with it at run time: its own name (Blood Type), bundle id, data folder and command
(`bloodtype`). Its plugins, themes' format and icons come from the same files in this repository.

## Install from source on a Mac

Needs macOS 15 or later on Apple Silicon, and the Xcode Command Line Tools (`xcode-select --install`).

```sh
# Blood itself, once
curl -fsSLO https://github.com/anomalyco/blood/raw/HEAD/tools/install/install.sh
sh install.sh --version 0.0.19
export PATH="$HOME/.blood/bin:$PATH"

# in this repository
blood/scripts/build-app.sh --install
```

That builds `Blood Type.app`, puts it in `/Applications`, links `bloodtype` and opens the app.
Run the last line again to update. An installed Rycast Blood, the app's first name, is replaced:
its settings move over, and macOS asks for its permissions again. Both apps summon with ⌥Space until you change one:
`bloodtype hotkeys bind launcher.summon ctrl+alt+space`.

What has not been tried on a Mac yet is listed in [`docs/mac-check.md`](docs/mac-check.md).

## Layout

- `libs/`: headless engines (`search`, `calc`, `catalog`, `launcher`, `control`, `plugins`, `views`,
  `ai`, `os`, `store`, `platform`) and `kit`, the look.
- `app/`: the app: a pure `update`, the view, and workers for anything that waits.
- `patches/`, `scripts/deps.sh`: Blood's own packages, copied to `pkg/` (not in git) and patched.

`blood check app`, `blood test libs/<name>`, `blood build rycast.main -o build/rycast`. The state
machines are model checked in these tests, so the Rust app's "no tests" rule doesn't cover `blood/`.
