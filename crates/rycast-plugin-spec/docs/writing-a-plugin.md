# Writing a plugin

A Rycast plugin is a folder of `--!strict` Luau and a `plugin.toml`. There is nothing to compile: debug builds load the source from `plugins/`, and **Reload Plugins** picks up an edit. The full API is in the [reference](api.md).

```mermaid
flowchart LR
  subgraph Folder["plugins/&lt;id&gt;/"]
    TOML["plugin.toml"]
    INIT["init.luau<br/>entry"]
    MOD["*.luau<br/>local modules"]
  end
  INIT -->|"ctx:Add*"| HOST["Host: launcher commands,<br/>services"]
  INIT -->|"require('@self/…')"| MOD
  INIT -->|"require('@rycast/plugin')"| SPEC["generated from contract.json"]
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
```

- `id` must equal the folder name (lowercase kebab-case).
- `contract` names the [contract version](api.md#versioning) the plugin targets.
- `entry` defaults to `init.luau`.

## 2. Define the plugin

```luau
--!strict
local plugin = require("@rycast/plugin")
local format = require("@self/format")

return plugin.defineLauncher(function(ctx)
    local Log = ctx:GetService("Log")

    ctx:AddCommand({
        id = "start",
        title = "Start Focus Timer",
        keywords = { "pomodoro" },
        run = function()
            Log:Info(format.started())
        end,
    })
end)
```

- `ctx:GetService("Name")` returns a typed [service](api.md#services). A typo in the name is a type error under luau-lsp.
- Each `ctx:Add*` call adds a [contribution](api.md#contributions). The host withdraws it when the plugin unloads or reloads.
- `require` resolves `@rycast/<module>` (host modules) and `@self/<path>` (`<path>.luau` in the plugin folder). Nothing else.

## 3. The sandbox

Each plugin runs in its own Luau VM with Luau's sandbox on: globals and built-in libraries are read-only, and there is no `io`, `os.execute` or file access. Everything a plugin can do comes through `ctx` and its services, so the contract is the complete list of capabilities.

## 4. Editor setup

Install [luau-lsp](https://github.com/JohnnyMorganz/luau-lsp). `plugins/.luaurc` turns on strict mode and maps `@rycast` to `plugins/types/`, so completion and type errors work in every plugin.
