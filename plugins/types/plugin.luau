--!strict
-- Generated from crates/rycast-plugin-spec/contract.json by `cargo run -p rycast-plugin-spec -- --write`. Do not edit.
-- Contract 0.1. Plugins load it as `require("@rycast/plugin")`.

-- A command the launcher lists and runs.
export type CommandSpec = {
    -- Unique within the plugin. The launcher's id for it is `<plugin id>.<id>`.
    id: string,
    -- What the launcher lists.
    title: string,
    -- A quiet detail beside the title.
    subtitle: string?,
    -- Extra words the search field matches.
    keywords: { string }?,
    -- Runs when the command is picked.
    run: () -> (),
}

-- Writes to the host's log, prefixed with the plugin's id.
export type Log = {
    -- An informational line.
    Info: (self: Log, message: string) -> (),
    -- A warning.
    Warn: (self: Log, message: string) -> (),
}

-- What a plugin's setup function receives.
export type Context = {
    -- Returns a host service by name. A typo in the name is a type error.
    GetService: ((self: Context, name: "Log") -> Log),
    -- Adds a command to the launcher. The host withdraws it when the plugin unloads.
    AddCommand: (self: Context, spec: CommandSpec) -> (),
}

-- A plugin definition, as `defineLauncher` returns it. Return it from the entry module.
export type Definition = {
    kind: "launcher",
    setup: (ctx: Context) -> (),
}

local plugin = {}

plugin.contract = "0.1"

-- Defines a plugin. `setup` runs once when the plugin loads; everything it adds through `ctx`
-- is withdrawn when the plugin unloads or reloads.
function plugin.defineLauncher(setup: (ctx: Context) -> ()): Definition
    return { kind = "launcher", setup = setup }
end

return plugin
