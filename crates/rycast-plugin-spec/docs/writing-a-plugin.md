# Writing a plugin

A Rycast plugin is a folder of CommonJS JavaScript and a `plugin.toml`. It runs on [Psychoscript](https://github.com/anomalyco/psychoscript), Anomaly's sandboxed JavaScript interpreter written in Rust, the same way opencode-rune's plugins do. There is nothing to build: debug builds load the source from `plugins/`, and **Reload Plugins** picks up an edit. The full API is in the [reference](api.md).

```mermaid
flowchart LR
  subgraph Folder["plugins/&lt;id&gt;/"]
    TOML["plugin.toml"]
    INIT["init.js<br/>entry"]
    MOD["*.js<br/>local modules"]
  end
  INIT -->|"ctx.Add*"| HOST["Host: launcher commands,<br/>services"]
  INIT -->|"require('./…')"| MOD
  INIT -->|"require('@rycast/plugin')"| SPEC["host module,<br/>typed by plugins/rycast.d.ts"]
```

## 1. Lay out the folder

```sh
scripts/new-feature.sh plugin session-timer "Session Timer"
```

```toml
#:schema ../plugin.schema.json
id = "session-timer"
name = "Session Timer"
version = "0.1.0"
contract = "0.1"
description = "Start and stop a focus timer"
entry = "init.js"
```

- `id` must equal the folder name (lowercase kebab-case).
- `contract` names the [contract version](api.md#versioning) the plugin targets.
- `entry` defaults to `init.js`.

## 2. Define the plugin

```js
const plugin = require("@rycast/plugin");
const format = require("./format");

module.exports = plugin.defineLauncher((ctx) => {
    const Log = ctx.GetService("Log");

    ctx.AddCommand({
        id: "start",
        title: "Start Focus Timer",
        keywords: ["pomodoro"],
        run() {
            Log.Info(format.started());
        },
    });
});
```

- Modules are CommonJS: `require` and `module.exports`, never ESM `import` / `export` (`scripts/guardrails.sh` checks it).
- `ctx.GetService("Name")` returns a typed [service](api.md#services). A typo in the name is a type error.
- Each `ctx.Add*` call adds a [contribution](api.md#contributions). The host withdraws it when the plugin unloads or reloads.
- `require` resolves `@rycast/plugin`, Rune's `@rune/ui` and `@rune/signal`, and the plugin's own modules (`./format` or `@self/format`). Nothing else.
- `run` may be `async`: Promises, `setTimeout` and `setInterval` run on the app's frame clock.

## 3. The sandbox

Each plugin runs in its own Psychoscript VM with no file system, network, process or timer access of its own, a CPU-time budget per call (250 ms) and a memory cap. Everything a plugin can do comes through `ctx` and its services, so the contract is the complete list of capabilities.

## 4. Editor setup

`plugins/tsconfig.json` and the generated `plugins/rycast.d.ts` give VS Code (or any TypeScript language server) completion and type errors in plain `.js` files. Check every plugin at once:

```sh
npx -p typescript tsc --noEmit -p plugins/tsconfig.json
```
