//! Save as Command: the Code Mode program a Quick AI answer ran becomes a launcher command that
//! runs it again with no model (Ryan, Dec 11). The AI writes the code once; Rycast reruns it.
//!
//! The programs live in one user plugin Rycast writes, `saved-commands`, one command and one
//! `programs/<id>.js` each, so they are ordinary plugins the user can read, edit or delete. A
//! program's `tools.<server>.<tool>(…)` calls go to `MCP.Call` (through OpenCode, `ai::bridge`)
//! and its `tools.rycast.<tool>(…)` calls to `Rycast.Run`. As OpenCode's code automations do
//! (`packages/schema/src/automation.ts` `CodeAction`), the tools a program calls are read from its
//! text when it's saved, and saving grants the plugin `mcp` and `rycast`, so a run never asks.

use std::collections::BTreeMap;

use rune::Tx;
use rycast_control::proto::{ErrorCode, GrantChoice, Policy, Reply};
use serde::{Deserialize, Serialize};

use super::state;
use crate::App;

/// The plugin the saved commands live in.
pub const PLUGIN: &str = "saved-commands";
/// Every saved program, the source the plugin's files are written from.
const PROGRAMS: rycast_store::Doc<Vec<Program>> = rycast_store::Doc::new("saved-programs");

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Program {
    pub id: String,
    pub title: String,
    /// The question whose answer ran it.
    pub question: String,
    pub code: String,
    pub saved_ms: u64,
}

/// A tool a program calls, and what answers it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Callee {
    /// `tools.<server>.<tool>`: an MCP tool, through OpenCode.
    Mcp { server: String, tool: String },
    /// `tools.rycast.<tool>`: one of Rycast's own commands.
    Rycast { tool: String, command: &'static str },
}

/// Saves the program answer `turn` ran (from 1; the last answer that ran one without it) as a
/// command called `title` (its question without it). Answers with the new command's action id.
pub fn save(s: &mut App, turn: Option<usize>, title: Option<String>, tx: &mut Tx) -> Reply {
    let chat = &state(s).m.chat;
    let found = match turn {
        Some(n) => n.checked_sub(1).and_then(|i| chat.turns.get(i)).and_then(|t| t.reply.program().map(|p| (t, p))),
        None => chat.turns.iter().rev().find_map(|t| t.reply.program().map(|p| (t, p))),
    };
    let Some((turn, code)) = found else {
        return Reply::error(ErrorCode::NotFound, "no answer here ran a Code Mode program to save");
    };
    let code = code.to_owned();
    if let Err(why) = callees(&code) {
        return Reply::error(ErrorCode::Invalid, why);
    }
    let question = turn.prompt.clone();
    let title = title.filter(|t| !t.trim().is_empty()).unwrap_or_else(|| capitalized(&one_line(&question, 60)));
    let store = super::history::store(s);
    let mut programs = store.read(&PROGRAMS);
    let id = unique_id(&title, &programs);
    programs.push(Program { id: id.clone(), title: title.clone(), question, code, saved_ms: rycast_platform::wall_ms() });
    let files = match plugin_files(&programs) {
        Ok(files) => files,
        Err(why) => return Reply::error(ErrorCode::Invalid, why),
    };
    let saved = crate::plugin_host::authoring::save(s, PLUGIN, files);
    if let Reply::Error { .. } = saved {
        return saved;
    }
    store.write(&PROGRAMS, &programs);
    // Saving it is the user's yes: the command never stops to ask.
    for permission in ["mcp", "rycast"] {
        crate::control::prefs::set_permission(s, PLUGIN, permission, GrantChoice::Allow, tx);
    }
    let action = format!("plugin:{PLUGIN}.{id}");
    // Reloading plugins went back to root search: show the new command there, picked.
    crate::control::launcher::set_query(s, &title, tx);
    crate::plugin_host::toast(s, format!("Saved “{title}” as a command"));
    Reply::done(action)
}

