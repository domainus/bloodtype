# Plugin API reference

<!-- Generated from crates/rycast-plugin-spec/contract.json by `cargo run -p rycast-plugin-spec -- --write`. Do not edit. -->

Contract **0.1**. For a walkthrough, read [writing-a-plugin.md](writing-a-plugin.md).

## Versioning

- A plugin names the contract it targets in plugin.toml: `contract = "0.1"`.
- While the major version is 0, any minor version may change anything. From 1.0, minor versions only add: new optional fields, services, methods and contribution kinds. A plugin that targets 1.0 runs unchanged on every 1.x host.
- A host runs a plugin whose contract has the same major version (for 0.x, the same minor version). When the plugin targets a newer minor version than the host, the host still loads it and logs one warning.

## `plugin.toml`

| Key | Type | Required | Description |
|---|---|---|---|
| `id` | `string` | yes | Unique id, lowercase kebab-case. Matches the plugin's folder name. |
| `name` | `string` | yes | What the launcher shows as the plugin's name. |
| `version` | `string` | yes | The plugin's own semver version. |
| `contract` | `string` | yes | The contract version the plugin targets (MAJOR.MINOR). |
| `description` | `string` | no | One line on what the plugin does. |
| `entry` | `string` | no | The entry module, relative to the plugin folder. Defaults to `init.js`. |

## Contributions

| Method | Spec | Description |
|---|---|---|
| `ctx.AddCommand(spec)` | [`CommandSpec`](#commandspec) | Adds a command to the launcher. The host withdraws it when the plugin unloads. |

## Services

Get one with `ctx.GetService("Name")`.

### Log

Writes to the host's log, prefixed with the plugin's id.

| Method | Returns | Description |
|---|---|---|
| `Log.Info(message: string)` | `void` | An informational line. |
| `Log.Warn(message: string)` | `void` | A warning. |

## Types

### CommandSpec

A command the launcher lists and runs.

| Field | Type | Description |
|---|---|---|
| `id` | `string` | Unique within the plugin. The launcher's id for it is `<plugin id>.<id>`. |
| `title` | `string` | What the launcher lists. |
| `subtitle?` | `string` | A quiet detail beside the title. |
| `keywords?` | `string[]` | Extra words the search field matches. |
| `run` | `() => void \| Promise<void>` | Runs when the command is picked. |
