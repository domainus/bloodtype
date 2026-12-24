# Blood Type

`ryanmiville/bloodtype` is **Blood Type**, a fast keyboard launcher (a Raycast alternative) written in [Blood](https://github.com/anomalyco/blood) and extended with JavaScript plugins that run on [Psychoscript](https://github.com/anomalyco/psychoscript).

## Layout

[`ARCHITECTURE.md`](ARCHITECTURE.md) has each package, what it may reach, and "Where does it go?".

- **`plugins/`**: the built-in JavaScript plugins, and the default place for a new feature. A change here needs no build. Start one with `scripts/new-plugin.sh <id>`. The `demo-*` ones show off the contract: running with `--resources resources` has them, the packaged app only with `scripts/build-app.sh --demos`.
- **`libs/`**: headless engines, one package each (search, calculator, launcher, plugins, Quick AI, the OS layer…), and `kit`, the look.
- **`app/`**: the app itself: a pure `update`, the views, and workers for anything that waits.
- **`contract/`**: the plugin contract. TypeScript, docs and the app's own list of methods are generated from it.
- **`looks/`**: the shaders themes draw with, and the C and Metal side that hosts them.
- **`resources/`**: what ships in the app: fonts, icons, themes, the plugin runtime, Quick AI's skills.
- **`patches/`**, **`scripts/deps.sh`**: Blood's own packages, copied to `pkg/` (not in git) at a pinned release and patched. Never edit `pkg/` without saving the change as a patch.

## Working here

- **Before you write Blood:** read its skill, `skills/blood/SKILL.md` in `anomalyco/blood`, and the `errors` and `traps` references beside it. The compiler is pinned: 0.0.22.
- **The loop:** `scripts/deps.sh` once, then `blood check app`, `blood test libs/<name>`, `blood build bloodtype.main -o build/bloodtype`. On Linux, `export BLOOD_CC=clang-19` first.
- **Look at it:** `build/bloodtype --resources resources --snap out.png --scene open` draws a scene into a file. `--film 12` also saves the first 12 frames after the last step as `out.png-101.png` and on, to judge an animation by. `BLOODTYPE_HOME=/tmp/x` keeps a run out of your own settings. Then drive the running app with `bloodtype open term`, `bloodtype pick 1`, `bloodtype --json status`.
- **Before pushing:** `scripts/guardrails.sh` (files of at most 600 lines, no private strings, plugins well formed, generated files up to date) and `scripts/complexity.sh` (cyclomatic complexity: at most 20 for a new function, and the ones listed in `scripts/guardrails/complexity.json` may not get worse; `--update` lowers their numbers once they are simpler. Raise one by hand only when splitting would read worse, as with a flat `match`, and say why in the commit). After changing a plugin, also `npx -p typescript tsc --noEmit -p plugins/tsconfig.json`.
- **Tests** sit beside the code as `*_tests.blood`. State machines are model checked with `verify`: a new one gets its invariants checked over every reachable state. Prefer that to examples. How something looks is judged from a snap.
- **Changing the plugin contract:** edit `contract/contract.json` (and `contract/commands.d.ts` when a command's arguments or reply change), run `python3 scripts/gen-contract.py`, then implement it in `app/services.blood` or `resources/runtime.js`. Never edit a generated file by hand; each says so at its top.
- Keep personal paths, hostnames and credentials out of code, scripts and commits.
- GitHub Actions runs the checks in `.github/workflows` for pull requests and pushes to `main` by itself. Release and Publish are the exceptions. When a Homebrew build is wanted, start the Release workflow by hand; or build the zip on a Mac with `scripts/release.sh --zip`, put it on a throwaway branch and start Publish, which needs no Mac. Then the tap is updated by hand (`scripts/publish.sh` says how).

## The macOS code

Much of it is written without a Mac at hand, so take care where the compiler can't help:

- A null that C returns, takes or writes into a plain `Ref` stops the app. Anything that may be null, out parameters included, is an `Option<Ref>`. To check: `blood build bloodtype.main --emit ir --target aarch64-apple-darwin -o /tmp/mac.ll`, and `hnzero_` must not appear.
- What hasn't run on a Mac yet goes in [`docs/mac-check.md`](docs/mac-check.md), and comes off once someone has seen it work.
- macOS ties permissions to the bundle id and the signing certificate, and saved passwords to the keychain service name. Leave all three as they are.

## Drivable from the CLI

Every user-facing action is also a `bloodtype <command>` ([`docs/cli.md`](docs/cli.md)). The same commands are Quick AI's tools and plugins' `BloodType.Run(command, args)`: one table, three spellings.

- **New action, new command:** add it to `libs/control` (`command.blood`, a row in `table.blood` or `table_plugins.blood`, its CLI spelling in `cli.blood`), answer it in `app/answers.blood` (or the feature's own `*_answers.blood`) by calling what the UI calls, and run `python3 scripts/gen-contract.py`. Never a second implementation for the CLI, a tool or a plugin.
- **Two layers for plugins:** something the OS can do (clipboard, selection, HTTP, files) is a plugin service with its own permission; anything Blood Type itself does is a command, reached through `BloodType.Run`. Never both.
- Anything reachable by an action id (`app:`, `cmd:`, `plugin:`, `item:`, `file:<path>`, `ask:<server>`) already runs through `bloodtype run <id>`.
- The one exception: what reads the window in front (`window: true` commands, Ask About This Window) runs only by a person's pick or hotkey (`app/glance.blood`). Never give the CLI, a tool or a plugin a way to read the screen.
- Secrets never cross the socket, a command line or a log.

## Speed

A launcher is judged in milliseconds. The path from hotkey to first frame, and every keystroke's search, are budgets:

- Nothing blocks the UI: `update` performs no I/O. Whatever waits is a `Job` for a worker, and its answer arrives as a message.
- A hidden launcher uses no processor time.
- Measure before and after a change to these paths, and put the numbers in the commit message.

## Explicit state machines

Anything with modes or phases is one `enum` whose variants carry only what is valid in that state, and one transition function that returns its effects for the caller to run. Don't encode state in combinations of booleans, optionals, timestamps or `loading` flags. Timers and answers arrive as events. `libs/launcher/phase.blood` is the example. If you touch code with an implicit state machine, convert it in the same change.

## Reference apps

[Tinycast](https://github.com/abue-ammar/tinycast) (Swift) is the reference for how a launcher feature behaves and stays fast; matching Raycast feature for feature is not a goal. Where behaviour follows either, say so in a comment at the site. Don't copy their bugs.