/// The tools `code` calls, or why it can't run outside OpenCode's Code Mode.
fn callees(code: &str) -> Result<Vec<Callee>, String> {
    // Code Mode globals Rycast doesn't have, and calls it can't see from the text.
    for (needle, what) in [("tools[", "looks tools up by a computed name"), ("opencode://", "calls OpenCode's own API"), ("fetch(", "uses fetch"), ("agent(", "starts an agent"), ("llm(", "asks a model")] {
        if code.contains(needle) {
            return Err(format!("this program {what}, which a saved command can't do"));
        }
    }
    if global_call(code, "search") {
        return Err("this program looks tools up with search(), which a saved command can't do".into());
    }
    let mut found = Vec::new();
    let mut rest = code;
    while let Some(at) = rest.find("tools.") {
        let before = rest[..at].chars().last();
        rest = &rest[at + "tools.".len()..];
        if before.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$' || c == '.') {
            continue;
        }
        let ident = |s: &str| s.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '$').collect::<String>();
        let server = ident(rest);
        let Some(after) = rest[server.len()..].strip_prefix('.') else { continue };
        let tool = ident(after);
        if server.is_empty() || tool.is_empty() {
            continue;
        }
        let callee = if server == rycast_ai::servers::RYCAST {
            let def = rycast_control::table::COMMANDS.iter().find(|d| rycast_control::tools::tool_name(d.name) == tool).ok_or_else(|| format!("Rycast has no tool {tool}"))?;
            if def.plugin == Policy::Hidden {
                return Err(format!("Rycast's {tool} can't run from a command"));
            }
            Callee::Rycast { tool, command: def.name }
        } else {
            Callee::Mcp { server, tool }
        };
        if !found.contains(&callee) {
            found.push(callee);
        }
    }
    if found.is_empty() {
        return Err("this program calls no tools, so there's nothing to rerun".into());
    }
    found.sort();
    Ok(found)
}

/// Whether `code` calls a global `name(…)` (not a method `x.name(…)`).
fn global_call(code: &str, name: &str) -> bool {
    code.match_indices(name).any(|(i, _)| {
        let before = code[..i].chars().last();
        let after = code[i + name.len()..].trim_start();
        after.starts_with('(') && !before.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$' || c == '.')
    })
}

/// The plugin's files for every saved program.
fn plugin_files(programs: &[Program]) -> Result<BTreeMap<String, String>, String> {
    let mut files = BTreeMap::new();
    files.insert(
        "plugin.toml".to_owned(),
        format!(
            "id = \"{PLUGIN}\"\nname = \"Saved Commands\"\nversion = \"0.1.0\"\ncontract = \"{}\"\ndescription = \"Code Mode programs saved from Quick AI answers, rerun with no model.\"\npermissions = [\"mcp\", \"rycast\"]\n",
            rycast_plugin_spec::CONTRACT
        ),
    );
    let mut init = String::from(
        "// Written by Rycast (Quick AI → ⌘K → Save as Command) and rewritten on every save: edit the\n// programs in programs/, not this file.\nconst plugin = require(\"@rycast/plugin\");\n",
    );
    for p in programs {
        init.push_str(&format!("const {} = require(\"./programs/{}.js\");\n", var(&p.id), p.id));
    }
    init.push_str(concat!(
        "\nmodule.exports = plugin.defineLauncher((ctx) => {\n",
        "    const MCP = ctx.GetService(\"MCP\");\n",
        "    const Rycast = ctx.GetService(\"Rycast\");\n",
        "    const mcp = (server, tool) => (args) => MCP.Call(server, tool, args ?? {});\n",
        "    const run = (command) => (args) => Rycast.Run(command, args ?? {});\n",
        "    const shown = (result) =>\n",
        "        typeof result === \"string\" ? result\n",
        "        : result == null ? \"Done.\"\n",
        "        : Array.isArray(result) && result.every((r) => typeof r === \"string\") ? result.map((r) => \"- \" + r).join(\"\\n\")\n",
        "        : \"```json\\n\" + JSON.stringify(result, null, 2) + \"\\n```\";\n",
        "    ctx.AddView({ id: \"result\", title: \"Saved Command\", hidden: true, render: (props) => ({ kind: \"detail\", markdown: `# ${props.title}\\n\\n${props.markdown}` }) });\n",
        "    const add = (id, title, subtitle, program, tools) =>\n",
        "        ctx.AddCommand({ id, title, subtitle, icon: \"✦\", keywords: [\"saved\"], run: async () => ({ push: \"result\", props: { title, markdown: shown(await program(tools)) } }) });\n",
    ));
    for p in programs {
        let callees = callees(&p.code)?;
        let mut servers: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for c in &callees {
            let (server, entry) = match c {
                Callee::Mcp { server, tool } => (server.clone(), format!("{tool}: mcp({}, {})", js(server), js(tool))),
                Callee::Rycast { tool, command } => (rycast_ai::servers::RYCAST.to_owned(), format!("{tool}: run({})", js(command))),
            };
            servers.entry(server).or_default().push(entry);
        }
        let tools: Vec<String> = servers.into_iter().map(|(server, entries)| format!("{server}: {{ {} }}", entries.join(", "))).collect();
        let subtitle = format!("Saved from “{}”", one_line(&p.question, 50));
        init.push_str(&format!("    add({}, {}, {}, {}, {{ {} }});\n", js(&p.id), js(&p.title), js(&subtitle), var(&p.id), tools.join(", ")));
        files.insert(format!("programs/{}.js", p.id), program_file(p));
    }
    init.push_str("});\n");
    files.insert("init.js".to_owned(), init);
    Ok(files)
}

