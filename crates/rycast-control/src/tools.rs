//! Quick AI's tools: every row of [`crate::table::COMMANDS`] that Quick AI is offered, as an MCP
//! tool (`hotkeys.bind` is the `hotkeys_bind` tool) with a JSON Schema built from its params.

use serde_json::{Map, Value, json};

use crate::proto::{Command, Policy};
use crate::table::{COMMANDS, Def, ParamKind};

/// A command's tool name.
pub fn tool_name(command: &str) -> String {
    command.replace(['.', '-'], "_")
}

/// What the tool's description says (every tool has one: `--check`); a command that isn't a tool
/// shows its CLI line in `rycast ai tools`.
pub fn description(def: &Def) -> &'static str {
    if def.tool.is_empty() { def.about } else { def.tool }
}

/// Every command Quick AI is offered.
pub fn offered() -> impl Iterator<Item = &'static Def> {
    COMMANDS.iter().filter(|d| d.ai != Policy::Hidden)
}

/// The JSON Schema of a tool's arguments.
pub fn schema(def: &Def) -> Value {
    let mut properties = Map::new();
    for param in def.params {
        let mut prop = match param.kind {
            ParamKind::Text => json!({ "type": "string" }),
            ParamKind::Number => json!({ "type": "integer", "minimum": 0 }),
            ParamKind::Bool => json!({ "type": "boolean" }),
            ParamKind::Json => json!({}),
        };
        prop["description"] = Value::String(param.about.to_owned());
        properties.insert(param.name.to_owned(), prop);
    }
    let required: Vec<&str> = def.params.iter().filter(|p| p.required).map(|p| p.name).collect();
    json!({ "type": "object", "properties": properties, "required": required, "additionalProperties": false })
}

/// The command a tool call asks for. Refuses commands Quick AI isn't offered, and unknown tools.
pub fn command(tool: &str, arguments: &Value) -> Result<Command, String> {
    let def = offered().find(|d| tool_name(d.name) == tool).ok_or_else(|| format!("unknown tool {tool}"))?;
    crate::table::command(def.name, arguments)
}
