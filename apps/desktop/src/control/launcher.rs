//! Answers for the launcher, search and actions: each goes through the launcher's own state
//! machine (`launcher::view::dispatch`) or the function a key press calls.

use rune::{TextEdit, Tx};
use rycast_catalog::RANK_LIMIT;
use rycast_control::proto::{ItemInfo, LauncherReport, Row, StatusReport};
use rycast_control::{CONTROL_VERSION, ErrorCode, Reply};

use crate::App;
use crate::launcher::items::{self, Target};
use crate::launcher::{Event, Phase, view};
use crate::shell::actions::ActionId;
use crate::shell::core::core;

fn phase_name(p: Phase) -> &'static str {
    match p {
        Phase::Hidden => "hidden",
        Phase::Open { .. } => "open",
        Phase::Actions { .. } => "actions",
        Phase::Asking { .. } => "asking",
    }
}

pub fn status(s: &App, uptime_ms: u64) -> Reply {
    let refused = s.kernel.slots.get(&crate::shell::hotkeys::HOTKEYS).refused.iter().map(|(a, r)| format!("{a}: {r}")).collect();
    Reply::Status(Box::new(StatusReport {
        version: env!("CARGO_PKG_VERSION").to_owned(),
        protocol: CONTROL_VERSION,
        pid: std::process::id(),
        launcher: phase_name(s.launcher.phase).to_owned(),
        items: core(s).catalog.len(),
        plugins: crate::plugin_host::state(s).snapshots.len(),
        plugin_errors: s.plugins.errors().iter().map(ToString::to_string).collect(),
        refused_hotkeys: refused,
        uptime_ms,
    }))
}

/// Sets the search field's text as typing would, caret at the end.
fn set_query(s: &mut App, text: &str, tx: &mut Tx) {
    let mut query = TextEdit::new(text);
    query.set_caret(text.len());
    query.focused = true;
    s.launcher.query = query;
    view::query_changed(s, tx);
}

pub fn open(s: &mut App, query: Option<String>, tx: &mut Tx) -> Reply {
    let was_hidden = s.launcher.phase == Phase::Hidden;
    if was_hidden {
        view::dispatch(s, Event::Summon, tx);
    }
    if let Some(q) = query {
        set_query(s, &q, tx);
    }
    if was_hidden { Reply::done("opened") } else { Reply::unchanged("already open") }
}

pub fn hide(s: &mut App, tx: &mut Tx) -> Reply {
    if s.launcher.phase == Phase::Hidden {
        return Reply::unchanged("already hidden");
    }
    view::dispatch(s, Event::Dismiss, tx);
    Reply::done("hidden")
}

pub fn toggle(s: &mut App, tx: &mut Tx) -> Reply {
    view::dispatch(s, Event::Summon, tx);
    Reply::done(phase_name(s.launcher.phase))
}

fn open_or_busy(s: &App) -> Result<(), Reply> {
    match s.launcher.phase {
        Phase::Hidden => Err(Reply::error(ErrorCode::Busy, "the launcher is hidden (rycast open)")),
        _ => Ok(()),
    }
}

pub fn type_text(s: &mut App, text: String, tx: &mut Tx) -> Reply {
    if let Err(r) = open_or_busy(s) {
        return r;
    }
    if !matches!(s.launcher.phase, Phase::Open { .. } | Phase::Actions { .. }) {
        return Reply::error(ErrorCode::Busy, "a permission question is showing (submit or back)");
    }
    set_query(s, &text, tx);
    Reply::done(format!("{} rows", view::count(s)))
}

pub fn pick(s: &mut App, row: usize, tx: &mut Tx) -> Reply {
    if let Err(r) = open_or_busy(s) {
        return r;
    }
    let count = view::count(s);
    if row >= count {
        return Reply::error(ErrorCode::NotFound, format!("row {row} isn't showing ({count} rows)"));
    }
    view::dispatch(s, Event::Pick { index: row, count }, tx);
    Reply::done(format!("picked row {row}"))
}

pub fn submit(s: &mut App, tx: &mut Tx) -> Reply {
    if let Err(r) = open_or_busy(s) {
        return r;
    }
    view::on_enter(s, tx);
    Reply::done(format!("submitted; the launcher is {}", phase_name(s.launcher.phase)))
}