/// One program as a module: Code Mode's top-level code inside an async function of `tools`.
fn program_file(p: &Program) -> String {
    format!(
        "// {}\n// Saved from Quick AI: {}\n// Runs with no model: tools.<server>.<tool>(…) goes to that MCP server through OpenCode.\nmodule.exports = async (tools) => {{\n{}\n}};\n",
        p.title,
        one_line(&p.question, 200),
        returning(&p.code)
    )
}

/// Code Mode returns a program's last top-level expression when it has no `return` (as a REPL
/// does); a function doesn't, so that expression gets one. A top-level line is one with no
/// indentation, which is how models write Code Mode programs.
fn returning(code: &str) -> String {
    let lines: Vec<&str> = code.trim_end().lines().collect();
    let top = |l: &str| !l.is_empty() && !l.starts_with(char::is_whitespace);
    if lines.iter().any(|l| top(l) && l.starts_with("return")) {
        return code.trim_end().to_owned();
    }
    let statement = ["const ", "let ", "var ", "if ", "if(", "for ", "for(", "while", "function", "class ", "try", "switch", "do ", "throw ", "//", "}", ")", "]"];
    let last = lines.iter().rposition(|l| top(l));
    let mut out: Vec<String> = lines.iter().map(|l| (*l).to_owned()).collect();
    if let Some(i) = last
        && !statement.iter().any(|k| lines[i].starts_with(k))
    {
        out[i] = format!("return {}", lines[i]);
    }
    out.join("\n")
}

fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

fn one_line(text: &str, max: usize) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= max { line } else { format!("{}…", line.chars().take(max - 1).collect::<String>().trim_end()) }
}

/// A command id from `title`, unlike any saved one.
fn unique_id(title: &str, programs: &[Program]) -> String {
    let mut base: String = title.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    base = base.split('-').filter(|p| !p.is_empty()).take(6).collect::<Vec<_>>().join("-");
    if base.is_empty() || !base.starts_with(|c: char| c.is_ascii_lowercase()) {
        base = format!("program-{base}").trim_end_matches('-').to_owned();
    }
    let mut id = base.clone();
    let mut n = 2;
    while programs.iter().any(|p| p.id == id) {
        id = format!("{base}-{n}");
        n += 1;
    }
    id
}

fn var(id: &str) -> String {
    format!("p_{}", id.replace('-', "_"))
}

fn js(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_default()
}
