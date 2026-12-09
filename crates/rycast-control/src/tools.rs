//! The control commands Quick AI hands OpenCode as tools.
//!
//! Every [`Command`] has a row in [`TOOLS`] (`--check` fails otherwise), so a new command is
//! a deliberate choice: a tool that reads, a tool that acts, or hidden. A tool's arguments are
//! the command's own fields, so `tools/call` deserializes straight into a [`Command`] and runs
//! through the same `control::answer` the CLI does: never a second implementation.
//!
//! Tool names use `_` (`hotkeys_list`), since Code Mode calls them as
//! `tools.rycast.hotkeys_list(...)`.

use serde_json::{Map, Value, json};

use crate::proto::{COMMAND_NAMES, Command, ToolPolicy};

/// One argument of a tool.
pub struct Param {
    pub name: &'static str,
    pub kind: ParamKind,
    pub required: bool,
    pub about: &'static str,
}

#[derive(Clone, Copy)]
pub enum ParamKind {
    Text,
    Number,
    /// Any JSON value.
    Json,
}

/// One command's tool row.
pub struct ToolDef {
    /// The command's [`Command::name`].
    pub command: &'static str,
    pub policy: ToolPolicy,
    pub about: &'static str,
    pub params: &'static [Param],
    /// Arguments that must deserialize to `command` (checked by `--check`).
    pub example: &'static str,
}

const fn p(name: &'static str, kind: ParamKind, required: bool, about: &'static str) -> Param {
    Param { name, kind, required, about }
}

const fn hidden(command: &'static str) -> ToolDef {
    ToolDef { command, policy: ToolPolicy::Hidden, about: "", params: &[], example: "" }
}

use ParamKind::{Json, Number, Text};
use ToolPolicy::{Act, Read};