pub fn back(s: &mut App, tx: &mut Tx) -> Reply {
    if let Err(r) = open_or_busy(s) {
        return r;
    }
    view::escape(s, tx);
    Reply::done(format!("the launcher is {}", phase_name(s.launcher.phase)))
}

fn target(t: &Target) -> String {
    match t {
        Target::Action(id) | Target::Fallback(id) => id.to_string(),
        Target::Argument { key, text, .. } => format!("{key} {text}").trim_end().to_owned(),
        Target::ViewItem(i) => format!("view-item:{i}"),
        Target::AskAi => "ask-ai".to_owned(),
        Target::Answer(a) => format!("answer:{}", a.copy),
    }
}

pub fn report(s: &App) -> Reply {
    let rows = if s.launcher.phase == Phase::Hidden { Vec::new() } else { items::rows(s) };
    let picked = match s.launcher.phase {
        Phase::Open { picked } | Phase::Asking { picked } => picked,
        Phase::Actions { picked, .. } => picked,
        Phase::Hidden => 0,
    };
    Reply::Launcher(Box::new(LauncherReport {
        phase: phase_name(s.launcher.phase).to_owned(),
        picked,
        query: s.launcher.query.text.clone(),
        view: s.launcher.stack.last().map(|f| f.title.clone()),
        depth: s.launcher.stack.len(),
        screen: s.launcher.stack.last().and_then(screen),
        asking: crate::plugin_host::engines::question(s).map(|(name, perm, doc)| format!("{name} wants `{perm}`: {doc}")),
        rows: rows
            .iter()
            .map(|r| Row { target: target(&r.target), title: r.title.clone(), detail: r.detail.clone(), badge: r.badge.clone() })
            .collect(),
    }))
}

/// What the top view shows besides rows, for agents that can't see the panel.
fn screen(f: &crate::launcher::views::Frame) -> Option<String> {
    use crate::launcher::views::{Content, ViewKind};
    match &f.content {
        Content::Loading => Some("loading (the plugin's render hasn't answered yet)".to_owned()),
        Content::Failed(e) => Some(format!("failed: {e}")),
        Content::Ready { data, fields, .. } => match &data.kind {
            ViewKind::Detail { markdown, metadata } => {
                let meta: String = metadata.iter().map(|(k, v)| format!("\n  {k}: {v}")).collect();
                Some(format!("{markdown}{meta}"))
            }
            ViewKind::Form { .. } => Some(format!("form:{}", crate::launcher::form::describe(data, fields))),
            _ => None,
        },
    }
}

fn info(s: &App, item: &rycast_catalog::Item) -> ItemInfo {
    let c = core(s);
    ItemInfo {
        action: item.key.clone(),
        title: item.title.clone(),
        kind: item.kind.label().to_owned(),
        detail: item.detail().to_owned(),
        path: item.target.as_ref().map(|p| p.display().to_string()),
        alias: c.catalog.aliases().get(&item.key).map(str::to_owned),
        hotkey: s.kernel.hotkeys.chord(&item.key).map(str::to_owned),
    }
}

/// Root search: the catalog ranked exactly as one keystroke ranks it (`launcher::items`).
pub fn search(s: &App, query: &str, limit: Option<usize>) -> Reply {
    let c = core(s);
    let start = std::time::Instant::now();
    let ranked = c.catalog.rank(query, rycast_platform::wall_ms(), limit.unwrap_or(RANK_LIMIT).min(RANK_LIMIT));
    let micros = start.elapsed().as_micros() as u64;
    let items = ranked.into_iter().map(|item| info(s, item)).collect();
    Reply::Items { items, micros }
}

pub fn actions(s: &App, prefix: Option<&str>) -> Reply {
    let mut items: Vec<ItemInfo> =
        core(s).catalog.items().filter(|i| prefix.is_none_or(|p| i.key.starts_with(p))).map(|item| info(s, item)).collect();
    items.sort_by(|a, b| a.action.cmp(&b.action));
    Reply::Items { items, micros: 0 }
}

pub fn run(s: &mut App, action: &str, query: Option<&str>, argument: Option<&str>, tx: &mut Tx) -> Reply {
    let result = action.parse::<ActionId>().and_then(|id| crate::shell::actions::run(s, &id, query, argument, tx));
    match result {
        Ok(()) => Reply::done(format!("ran {action}")),
        Err(e) => Reply::error(ErrorCode::NotFound, e),
    }
}
