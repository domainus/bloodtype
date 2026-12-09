//! The `rycast` command line: parses arguments into a [`Command`], sends it to the running app
//! and prints the reply, as text or `--json`. Hand-parsed (as Spaceman's `ctl` is) to keep the
//! binary lean. [`COMMANDS`] is the one list of spellings: `rycast help` and `docs/cli.md` are
//! generated from it.

use std::fmt::Write as _;
use std::io::Write as _;

use crate::proto::{AiAction, AiDecision, CameraAction, Command, ErrorCode, GrantChoice, PrefType, Reply, Switch};

/// One CLI spelling.
pub struct Spec {
    /// The command's [`Command::name`].
    pub name: &'static str,
    pub usage: &'static str,
    pub about: &'static str,
    /// Arguments that must parse to `name` (checked by `--check`).
    pub example: &'static [&'static str],
}

const fn spec(name: &'static str, usage: &'static str, about: &'static str, example: &'static [&'static str]) -> Spec {
    Spec { name, usage, about, example }
}

pub const COMMANDS: &[Spec] = &[
    spec("status", "status", "what the running Rycast is doing", &["status"]),
    spec("open", "open [QUERY...]", "summon the launcher, with QUERY typed in", &["open", "term"]),
    spec("hide", "hide", "close the launcher", &["hide"]),
    spec("toggle", "toggle", "summon or close the launcher, as its hotkey does", &["toggle"]),
    spec("type", "type TEXT...", "replace the search field's text (launcher open)", &["type", "emoji"]),
    spec("pick", "pick ROW", "pick row ROW (from 0) of what's showing", &["pick", "1"]),
    spec("submit", "submit", "press Enter on the picked row, or submit the form showing", &["submit"]),
    spec("back", "back", "press Escape: leave the view, or close the launcher", &["back"]),
    spec("launcher", "launcher", "the launcher's phase, query, view and rows", &["launcher"]),
    spec("search", "search QUERY... [--limit N]", "rank QUERY as one keystroke does, without opening the launcher", &["search", "term", "--limit", "5"]),
    spec("calc", "calc QUERY... [--explain]", "the calculator's answer to QUERY (root search's first row); --explain lists every reading, ranked", &["calc", "2", "+", "2", "--explain"]),
    spec("actions", "actions [PREFIX]", "every action id (app:, cmd:, plugin:, item:), or those starting with PREFIX", &["actions", "cmd:"]),
    spec("run", "run ACTION [TEXT...] [--query TEXT]", "run an action id, as its hotkey or row does; TEXT is what an item that takes text (a quicklink with {query}) runs with", &["run", "cmd:shell.rescan-apps"]),
    spec("hotkeys-list", "hotkeys [list]", "every bound hotkey and default", &["hotkeys"]),
    spec("hotkeys-bind", "hotkeys bind ACTION CHORD", "bind CHORD (alt+space, cmd+shift+v) to ACTION", &["hotkeys", "bind", "cmd:settings.open", "cmd+comma"]),
    spec("hotkeys-unbind", "hotkeys unbind ACTION", "clear ACTION's hotkey", &["hotkeys", "unbind", "cmd:settings.open"]),
    spec("hotkeys-reset", "hotkeys reset ACTION", "restore ACTION's default hotkey", &["hotkeys", "reset", "launcher.summon"]),
    spec("aliases-list", "aliases [list]", "every alias", &["aliases"]),
    spec("aliases-set", "aliases set ACTION ALIAS | aliases remove ACTION", "give ACTION an alias, or remove it", &["aliases", "set", "cmd:settings.open", "se"]),
    spec("usage-reset", "usage reset [ACTION]", "forget ACTION's usage history, or everything's", &["usage", "reset"]),
    spec("plugins-list", "plugins [list]", "loaded plugins, their commands and permissions", &["plugins"]),
    spec("plugins-reload", "plugins reload", "reload every plugin", &["plugins", "reload"]),
    spec("plugin-save", "plugins save ID DIR", "write the files under DIR as your plugin ID (replacing its folder), reload, and report what loaded; built-in ids are refused", &["plugins", "save", "my-links", "plugins/quicklinks"]),
    spec("plugin-files", "plugins files ID", "a plugin's source files, built-in or yours", &["plugins", "files", "units"]),
    spec("plugin-delete", "plugins delete ID", "delete your plugin ID and reload; built-in plugins can't be deleted", &["plugins", "delete", "my-plugin"]),
    spec("plugin-log", "plugins log ID", "what plugin ID logged, toasted and threw lately (each save clears it)", &["plugins", "log", "my-plugin"]),
    spec("prefs-list", "prefs [list]", "every plugin preference and its value (never a secret's)", &["prefs"]),
    spec("prefs-set", "prefs set PLUGIN ID VALUE", "set a preference; VALUE is JSON, else text", &["prefs", "set", "clipboard-history", "limit", "200"]),
    spec("permissions-list", "permissions [list]", "every plugin permission and its answer", &["permissions"]),
    spec("permissions-set", "permissions allow|deny|reset PLUGIN PERMISSION", "answer a plugin permission, or forget the answer", &["permissions", "reset", "my-plugin", "clipboard"]),
    spec("settings-open", "settings [TAB]", "open Settings (general, hotkeys, extensions, aliases)", &["settings", "hotkeys"]),
    spec("apps-rescan", "apps rescan", "rescan installed applications", &["apps", "rescan"]),
    spec("login", "login [on|off]", "whether Rycast launches at login (macOS: Rycast.app only), or turn it on or off", &["login", "on"]),
    spec("camera", "camera [open|photo|copy|switch|mirror|close]", "show the camera's live preview, or take a photo to Pictures (photo) or the clipboard (copy), switch cameras, mirror, or close it", &["camera", "photo"]),
    spec(
        "ai",
        "ai [open [DRAFT...]] | ai ask TEXT... | ai stop|new|regenerate|copy|paste | ai allow once|always|deny | ai history | ai show [CHAT] | ai resume CHAT | ai delete CHAT|all | ai status | ai tools",
        "Quick AI (OpenCode): show it, ask, stop, start a new chat, ask again, answer OpenCode's permission request, copy or paste the last answer, list, show, resume or delete chats, the service's state, the tools it offers OpenCode",
        &["ai", "ask", "what", "time", "is", "it"],
    ),
    spec("quit", "quit", "quit Rycast", &["quit"]),
];

/// Exit codes, as Hex's: scripts branch on them.
pub mod exit {
    pub const OK: i32 = 0;
    /// Rycast refused or failed the command.
    pub const REFUSED: i32 = 1;
    pub const USAGE: i32 = 2;
    pub const NOT_RUNNING: i32 = 3;
}

/// What the arguments ask for.
#[derive(Debug, PartialEq)]
pub enum Parsed {
    Help,
    Send { command: Command, json: bool },
}

/// Whether these arguments are a CLI command (otherwise the app runs, with Rune's own flags).
/// Any first word that isn't a flag is a command, so a typo is a usage error rather than a
/// second app. `--json` and `-h` are ours too; every other flag (`--snap`, `--help`) is Rune's.
pub fn is_command(args: &[String]) -> bool {
    match args.first().map(String::as_str) {
        None => false,
        Some("-h" | "--json") => true,
        Some(first) => !first.starts_with('-'),
    }
}

/// The text files under `dir` for `plugin save`, by path in the folder.
fn rycast_files(dir: &str) -> Result<std::collections::BTreeMap<String, String>, String> {
    fn walk(root: &std::path::Path, dir: &std::path::Path, out: &mut std::collections::BTreeMap<String, String>) -> std::io::Result<()> {
        for entry in std::fs::read_dir(dir)? {
            let path = entry?.path();
            if path.is_dir() {
                walk(root, &path, out)?;
            } else if matches!(path.extension().and_then(|e| e.to_str()), Some("js" | "toml" | "json" | "md")) {
                let rel = path.strip_prefix(root).unwrap_or(&path).components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/");
                out.insert(rel, std::fs::read_to_string(&path)?);
            }
        }
        Ok(())
    }
    let mut out = std::collections::BTreeMap::new();
    walk(std::path::Path::new(dir), std::path::Path::new(dir), &mut out).map_err(|e| format!("plugin save: read {dir}: {e}"))?;
    Ok(out)
}

/// Parses `rycast <args>` (without the program name).
pub fn parse(args: &[String]) -> Result<Parsed, String> {
    let json = args.iter().any(|a| a == "--json");
    let mut words: Vec<&str> = args.iter().map(String::as_str).filter(|a| *a != "--json").collect();
    if matches!(words.first(), Some(&("help" | "-h"))) {
        return Ok(Parsed::Help);
    }
    let limit = take_flag(&mut words, "--limit")?.map(|n| n.parse::<usize>().map_err(|_| format!("--limit wants a number, not `{n}`"))).transpose()?;
    let query = take_flag(&mut words, "--query")?;
    let explain = take_switch(&mut words, "--explain");
    let (has_limit, has_query) = (limit.is_some(), query.is_some());
    let rest = |from: usize| words[from..].join(" ");
    let command = match words.as_slice() {
        ["status"] => Command::Status,
        ["open"] => Command::Open { query: None },
        ["open", ..] => Command::Open { query: Some(rest(1)) },
        ["hide"] => Command::Hide,
        ["toggle"] => Command::Toggle,
        ["type", ..] => Command::Type { text: rest(1) },
        ["pick", row] => Command::Pick { row: row.parse().map_err(|_| format!("pick wants a row number, not `{row}`"))? },
        ["submit"] => Command::Submit,
        ["back"] => Command::Back,
        ["launcher"] => Command::Launcher,
        ["search", _, ..] => Command::Search { query: rest(1), limit },
        ["calc", _, ..] => Command::Calc { query: rest(1), explain },
        ["actions"] => Command::Actions { prefix: None },
        ["actions", prefix] => Command::Actions { prefix: Some((*prefix).to_owned()) },
        ["run", action] => Command::Run { action: (*action).to_owned(), query, argument: None },
        ["run", action, ..] => Command::Run { action: (*action).to_owned(), query, argument: Some(rest(2)) },
        ["hotkeys"] | ["hotkeys", "list"] => Command::HotkeysList,
        ["hotkeys", "bind", action, chord] => Command::HotkeysBind { action: (*action).to_owned(), chord: (*chord).to_owned() },
        ["hotkeys", "unbind", action] => Command::HotkeysUnbind { action: (*action).to_owned() },
        ["hotkeys", "reset", action] => Command::HotkeysReset { action: (*action).to_owned() },
        ["aliases"] | ["aliases", "list"] => Command::AliasesList,
        ["aliases", "set", action, alias @ ..] if !alias.is_empty() => {
            Command::AliasesSet { action: (*action).to_owned(), alias: alias.join(" ") }
        }
        ["aliases", "remove", action] => Command::AliasesSet { action: (*action).to_owned(), alias: String::new() },
        ["usage", "reset"] => Command::UsageReset { action: None },
        ["usage", "reset", action] => Command::UsageReset { action: Some((*action).to_owned()) },
        ["plugins"] | ["plugins", "list"] => Command::PluginsList,
        ["plugins", "reload"] => Command::PluginsReload,
        ["plugins", "save", id, dir] => {
            let files = rycast_files(dir)?;
            Command::PluginSave { id: (*id).to_owned(), files }
        }
        ["plugins", "files", id] => Command::PluginFiles { id: (*id).to_owned() },
        ["plugins", "delete", id] => Command::PluginDelete { id: (*id).to_owned() },
        ["plugins", "log", id] => Command::PluginLog { id: (*id).to_owned() },
        ["prefs"] | ["prefs", "list"] => Command::PrefsList,
        ["prefs", "set", plugin, id, value @ ..] if !value.is_empty() => {
            let text = value.join(" ");
            let value = serde_json::from_str(&text).unwrap_or(serde_json::Value::String(text));
            Command::PrefsSet { plugin: (*plugin).to_owned(), id: (*id).to_owned(), value }
        }
        ["permissions"] | ["permissions", "list"] => Command::PermissionsList,
        ["permissions", verb @ ("allow" | "deny" | "reset"), plugin, permission] => {
            let grant = match *verb {
                "allow" => GrantChoice::Allow,
                "deny" => GrantChoice::Deny,
                _ => GrantChoice::Reset,
            };
            Command::PermissionsSet { plugin: (*plugin).to_owned(), permission: (*permission).to_owned(), grant }
        }
        ["settings"] => Command::SettingsOpen { tab: None },
        ["settings", tab] => Command::SettingsOpen { tab: Some((*tab).to_owned()) },
        ["apps", "rescan"] => Command::AppsRescan,
        ["login"] => Command::Login { set: None },
        ["login", "on"] => Command::Login { set: Some(Switch::On) },
        ["login", "off"] => Command::Login { set: Some(Switch::Off) },
        ["camera"] | ["camera", "open"] => Command::Camera { action: CameraAction::Open },
        ["camera", "photo"] => Command::Camera { action: CameraAction::Photo },
        ["camera", "copy"] => Command::Camera { action: CameraAction::Copy },
        ["camera", "switch"] => Command::Camera { action: CameraAction::Switch },
        ["camera", "mirror"] => Command::Camera { action: CameraAction::Mirror },
        ["camera", "close"] => Command::Camera { action: CameraAction::Close },
        ["ai"] | ["ai", "open"] => Command::Ai { ai: AiAction::Open { draft: None } },
        ["ai", "open", ..] => Command::Ai { ai: AiAction::Open { draft: Some(rest(2)) } },
        ["ai", "ask", _, ..] => Command::Ai { ai: AiAction::Ask { text: rest(2) } },
        ["ai", "stop"] => Command::Ai { ai: AiAction::Stop },
        ["ai", "new"] => Command::Ai { ai: AiAction::New },
        ["ai", "regenerate"] => Command::Ai { ai: AiAction::Regenerate },
        ["ai", "copy"] => Command::Ai { ai: AiAction::Copy },
        ["ai", "paste"] => Command::Ai { ai: AiAction::Paste },
        ["ai", "allow", "once"] => Command::Ai { ai: AiAction::Allow { decision: AiDecision::Once } },
        ["ai", "allow", "always"] => Command::Ai { ai: AiAction::Allow { decision: AiDecision::Always } },
        ["ai", "allow", "deny"] => Command::Ai { ai: AiAction::Allow { decision: AiDecision::Deny } },
        ["ai", "history"] => Command::Ai { ai: AiAction::History },
        ["ai", "show"] => Command::Ai { ai: AiAction::Show { chat: None } },
        ["ai", "show", chat] => Command::Ai { ai: AiAction::Show { chat: Some((*chat).to_owned()) } },
        ["ai", "resume", chat] => Command::Ai { ai: AiAction::Resume { chat: (*chat).to_owned() } },
        ["ai", "delete", "all"] => Command::Ai { ai: AiAction::Delete { chat: None } },
        ["ai", "delete", chat] => Command::Ai { ai: AiAction::Delete { chat: Some((*chat).to_owned()) } },
        ["ai", "status"] => Command::Ai { ai: AiAction::Status },
        ["ai", "tools"] => Command::Ai { ai: AiAction::Tools },
        ["quit"] => Command::Quit,
        _ => return Err(format!("unknown command `{}`", words.join(" "))),
    };
    if has_limit && !matches!(command, Command::Search { .. }) {
        return Err("--limit only goes with search".into());
    }
    if explain && !matches!(command, Command::Calc { .. }) {
        return Err("--explain only goes with calc".into());
    }
    if has_query && !matches!(command, Command::Run { .. }) {
        return Err("--query only goes with run".into());
    }
    Ok(Parsed::Send { command, json })
}

/// Removes `--flag` from `words`, saying whether it was there.
fn take_switch(words: &mut Vec<&str>, flag: &str) -> bool {
    let before = words.len();
    words.retain(|w| *w != flag);
    words.len() != before
}

/// Removes `--flag VALUE` from `words`, returning VALUE.
fn take_flag(words: &mut Vec<&str>, flag: &str) -> Result<Option<String>, String> {
    let Some(i) = words.iter().position(|w| *w == flag) else { return Ok(None) };
    let Some(value) = words.get(i + 1).map(|v| (*v).to_owned()) else { return Err(format!("{flag} wants a value")) };
    words.drain(i..=i + 1);
    Ok(Some(value))
}

/// `rycast help`.
pub fn usage() -> String {
    let mut out = String::from(
        "Usage: rycast [COMMAND] [--json]\n\nWith no command, starts Rycast (or summons the one running). `rycast --help` lists Rune's\ndeveloper flags (--snap, --script).\n\nCommands:\n",
    );
    let width = COMMANDS.iter().map(|c| c.usage.len()).max().unwrap_or(0);
    for c in COMMANDS {
        writeln!(out, "  {:width$}  {}", c.usage, c.about).ok();
    }
    out.push_str("\n--json prints the reply as one JSON object.\nExit codes: 0 done, 1 refused or failed, 2 usage, 3 Rycast isn't running.\n");
    out
}

/// The exit code a reply maps to.
pub fn exit_code(reply: &Reply) -> i32 {
    match reply {
        Reply::Error { code: ErrorCode::NotRunning, .. } => exit::NOT_RUNNING,
        Reply::Error { .. } => exit::REFUSED,
        _ => exit::OK,
    }
}

/// A reply as text for a person.
pub fn render(reply: &Reply) -> String {
    let mut out = String::new();
    match reply {
        Reply::Done { message } | Reply::Unchanged { message } => out.push_str(message),
        Reply::Error { code, message } => {
            write!(out, "error ({}): {message}", code.as_str()).ok();
        }
        Reply::Status(st) => {
            writeln!(out, "Rycast {} (pid {}, protocol {}), up {:.1} s", st.version, st.pid, st.protocol, st.uptime_ms as f64 / 1000.0).ok();
            writeln!(out, "launcher: {}", st.launcher).ok();
            writeln!(out, "items indexed: {}", st.items).ok();
            write!(out, "plugins: {}", st.plugins).ok();
            for e in &st.plugin_errors {
                write!(out, "\nplugin error: {e}").ok();
            }
            for h in &st.refused_hotkeys {
                write!(out, "\nhotkey refused: {h}").ok();
            }
        }
        Reply::Launcher(l) => {
            writeln!(out, "phase: {} (picked {})", l.phase, l.picked).ok();
            writeln!(out, "query: {:?}", l.query).ok();
            if let Some(v) = &l.view {
                writeln!(out, "view: {v} (depth {})", l.depth).ok();
            }
            if let Some(a) = &l.asking {
                writeln!(out, "asking: {a}  (answer with `rycast permissions allow|deny PLUGIN PERMISSION`, or submit = Allow, back = Don't Allow)").ok();
            }
            if let Some(screen) = &l.screen {
                writeln!(out, "screen:\n{screen}").ok();
            }
            for (i, r) in l.rows.iter().enumerate() {
                let mark = if i == l.picked { '>' } else { ' ' };
                let badge = r.badge.as_deref().map(|b| format!("  [{b}]")).unwrap_or_default();
                writeln!(out, "{mark}{i:>3}  {}  ({}){badge}  {}", r.title, r.detail, r.target).ok();
            }
        }
        Reply::Items { items, micros } => {
            let width = items.iter().map(|i| i.title.chars().count()).max().unwrap_or(0).min(40);
            for i in items {
                let extra = [i.alias.as_ref().map(|a| format!("alias {a}")), i.hotkey.as_ref().map(|h| format!("hotkey {h}"))]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(", ");
                let extra = if extra.is_empty() { extra } else { format!("  [{extra}]") };
                writeln!(out, "{:width$}  {:<12}  {}{extra}", i.title, i.kind, i.action).ok();
            }
            write!(out, "{} items, ranked in {:.2} ms", items.len(), *micros as f64 / 1000.0).ok();
        }
        Reply::Hotkeys { hotkeys } => {
            for h in hotkeys {
                let chord = h.chord.as_deref().unwrap_or("(none)");
                let default = match (&h.default, &h.chord) {
                    (Some(d), Some(c)) if d == c => String::new(),
                    (Some(d), _) => format!("  (default {d})"),
                    _ => String::new(),
                };
                let refused = h.refused.as_deref().map(|r| format!("  REFUSED: {r}")).unwrap_or_default();
                writeln!(out, "{chord:<18}  {}  {}{default}{refused}", h.title, h.action).ok();
            }
        }
        Reply::Aliases { aliases } => {
            for a in aliases {
                writeln!(out, "{:<12}  {}", a.alias, a.action).ok();
            }
        }
        Reply::Plugins { plugins } => {
            for p in plugins {
                writeln!(out, "{} ({}, {})", p.name, p.id, p.origin.name()).ok();
                for c in &p.commands {
                    writeln!(out, "  command    {c}").ok();
                }
                for perm in &p.permissions {
                    writeln!(out, "  permission {perm}").ok();
                }
            }
        }
        Reply::Plugin(p) => {
            let clean = p.errors.is_empty() && p.calc_errors.is_empty();
            writeln!(out, "{}: {}", p.id, match (p.loaded, clean) { (true, true) => "loaded, no errors", (true, false) => "loaded, with errors", (false, _) => "NOT LOADED" }).ok();
            for e in &p.errors {
                writeln!(out, "  error      {e}").ok();
            }
            for e in &p.calc_errors {
                writeln!(out, "  calc error {e}").ok();
            }
            let rows = [("command", &p.commands), ("calc set", &p.calc_sets), ("fallback", &p.fallbacks), ("task", &p.tasks), ("pref", &p.prefs), ("trigger", &p.triggers), ("permission", &p.permissions), ("file", &p.files)];
            for (label, xs) in rows {
                for x in xs {
                    writeln!(out, "  {label:<10} {x}").ok();
                }
            }
        }
        Reply::PluginFiles { id, origin, files } => {
            writeln!(out, "{id} ({})", origin.name()).ok();
            for (path, text) in files {
                writeln!(out, "\n=== {path}\n{}", text.trim_end()).ok();
            }
        }
        Reply::PluginLog { id, entries } => {
            if entries.is_empty() {
                writeln!(out, "{id}: nothing logged since it was last saved or loaded").ok();
            }
            // Ages are from now (the app runs on this machine's clock). Entries stay until the next
            // save or reload, so an old warning may be one a later fix already answered.
            let now = rycast_platform::wall_ms();
            for e in entries {
                let ago = now.saturating_sub(e.at_ms) as f64 / 1000.0;
                writeln!(out, "{:<7}  {ago:>7.1}s ago  {}", e.kind.name(), e.text).ok();
            }
        }
        Reply::Prefs { prefs } => {
            for p in prefs {
                let value = match &p.value {
                    Some(v) => v.to_string(),
                    None if p.kind == PrefType::Secret => "(secret)".into(),
                    None => "(unset)".into(),
                };
                writeln!(out, "{}.{} = {value}  ({}, {})", p.plugin, p.id, p.title, p.kind.name()).ok();
            }
        }
        Reply::Ai(ai) => {
            writeln!(out, "quick ai: {}", ai.state.name()).ok();
            if let Some(m) = &ai.message {
                writeln!(out, "  {m}").ok();
            }
            if let Some(service) = &ai.service {
                writeln!(out, "opencode: {service} (tools {})", if ai.bridge == crate::proto::AiBridge::Attached { "attached" } else { "not attached" }).ok();
            }
            if let Some(p) = &ai.permission {
                writeln!(out, "asking: {p}").ok();
            }
            if let Some(chat) = &ai.chat {
                writeln!(out, "chat {}: {}", chat.id, chat.title).ok();
            }
            for t in &ai.turns {
                writeln!(out, "\n> {}", t.prompt).ok();
                for tool in &t.tools {
                    writeln!(out, "  [tool] {tool}").ok();
                }
                if !t.answer.is_empty() {
                    writeln!(out, "{}", t.answer).ok();
                }
                match t.end {
                    crate::proto::TurnEnd::Stopped => writeln!(out, "(stopped)").ok(),
                    crate::proto::TurnEnd::Failed => writeln!(out, "(failed)").ok(),
                    crate::proto::TurnEnd::Open => writeln!(out, "(answering…)").ok(),
                    crate::proto::TurnEnd::Done => None,
                };
            }
        }
        Reply::Chats { chats } => {
            for c in chats {
                writeln!(out, "{}  {:>3} turns  {}", c.id, c.turns, c.title).ok();
            }
        }
        Reply::Calc(r) => {
            if !r.tokens.is_empty() {
                writeln!(out, "words: {}", r.tokens.join(" · ")).ok();
            }
            for (i, reading) in r.readings.iter().enumerate() {
                let result = match &reading.result {
                    Ok(v) => format!("= {v}"),
                    Err(e) => format!("✗ {e}"),
                };
                writeln!(out, "{i:>2}. {}  [{} phrase words, {} phrases]  {result}", reading.text, reading.phrase_words, reading.phrases).ok();
            }
            match (&r.answer, &r.silence) {
                (Some(a), _) => write!(out, "{a}").ok(),
                (None, Some(why)) => write!(out, "no answer row: {why}").ok(),
                (None, None) => write!(out, "no answer row").ok(),
            };
            for note in &r.as_of {
                write!(out, "\n  {note}").ok();
            }
            write!(out, "\n({:.2} ms)", r.micros as f64 / 1000.0).ok();
        }
        Reply::Tools { tools } => {
            for t in tools {
                let policy = match t.policy {
                    crate::proto::ToolPolicy::Read => "read",
                    crate::proto::ToolPolicy::Act => "act",
                    crate::proto::ToolPolicy::Hidden => "hidden",
                };
                writeln!(out, "{:<16} {policy:<5} {}", t.name, t.description).ok();
            }
        }
        Reply::Permissions { permissions } => {
            for p in permissions {
                writeln!(out, "{:<10}  {}  {}", p.state.name(), p.plugin, p.permission).ok();
            }
        }
    }
    out.trim_end().to_owned()
}

/// Checks [`COMMANDS`] against [`Command`]: every example parses to its own command, and every
/// command has a spelling. Returns the problems.
pub fn check() -> Vec<String> {
    let mut problems = Vec::new();
    for c in COMMANDS {
        let args: Vec<String> = c.example.iter().map(|s| (*s).to_owned()).collect();
        match parse(&args) {
            Ok(Parsed::Send { command, .. }) if command.name() == c.name => {}
            Ok(other) => problems.push(format!("`{}` parses to {other:?}, not {}", c.example.join(" "), c.name)),
            Err(e) => problems.push(format!("`{}`: {e}", c.example.join(" "))),
        }
        if !is_command(&args) {
            problems.push(format!("`{}` isn't recognized as a command", c.example.join(" ")));
        }
    }
    for name in crate::proto::COMMAND_NAMES {
        if !COMMANDS.iter().any(|c| c.name == *name) {
            problems.push(format!("command `{name}` has no CLI spelling in COMMANDS"));
        }
    }
    problems
}

/// `docs/cli.md`, generated.
pub fn docs() -> String {
    let mut out = String::from(
        "<!-- Generated by `cargo run -p rycast-control -- --write` from crates/rycast-control/src/cli.rs. Don't edit. -->\n\n# `rycast` command line\n\n\
Every launcher action is a command the running Rycast answers over an owner-only Unix socket \
(`<data dir>/control.sock`), one JSON line each way (`crates/rycast-control`). The CLI never starts \
Rycast; `rycast` with no command does (or summons the one already running).\n\n\
Add `--json` to any command for its reply as one JSON object.\n\n## Commands\n\n| Command | What it does |\n| --- | --- |\n",
    );
    for c in COMMANDS {
        writeln!(out, "| `rycast {}` | {} |", c.usage.replace('|', "\\|"), c.about).ok();
    }
    out.push_str(
        "\n## Exit codes\n\n| Code | Meaning |\n| --- | --- |\n| 0 | done, or nothing to change |\n| 1 | Rycast refused or failed it (the reply's `code` says why) |\n| 2 | usage error |\n| 3 | Rycast isn't running |\n\n\
## Error codes\n\n`not-found`, `invalid`, `busy`, `conflict`, `outdated`, `timeout`, `not-running`, `failed`.\n",
    );
    out
}

/// The CLI's whole run: parse, send, print. Returns the exit code.
pub fn run(args: &[String], data_dir: &std::path::Path) -> i32 {
    let (command, json) = match parse(args) {
        Ok(Parsed::Help) => {
            write!(std::io::stdout(), "{}", usage()).ok();
            return exit::OK;
        }
        Ok(Parsed::Send { command, json }) => (command, json),
        Err(e) => {
            eprintln!("rycast: {e}\n\n{}", usage());
            return exit::USAGE;
        }
    };
    let reply = crate::transport::send(&crate::transport::socket_path(data_dir), command);
    let code = exit_code(&reply);
    let text = if json { serde_json::to_string(&reply).unwrap_or_default() } else { render(&reply) };
    // A closed pipe (`rycast actions | head`) is not an error worth a panic.
    let mut out: Box<dyn std::io::Write> = if code == exit::OK { Box::new(std::io::stdout()) } else { Box::new(std::io::stderr()) };
    if !text.is_empty() {
        writeln!(out, "{text}").ok();
    }
    code
}
