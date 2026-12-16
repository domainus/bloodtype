//! The `rycast` command line: parses arguments into a [`Command`], sends it to the running app
//! and prints the reply, as text or `--json`. Hand-parsed (as Spaceman's `ctl` is) to keep the
//! binary lean. Each command's spelling is its row in [`crate::table::COMMANDS`]: `rycast help`
//! and `docs/cli.md` are generated from it.

use std::fmt::Write as _;
use std::io::Write as _;

use crate::proto::{AiDecision, Command, ErrorCode, GrantChoice, PrefType, Reply, Switch};
use crate::table::COMMANDS;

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
    /// `rycast version` / `--version`: answered by the CLI itself, not a [`Command`].
    Version { json: bool },
    Send { command: Command, json: bool },
}

/// Whether these arguments are a CLI command (otherwise the app runs, with Rune's own flags).
/// Any first word that isn't a flag is a command, so a typo is a usage error rather than a
/// second app. `--json`, `-h`, `--version` and `-V` are ours too; every other flag (`--snap`,
/// `--help`) is Rune's.
pub fn is_command(args: &[String]) -> bool {
    match args.first().map(String::as_str) {
        None => false,
        Some("-h" | "--json" | "--version" | "-V") => true,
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
    if matches!(words.as_slice(), ["version" | "--version" | "-V"]) {
        return Ok(Parsed::Version { json });
    }
    let limit = take_flag(&mut words, "--limit")?.map(|n| n.parse::<usize>().map_err(|_| format!("--limit wants a number, not `{n}`"))).transpose()?;
    let query = take_flag(&mut words, "--query")?;
    let arguments = take_args(&mut words)?;
    let context = take_flag(&mut words, "--context")?.map(|t| Box::new(serde_json::from_str(&t).unwrap_or(serde_json::Value::String(t))));
    let then_action = take_flag(&mut words, "--then")?;
    let then_title = take_flag(&mut words, "--then-title")?;
    let then = match (then_action, then_title) {
        (Some(action), title) => Some(Box::new(crate::proto::Then { title: title.unwrap_or_else(|| "Continue".to_owned()), action, context: None })),
        (None, Some(_)) => return Err("--then-title needs --then ACTION".into()),
        (None, None) => None,
    };
    let has_then = then.is_some();
    let (has_arguments, has_context) = (arguments.is_some(), context.is_some());
    let theme = take_flag(&mut words, "--theme")?;
    let explain = take_switch(&mut words, "--explain");
    let ask = take_switch(&mut words, "--ask");
    let (has_limit, has_query, has_theme) = (limit.is_some(), query.is_some(), theme.is_some());
    let rest = |from: usize| words[from..].join(" ");
    let command = match words.as_slice() {
        ["status"] => Command::Status,
        ["open"] => Command::Open { query: None },
        ["open", ..] => Command::Open { query: Some(rest(1)) },
        ["hide"] => Command::Hide,
        ["toggle"] => Command::Toggle,
        ["type", ..] => Command::Type { text: rest(1) },
        ["pick", row] => Command::Pick { row: row.parse().map_err(|_| format!("pick wants a row number, not `{row}`"))? },
        ["filter", _, ..] => Command::Filter { value: rest(1) },
        ["submit"] => Command::Submit,
        ["back"] => Command::Back,
        ["form", "set", field, value @ ..] => {
            let text = value.join(" ");
            let value = serde_json::from_str(&text).unwrap_or(serde_json::Value::String(text));
            Command::FormSet { field: (*field).to_owned(), value }
        }
        ["panel"] => Command::Panel,
        ["quicklook"] => Command::QuickLook,
        ["launcher"] => Command::Launcher,
        ["search", _, ..] => Command::Search { query: rest(1), limit },
        ["calc", _, ..] => Command::Calc { query: rest(1), explain },
        ["preview"] => Command::Preview { view: None, query: None, screens: vec![], theme, context: None },
        ["preview", "screen", names @ ..] if !names.is_empty() => {
            Command::Preview { view: None, query: None, screens: names.iter().map(|n| (*n).to_owned()).collect(), theme, context: None }
        }
        ["preview", "search", _, ..] => Command::Preview { view: None, query: Some(rest(2)), screens: vec![], theme, context: None },
        ["preview", "view", action, ..] => {
            let query = (words.len() > 3).then(|| rest(3));
            Command::Preview { view: Some((*action).to_owned()), query, screens: vec![], theme, context }
        }
        ["actions"] => Command::Actions { prefix: None },
        ["actions", prefix] => Command::Actions { prefix: Some((*prefix).to_owned()) },
        ["run", action] => Command::Run { action: (*action).to_owned(), query, argument: None, arguments, context, then },
        ["run", action, ..] => Command::Run { action: (*action).to_owned(), query, argument: Some(rest(2)), arguments, context, then },
        ["hotkeys"] | ["hotkeys", "list"] => Command::HotkeysList,
        ["hotkeys", "bind", action, chord] => Command::HotkeysBind { action: (*action).to_owned(), chord: (*chord).to_owned() },
        ["hotkeys", "unbind", action] => Command::HotkeysUnbind { action: (*action).to_owned() },
        ["hotkeys", "reset", action] => Command::HotkeysReset { action: (*action).to_owned() },
        ["aliases"] | ["aliases", "list"] => Command::AliasesList,
        ["aliases", "set", action, alias @ ..] if !alias.is_empty() => {
            Command::AliasesSet { action: (*action).to_owned(), alias: alias.join(" ") }
        }
        ["aliases", "remove", action] => Command::AliasesSet { action: (*action).to_owned(), alias: String::new() },
        ["favorites"] | ["favorites", "list"] => Command::FavoritesList,
        ["favorites", "add", action] => Command::FavoritesAdd { action: (*action).to_owned() },
        ["favorites", "remove", action] => Command::FavoritesRemove { action: (*action).to_owned() },
        ["favorites", "move", action, position] => Command::FavoritesMove { action: (*action).to_owned(), position: position.parse().map_err(|_| format!("favorites move wants a position number, not `{position}`"))? },
        ["usage", "reset"] => Command::UsageReset { action: None },
        ["usage", "reset", action] => Command::UsageReset { action: Some((*action).to_owned()) },
        ["plugins"] | ["plugins", "list"] => Command::PluginsList,
        ["plugins", "reload"] => Command::PluginsReload,
        ["plugins", "save", id, dir] => {
            let files = rycast_files(dir)?;
            Command::PluginsSave { id: (*id).to_owned(), files }
        }
        ["plugins", "files", id] => Command::PluginsFiles { id: (*id).to_owned() },
        ["plugins", "uninstall", id] => Command::PluginsUninstall { id: (*id).to_owned() },
        ["plugins", "disable", id] => Command::PluginsDisable { id: (*id).to_owned() },
        ["plugins", "enable", id] => Command::PluginsEnable { id: (*id).to_owned() },
        ["plugins", "log", id] => Command::PluginsLog { id: (*id).to_owned() },
        ["tasks"] | ["tasks", "list"] => Command::TasksList,
        ["tasks", "run", id] => Command::TasksRun { id: (*id).to_owned(), data: None },
        ["tasks", "run", id, data @ ..] => {
            let text = data.join(" ");
            let data = serde_json::from_str(&text).unwrap_or(serde_json::Value::String(text));
            Command::TasksRun { id: (*id).to_owned(), data: Some(data) }
        }
        ["tasks", verb @ ("on" | "off"), id] => Command::TasksSwitch { id: (*id).to_owned(), on: *verb == "on" },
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
        ["welcome", "reset"] => Command::WelcomeReset,
        ["window", "reset"] => Command::WindowReset,
        ["theme"] | ["theme", "list"] => Command::ThemeList,
        ["theme", "set", _, ..] => Command::ThemeSet { theme: rest(2) },
        ["theme", "appearance", mode] => Command::ThemeAppearance { mode: (*mode).to_owned() },
        ["theme", "show"] => Command::ThemeShow { theme: None },
        ["theme", "show", _, ..] => Command::ThemeShow { theme: Some(rest(2)) },
        ["theme", "change", pairs @ ..] if !pairs.is_empty() && pairs.len() % 2 == 0 => {
            let set = pairs
                .chunks(2)
                .map(|kv| (kv[0].to_owned(), serde_json::from_str(kv[1]).unwrap_or_else(|_| serde_json::Value::String(kv[1].to_owned()))))
                .collect();
            Command::ThemeChange { set }
        }
        ["theme", "reset"] => Command::ThemeReset { theme: None },
        ["theme", "reset", _, ..] => Command::ThemeReset { theme: Some(rest(2)) },
        ["theme", "customize"] => Command::ThemeCustomize { appearance: None },
        ["theme", "customize", a] => Command::ThemeCustomize { appearance: Some((*a).to_owned()) },
        ["login"] => Command::Login { set: None },
        ["login", "on"] => Command::Login { set: Some(Switch::On) },
        ["login", "off"] => Command::Login { set: Some(Switch::Off) },
        ["hyper"] => Command::Hyper { key: None, shift: None, quick_press: None, glyph: None },
        ["hyper", "shift", "on"] => Command::Hyper { key: None, shift: Some(Switch::On), quick_press: None, glyph: None },
        ["hyper", "shift", "off"] => Command::Hyper { key: None, shift: Some(Switch::Off), quick_press: None, glyph: None },
        ["hyper", "quick-press", q] => Command::Hyper { key: None, shift: None, quick_press: Some((*q).to_owned()), glyph: None },
        ["hyper", "glyph", "on"] => Command::Hyper { key: None, shift: None, quick_press: None, glyph: Some(Switch::On) },
        ["hyper", "glyph", "off"] => Command::Hyper { key: None, shift: None, quick_press: None, glyph: Some(Switch::Off) },
        ["hyper", key] => Command::Hyper { key: Some((*key).to_owned()), shift: None, quick_press: None, glyph: None },
        ["camera"] | ["camera", "open"] => Command::CameraOpen,
        ["camera", "photo"] => Command::CameraPhoto,
        ["camera", "copy"] => Command::CameraCopy,
        ["camera", "switch"] => Command::CameraSwitch { camera: None },
        ["camera", "switch", _, ..] => Command::CameraSwitch { camera: Some(rest(2)) },
        ["camera", "mirror"] => Command::CameraMirror,
        ["camera", "close"] => Command::CameraClose,
        ["ai"] | ["ai", "open"] => Command::AiOpen { prompt: None, ask },
        ["ai", "open", ..] => Command::AiOpen { prompt: Some(rest(2)), ask },
        ["ai", "ask", _, ..] => Command::AiAsk { prompt: rest(2) },
        ["ai", "stop"] => Command::AiStop { chat: None },
        ["ai", "stop", chat] => Command::AiStop { chat: Some((*chat).to_owned()) },
        ["ai", "switch"] => Command::AiSwitch,
        ["ai", "new"] => Command::AiNew,
        ["ai", "regenerate"] => Command::AiRegenerate,
        ["ai", "copy"] => Command::AiCopy { turn: None },
        ["ai", "copy", n] => Command::AiCopy { turn: Some(n.parse().map_err(|_| format!("not an answer number: {n}"))?) },
        ["ai", "paste"] => Command::AiPaste,
        ["ai", "allow", "once"] => Command::AiAllow { decision: AiDecision::Once },
        ["ai", "allow", "always"] => Command::AiAllow { decision: AiDecision::Always },
        ["ai", "allow", "deny"] => Command::AiAllow { decision: AiDecision::Deny },
        ["ai", "answer", _, ..] => Command::AiAnswer { text: rest(2) },
        ["ai", "dismiss"] => Command::AiDismiss,
        ["ai", "history"] => Command::AiHistory,
        ["ai", "show"] => Command::AiShow { chat: None },
        ["ai", "show", chat] => Command::AiShow { chat: Some((*chat).to_owned()) },
        ["ai", "resume", chat] => Command::AiResume { chat: (*chat).to_owned() },
        ["ai", "delete", "all"] => Command::AiDelete { chat: None },
        ["ai", "delete", chat] => Command::AiDelete { chat: Some((*chat).to_owned()) },
        ["ai", "status"] => Command::AiStatus,
        ["ai", "tools"] => Command::AiTools,
        ["ai", "models"] => Command::AiModels,
        ["ai", "servers"] => Command::AiServers,
        ["ai", "save"] => Command::AiSave { turn: None, title: None },
        ["ai", "save", n, ..] if n.parse::<usize>().is_ok() => Command::AiSave { turn: n.parse().ok(), title: (words.len() > 3).then(|| rest(3)) },
        ["ai", "save", ..] => Command::AiSave { turn: None, title: Some(rest(2)) },
        ["ai", "model", _, ..] => Command::AiModel { model: rest(2) },
        // Paths are the shell's: made absolute here, where its folder is known.
        ["ai", "attach", files @ ..] if !files.is_empty() => Command::AiAttach { files: files.iter().map(|f| std::path::absolute(f).map_or_else(|_| (*f).to_owned(), |p| p.to_string_lossy().into_owned())).collect() },
        ["quit"] => Command::Quit,
        _ => return Err(format!("unknown command `{}`", words.join(" "))),
    };
    if has_limit && !matches!(command, Command::Search { .. }) {
        return Err("--limit only goes with search".into());
    }
    if explain && !matches!(command, Command::Calc { .. }) {
        return Err("--explain only goes with calc".into());
    }
    let preview_view = matches!(command, Command::Preview { view: Some(_), .. });
    if (has_query || has_arguments || has_then || (has_context && !preview_view)) && !matches!(command, Command::Run { .. }) {
        return Err("--query, --arg and --context only go with run (and --context with preview view)".into());
    }
    if has_theme && !matches!(command, Command::Preview { .. }) {
        return Err("--theme only goes with preview".into());
    }
    if ask && !matches!(command, Command::AiOpen { prompt: Some(_), .. }) {
        return Err("--ask only goes with ai open TEXT".into());
    }
    Ok(Parsed::Send { command, json })
}

/// Removes `--flag` from `words`, saying whether it was there.
fn take_switch(words: &mut Vec<&str>, flag: &str) -> bool {
    let before = words.len();
    words.retain(|w| *w != flag);
    words.len() != before
}

/// Removes every `--arg NAME=VALUE` from `words`: a command's arguments by name.
fn take_args(words: &mut Vec<&str>) -> Result<Option<std::collections::BTreeMap<String, String>>, String> {
    let mut out = std::collections::BTreeMap::new();
    while let Some(pair) = take_flag(words, "--arg")? {
        let (name, value) = pair.split_once('=').ok_or_else(|| format!("--arg wants NAME=VALUE, not `{pair}`"))?;
        out.insert(name.to_owned(), value.to_owned());
    }
    Ok((!out.is_empty()).then_some(out))
}

/// Removes `--flag VALUE` from `words`, returning VALUE.
fn take_flag(words: &mut Vec<&str>, flag: &str) -> Result<Option<String>, String> {
    let Some(i) = words.iter().position(|w| *w == flag) else { return Ok(None) };
    let Some(value) = words.get(i + 1).map(|v| (*v).to_owned()) else { return Err(format!("{flag} wants a value")) };
    words.drain(i..=i + 1);
    Ok(Some(value))
}

/// What `rycast version` does, for `rycast help` and `docs/cli.md`.
const VERSION_ABOUT: &str = "this build's version (also --version): 0.0.1-188 is Cargo version 0.0.1, build 188 (the commit count, as the release tag and Homebrew cask spell it); also the running Rycast's when it's another build";

/// `rycast help`.
pub fn usage() -> String {
    let mut out = String::from(
        "Usage: rycast [COMMAND] [--json]\n\nWith no command, starts Rycast (or summons the one running). `rycast --help` lists Rune's\ndeveloper flags (--snap, --script).\n\nCommands:\n",
    );
    let width = COMMANDS.iter().map(|c| c.usage.len()).max().unwrap_or(0);
    for c in COMMANDS {
        writeln!(out, "  {:width$}  {}", c.usage, c.about).ok();
    }
    writeln!(out, "  {:width$}  {}", "version", VERSION_ABOUT).ok();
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
        Reply::Themes(t) => {
            writeln!(out, "appearance: {}", t.appearance).ok();
            for th in &t.themes {
                let mark = if th.current { "*" } else { " " };
                let user = if th.user { "  (yours)" } else { "" };
                let changed = if th.changed { "  (changed)" } else { "" };
                writeln!(out, "{mark} {:<5}  {:<16}  {}{user}{changed}", th.appearance, th.id, th.name).ok();
            }
            for b in &t.broken {
                writeln!(out, "  BROKEN: {b}").ok();
            }
            write!(out, "themes folder: {}", t.folder).ok();
        }
        Reply::Theme(t) => {
            writeln!(out, "{}", t.theme.trim_end()).ok();
            if t.changes.is_empty() {
                write!(out, "\n# {} ({}) has no changes.", t.name, t.id).ok();
            } else {
                write!(out, "\n# Your changes to {} ({}); `rycast theme reset` drops them:\n{}", t.name, t.id, t.changes.trim_end()).ok();
            }
        }
        Reply::Aliases { aliases } => {
            for a in aliases {
                writeln!(out, "{:<12}  {}", a.alias, a.action).ok();
            }
        }
        Reply::Favorites { favorites } => {
            for (n, f) in favorites.iter().enumerate() {
                writeln!(out, "{:>2}  {:<32}  {:<12}  {}", n + 1, f.title, f.kind, f.action).ok();
            }
        }
        Reply::Plugins { plugins } => {
            for p in plugins {
                writeln!(out, "{} ({}, {}{})", p.name, p.id, p.origin.name(), if p.enabled { "" } else { ", disabled" }).ok();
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
            if let Some(q) = &ai.question {
                writeln!(out, "question: {q}\n  (answer with `rycast ai answer TEXT`, or `rycast ai dismiss`)").ok();
            }
            if let Some(model) = &ai.model {
                writeln!(out, "model: {model}").ok();
            }
            if let Some(chat) = &ai.chat {
                writeln!(out, "chat {}: {}", chat.id, chat.title).ok();
            }
            for c in &ai.background {
                writeln!(out, "background chat {}: {} ({})", c.id, c.title, c.state.map_or("idle", |s| s.name())).ok();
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
                let state = c.state.map(|s| format!("  ({})", s.name())).unwrap_or_default();
                writeln!(out, "{}  {:>3} turns  {}{state}", c.id, c.turns, c.title).ok();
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
        Reply::Answer { text } => out.push_str(text),
        Reply::Preview { shots } => {
            for (i, shot) in shots.iter().enumerate() {
                if i > 0 {
                    out.push('\n');
                }
                write!(out, "{}: {}", shot.shows, shot.image.as_deref().unwrap_or("(not drawn)")).ok();
                for p in &shot.problems {
                    write!(out, "\n  ! {p}").ok();
                }
            }
        }
        Reply::Models { models, picked_default } => {
            if *picked_default {
                writeln!(out, "asking with OpenCode's default (rycast ai model MODEL picks another)").ok();
            }
            for m in models {
                let mark = if m.picked { "*" } else { " " };
                let default = if m.default { "  (default)" } else { "" };
                writeln!(out, "{mark} {:<40} {}  [{}]{default}", m.id, m.name, m.provider).ok();
            }
        }
        Reply::Servers { servers, error } => {
            if servers.is_empty() {
                writeln!(out, "no MCP servers from OpenCode yet (set them up in OpenCode; open Quick AI to refresh)").ok();
            }
            for x in servers {
                writeln!(out, "@{:<20} {:<24} {}", x.name, x.title, x.status).ok();
            }
            if let Some(e) = error {
                writeln!(out, "(the last refresh failed: {e})").ok();
            }
        }
        Reply::Tools { tools } => {
            for t in tools {
                let policy = match t.policy {
                    crate::proto::Policy::Read => "read",
                    crate::proto::Policy::Act => "act",
                    crate::proto::Policy::Hidden => "hidden",
                };
                writeln!(out, "{:<16} {policy:<5} {}", t.name, t.description).ok();
            }
        }
        Reply::Tasks { tasks } => {
            if tasks.is_empty() {
                writeln!(out, "no background tasks").ok();
            }
            for t in tasks {
                writeln!(out, "{}  [{}]  {}", t.id, if t.on { "on" } else { "off" }, t.status).ok();
                writeln!(out, "    runs {}", t.triggers.join("; ")).ok();
                let times: Vec<String> = [t.last_run.as_ref().map(|r| format!("last {r}")), t.next_run.as_ref().map(|r| format!("next {r}"))].into_iter().flatten().collect();
                if !times.is_empty() {
                    writeln!(out, "    {}", times.join(", ")).ok();
                }
                if let Some(e) = &t.last_error {
                    writeln!(out, "    error: {e}").ok();
                }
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

/// Checks each row's CLI example: it parses to the row's own command. Returns the problems.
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
    writeln!(out, "| `rycast version` | {VERSION_ABOUT} |").ok();
    out.push_str(
        "\n## Exit codes\n\n| Code | Meaning |\n| --- | --- |\n| 0 | done, or nothing to change |\n| 1 | Rycast refused or failed it (the reply's `code` says why) |\n| 2 | usage error |\n| 3 | Rycast isn't running |\n\n\
## Error codes\n\n`not-found`, `invalid`, `busy`, `conflict`, `outdated`, `timeout`, `not-running`, `failed`.\n",
    );
    out
}

/// `rycast version`: this binary's version, and the running app's when it's another build (a
/// Homebrew upgrade replaces the app on disk, not the one running). Never fails: with no app
/// running it's just this build.
fn version_report(version: &str, data_dir: &std::path::Path, json: bool) -> String {
    let running = match crate::transport::send(&crate::transport::socket_path(data_dir), Command::Status) {
        Reply::Status(st) => Running::Build(st.version),
        // It speaks another protocol: some other build, which one we can't read.
        Reply::Error { code: ErrorCode::Outdated, .. } => Running::Unreadable,
        _ => Running::Nothing,
    };
    if json {
        let running = match &running {
            Running::Build(v) => serde_json::Value::String(v.clone()),
            Running::Unreadable => serde_json::Value::String("unknown".into()),
            Running::Nothing => serde_json::Value::Null,
        };
        return serde_json::json!({ "version": version, "running": running }).to_string();
    }
    let restart = format!("quit and reopen Rycast to run {version}");
    match running {
        Running::Build(r) if r != version => format!("Rycast {version}\nrunning: Rycast {r} ({restart})"),
        Running::Unreadable => format!("Rycast {version}\nrunning: another Rycast build ({restart})"),
        _ => format!("Rycast {version}"),
    }
}

/// What `rycast version` found running.
enum Running {
    Build(String),
    Unreadable,
    Nothing,
}

/// The CLI's whole run: parse, send, print. Returns the exit code.
pub fn run(args: &[String], version: &str, data_dir: &std::path::Path) -> i32 {
    let (command, json) = match parse(args) {
        Ok(Parsed::Help) => {
            write!(std::io::stdout(), "{}", usage()).ok();
            return exit::OK;
        }
        Ok(Parsed::Version { json }) => {
            writeln!(std::io::stdout(), "{}", version_report(version, data_dir, json)).ok();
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