pub const TOOLS: &[ToolDef] = &[
    ToolDef { command: "status", policy: Read, about: "What the running Rycast is doing: version, launcher phase, how many items are indexed, plugins and their errors.", params: &[], example: "{}" },
    ToolDef {
        command: "search",
        policy: Read,
        about: "Search everything the launcher can open (apps, commands, plugin items, quicklinks, files), ranked as the launcher ranks a typed query. Each result has an `action` id to pass to `run`.",
        params: &[p("query", Text, true, "What to search for, as a person would type it."), p("limit", Number, false, "At most this many results (default: all).")],
        example: r#"{"query":"term","limit":5}"#,
    },
    ToolDef {
        command: "calc",
        policy: Read,
        about: "Ask Rycast's calculator, as typing in the launcher does: arithmetic, units, currency, dates and time zones, and the phrases plugins add (`20% tip on 85 usd`). `explain` lists every reading it found, best first, to see why an answer came out as it did.",
        params: &[p("query", Text, true, "What to calculate, as a person would type it."), p("explain", Json, false, "true to list every reading.")],
        example: r#"{"query":"1 m to ft","explain":true}"#,
    },
    ToolDef {
        command: "actions",
        policy: Read,
        about: "Every action id Rycast knows (`app:` apps, `cmd:` built-in commands, `plugin:` plugin commands, `item:` plugin items), optionally only those starting with `prefix`.",
        params: &[p("prefix", Text, false, "Only ids starting with this, such as `cmd:` or `app:`.")],
        example: r#"{"prefix":"cmd:"}"#,
    },
    ToolDef {
        command: "run",
        policy: Act,
        about: "Run an action id, exactly as picking its row in the launcher does: open an app, run a command or plugin action, open a quicklink or file. Get ids from `search` or `actions`.",
        params: &[
            p("action", Text, true, "The action id, such as `app:Safari` or `cmd:settings.open`."),
            p("argument", Text, false, "Text for an item that takes some (a quicklink's {query})."),
            p("query", Text, false, "The search text the item was found with, for plugins that read it."),
        ],
        example: r#"{"action":"cmd:shell.rescan-apps"}"#,
    },
    ToolDef { command: "hotkeys-list", policy: Read, about: "Every hotkey: its chord, the action it runs, and its default.", params: &[], example: "{}" },
    ToolDef {
        command: "hotkeys-bind",
        policy: Act,
        about: "Bind a global hotkey to an action id.",
        params: &[p("action", Text, true, "The action id."), p("chord", Text, true, "Such as `alt+space` or `cmd+shift+v`.")],
        example: r#"{"action":"cmd:settings.open","chord":"cmd+comma"}"#,
    },
    ToolDef { command: "hotkeys-unbind", policy: Act, about: "Clear an action's hotkey.", params: &[p("action", Text, true, "The action id.")], example: r#"{"action":"cmd:settings.open"}"# },
    ToolDef { command: "hotkeys-reset", policy: Act, about: "Restore an action's default hotkey.", params: &[p("action", Text, true, "The action id.")], example: r#"{"action":"launcher.summon"}"# },
    ToolDef { command: "aliases-list", policy: Read, about: "Every alias (a short word that finds an action in the launcher).", params: &[], example: "{}" },
    ToolDef {
        command: "aliases-set",
        policy: Act,
        about: "Give an action an alias; an empty alias removes it.",
        params: &[p("action", Text, true, "The action id."), p("alias", Text, true, "The alias, or empty to remove it.")],
        example: r#"{"action":"cmd:settings.open","alias":"se"}"#,
    },
    ToolDef { command: "usage-reset", policy: Act, about: "Forget how often an action was used (its ranking boost), or every action's.", params: &[p("action", Text, false, "The action id; leave out for all.")], example: "{}" },
    ToolDef { command: "plugins-list", policy: Read, about: "Loaded plugins, their commands and the permissions they hold.", params: &[], example: "{}" },
    ToolDef { command: "plugins-reload", policy: Act, about: "Reload every plugin.", params: &[], example: "{}" },
    ToolDef {
        command: "plugin-save",
        policy: Act,
        about: "Create or replace one of the user's plugins: writes `files` as the whole plugin folder, reloads plugins, and reports whether it loaded, its errors (load and calculator), and the commands, calculator sets and fallbacks it added. Built-in plugin ids are refused: make a new plugin instead. Load the `rycast` skill first.",
        params: &[
            p("id", Text, true, "The plugin id: lowercase kebab-case, equal to `id` in plugin.toml."),
            p("files", Json, true, "Every file of the plugin, as an object from path in the folder (`plugin.toml`, `init.js`, `lib/table.js`) to its text. Replaces the folder: include unchanged files too."),
        ],
        example: r#"{"id":"kitchen","files":{"plugin.toml":"id = \"kitchen\"","init.js":""}}"#,
    },
    ToolDef { command: "plugin-files", policy: Read, about: "A plugin's source files (built-in or the user's), to read before changing a user plugin or as examples.", params: &[p("id", Text, true, "The plugin id.")], example: r#"{"id":"units"}"# },
    ToolDef { command: "plugin-log", policy: Read, about: "What a plugin logged (Log.Info/Warn), toasted and threw lately, oldest first; each plugin_save clears it. Read it after `run` to see what a command did or why it failed.", params: &[p("id", Text, true, "The plugin id.")], example: r#"{"id":"my-plugin"}"# },
    ToolDef { command: "plugin-delete", policy: Act, about: "Delete one of the user's plugins and reload. Built-in plugins can't be deleted.", params: &[p("id", Text, true, "The plugin id.")], example: r#"{"id":"kitchen"}"# },
    ToolDef { command: "prefs-list", policy: Read, about: "Every plugin preference and its value (secrets are never shown).", params: &[], example: "{}" },
    ToolDef {
        command: "prefs-set",
        policy: Act,
        about: "Set a plugin preference. Secrets can't be set this way.",
        params: &[p("plugin", Text, true, "The plugin id."), p("id", Text, true, "The preference id."), p("value", Json, true, "The new value (text, number, true/false).")],
        example: r#"{"plugin":"clipboard-history","id":"limit","value":200}"#,
    },
    ToolDef { command: "permissions-list", policy: Read, about: "Every plugin permission and whether the user allowed it.", params: &[], example: "{}" },
    ToolDef { command: "settings-open", policy: Act, about: "Open Rycast's Settings window, optionally on a tab.", params: &[p("tab", Text, false, "`general`, `hotkeys`, `extensions` or `aliases`.")], example: r#"{"tab":"hotkeys"}"# },
    ToolDef { command: "apps-rescan", policy: Act, about: "Rescan installed applications.", params: &[], example: "{}" },
    // The panel's own controls drive what the user is looking at, and Quick AI is in it.
    hidden("open"),
    hidden("hide"),
    hidden("toggle"),
    hidden("type"),
    hidden("pick"),
    hidden("submit"),
    hidden("back"),
    hidden("launcher"),
    // Answering plugin permissions is the user's call, in Settings.
    hidden("permissions-set"),
    hidden("login"),
    hidden("camera"),
    hidden("ai"),
    hidden("quit"),
];

/// A command's tool name.
pub fn tool_name(command: &str) -> String {
    command.replace('-', "_")
}

/// Every tool that isn't hidden.
pub fn offered() -> impl Iterator<Item = &'static ToolDef> {
    TOOLS.iter().filter(|t| t.policy != ToolPolicy::Hidden)
}

/// The JSON Schema of a tool's arguments.
pub fn schema(def: &ToolDef) -> Value {
    let mut properties = Map::new();
    for param in def.params {
        let mut prop = match param.kind {
            Text => json!({ "type": "string" }),
            Number => json!({ "type": "integer", "minimum": 0 }),
            Json => json!({}),
        };
        prop["description"] = Value::String(param.about.to_owned());
        properties.insert(param.name.to_owned(), prop);
    }
    let required: Vec<&str> = def.params.iter().filter(|p| p.required).map(|p| p.name).collect();
    json!({ "type": "object", "properties": properties, "required": required, "additionalProperties": false })
}

/// The command a tool call asks for. Refuses hidden commands and unknown tools.
pub fn command(tool: &str, arguments: &Value) -> Result<Command, String> {
    let def = offered().find(|t| tool_name(t.command) == tool).ok_or_else(|| format!("unknown tool {tool}"))?;
    let mut object = match arguments {
        Value::Object(map) => map.clone(),
        Value::Null => Map::new(),
        _ => return Err("arguments must be an object".into()),
    };
    object.insert("command".into(), Value::String(def.command.to_owned()));
    serde_json::from_value(Value::Object(object)).map_err(|e| format!("bad arguments for {tool}: {e}"))
}

/// Checks [`TOOLS`] against the protocol: every command has exactly one row, and every
/// offered tool's example deserializes to its command. Returns the problems.
pub fn check() -> Vec<String> {
    let mut problems = Vec::new();
    for name in COMMAND_NAMES {
        match TOOLS.iter().filter(|t| t.command == *name).count() {
            1 => {}
            0 => problems.push(format!("command `{name}` has no row in tools::TOOLS (read, act or hidden)")),
            _ => problems.push(format!("command `{name}` has more than one row in tools::TOOLS")),
        }
    }
    for def in offered() {
        let arguments: Value = serde_json::from_str(def.example).unwrap_or(Value::Null);
        match command(&tool_name(def.command), &arguments) {
            Ok(c) if c.name() == def.command => {}
            Ok(c) => problems.push(format!("tool `{}`'s example is `{}`", def.command, c.name())),
            Err(e) => problems.push(format!("tool `{}`'s example: {e}", def.command)),
        }
    }
    problems
}
