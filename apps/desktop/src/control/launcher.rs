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
        Phase::Peek { .. } => "quicklook",
        Phase::Asking { .. } => "asking",
        Phase::Dropdown { .. } => "dropdown",
        Phase::Arguments { .. } => "arguments",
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
pub fn set_query(s: &mut App, text: &str, tx: &mut Tx) {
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
    if !matches!(s.launcher.phase, Phase::Open { .. } | Phase::Actions { .. } | Phase::Dropdown { .. }) {
        return Reply::error(ErrorCode::Busy, "a permission question is showing (submit or back)");
    }
    // With ⌘K or ⌘P open, the text goes to the menu's search field, as typing does.
    if matches!(s.launcher.phase, Phase::Actions { .. } | Phase::Dropdown { .. }) {
        let mut find = TextEdit::new(&text);
        find.set_caret(text.len());
        find.focused = true;
        s.launcher.find = find;
        view::dispatch(s, Event::FindEdited, tx);
    } else {
        set_query(s, &text, tx);
    }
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

/// Picks a choice in the top view's search bar dropdown, as ⌘P, the arrows and ↵ do.
pub fn filter(s: &mut App, value: &str, tx: &mut Tx) -> Reply {
    if let Err(r) = open_or_busy(s) {
        return r;
    }
    let Some(d) = s.launcher.stack.last().and_then(|f| f.data()).and_then(|d| d.dropdown.as_ref()) else {
        return Reply::error(ErrorCode::NotFound, "the view showing has no dropdown");
    };
    let Some(index) = crate::plugin_host::live::find_filter(s, value) else {
        let choices = d.options.iter().map(|o| o.value.as_str()).collect::<Vec<_>>().join(", ");
        return Reply::error(ErrorCode::NotFound, format!("no choice `{value}` (choices: {choices})"));
    };
    if !matches!(s.launcher.phase, Phase::Dropdown { .. }) {
        crate::launcher::list::toggle_dropdown(s, tx);
    }
    // The menu's search field may hide it: pick it among the choices showing.
    let shown = crate::launcher::list::choices(s);
    let Some(index) = shown.iter().position(|&n| n == index) else {
        return Reply::error(ErrorCode::NotFound, format!("`{value}` is hidden by the dropdown's search text"));
    };
    let count = shown.len();
    view::dispatch(s, Event::Pick { index, count }, tx);
    view::dispatch(s, Event::Submit { count }, tx);
    Reply::done(format!("filtering by {value}"))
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

/// ⌘K, as the keyboard sends it.
pub fn panel(s: &mut App, tx: &mut Tx) -> Reply {
    if let Err(r) = open_or_busy(s) {
        return r;
    }
    let count = crate::launcher::actions::for_picked(s, picked(s)).len();
    if count == 0 && !matches!(s.launcher.phase, Phase::Actions { .. }) {
        return Reply::error(ErrorCode::NotFound, "the picked row has no actions");
    }
    view::dispatch(s, Event::ToggleActions { count }, tx);
    Reply::done(format!("the launcher is {}", phase_name(s.launcher.phase)))
}

/// ⌘Y, as the keyboard sends it.
pub fn quick_look(s: &mut App, tx: &mut Tx) -> Reply {
    if let Err(r) = open_or_busy(s) {
        return r;
    }
    if !matches!(s.launcher.phase, Phase::Peek { .. }) && crate::launcher::actions::preview_path(s, picked(s)).is_none() {
        return Reply::error(ErrorCode::NotFound, "the picked row has no file to preview");
    }
    crate::launcher::peek::toggle(s, tx);
    Reply::done(format!("the launcher is {}", phase_name(s.launcher.phase)))
}

/// The picked row (under the panel, when it shows).
fn picked(s: &App) -> usize {
    match s.launcher.phase {
        Phase::Open { picked } | Phase::Asking { picked } | Phase::Peek { picked } | Phase::Actions { row: picked, .. } | Phase::Dropdown { row: picked, .. } | Phase::Arguments { picked } => picked,
        Phase::Hidden => 0,
    }
}

fn target(t: &Target) -> String {
    match t {
        Target::Action(id) | Target::Fallback(id) => id.to_string(),
        Target::Argument { key, text, .. } => format!("{key} {text}").trim_end().to_owned(),
        Target::ViewItem(i) => format!("view-item:{i}"),
        Target::AskAi => "ask-ai".to_owned(),
        Target::Mention(server) => format!("mention:{server}"),
        Target::Answer(a) => format!("answer:{}", a.copy),
    }
}

/// The argument fields showing: each placeholder (`*` when required) and its value.
fn arguments_screen(s: &App) -> Option<String> {
    let fields = crate::launcher::arguments::report(s);
    (!fields.is_empty()).then(|| format!("arguments: {}", fields.join(" | ")))
}

pub fn report(s: &App) -> Reply {
    let rows = if s.launcher.phase == Phase::Hidden { Vec::new() } else { items::rows(s) };
    let picked = match s.launcher.phase {
        Phase::Open { picked } | Phase::Asking { picked } | Phase::Peek { picked } | Phase::Arguments { picked } => picked,
        Phase::Actions { picked, .. } | Phase::Dropdown { picked, .. } => picked,
        Phase::Hidden => 0,
    };
    Reply::Launcher(Box::new(LauncherReport {
        phase: phase_name(s.launcher.phase).to_owned(),
        picked,
        query: s.launcher.query.text.clone(),
        view: s.launcher.stack.last().map(|f| f.title.clone()),
        depth: s.launcher.stack.len(),
        screen: arguments_screen(s).or_else(|| peek_screen(s)).or_else(|| s.launcher.stack.last().and_then(|f| screen(f, &s.launcher.query.text))),
        asking: crate::plugin_host::alert::question(s).map(|q| match q {
            crate::plugin_host::alert::Question::Permission { name, permission, doc, .. } => format!("{name} wants `{permission}`: {doc}"),
            crate::plugin_host::alert::Question::Confirm(a) => format!("{} asks: {}{} ({} / {})", a.name, a.title, a.message.as_deref().map(|m| format!(" ({m})")).unwrap_or_default(), a.primary.title, a.dismiss.title),
        }),
        rows: rows
            .iter()
            .map(|r| Row { target: target(&r.target), title: r.title.clone(), detail: r.detail.clone(), badge: r.badge.clone() })
            .collect(),
        actions: match s.launcher.phase {
            // As drawn: what the menu's search field leaves, numbered as `rycast pick` takes them.
            Phase::Actions { row, menu, .. } => crate::launcher::actions::shown(s, row, menu)
                .into_iter()
                .map(|(_, a)| a)
                .enumerate()
                .map(|(i, a)| {
                    let target = if matches!(a.kind, crate::launcher::actions::Kind::Submenu(_)) { format!("submenu:{i}") } else { format!("action:{i}") };
                    Row { target, badge: a.label(), title: a.title, detail: a.heading.unwrap_or_default() }
                })
                .collect(),
            _ => Vec::new(),
        },
    }))
}

/// Quick Look's preview, for agents that can't see it.
fn peek_screen(s: &App) -> Option<String> {
    use crate::launcher::peek::{Body, Preview};
    if !matches!(s.launcher.phase, Phase::Peek { .. }) {
        return None;
    }
    Some(match &s.launcher.preview {
        Preview::Closed | Preview::Nothing => "quick look: nothing to preview".to_owned(),
        Preview::Loading { path } => format!("quick look: {} (loading)", path.display()),
        Preview::Ready { path, content } => {
            let body = match &content.body {
                Body::Text { text, .. } => text.lines().take(5).collect::<Vec<_>>().join("\n"),
                Body::Folder { entries, more } => format!("{} entries{}", entries.len() + more, entries.first().map(|(n, _)| format!(", first {n}")).unwrap_or_default()),
                Body::Binary => "no preview for this kind of file".to_owned(),
                Body::Failed(e) => format!("failed: {e}"),
            };
            format!("quick look: {} ({})\n{body}", path.display(), content.facts.join(" · "))
        }
    })
}

/// What the top view shows besides rows, for agents that can't see the panel.
fn screen(f: &crate::launcher::views::Frame, query: &str) -> Option<String> {
    use crate::launcher::views::{Content, ViewKind};
    match &f.content {
        Content::Loading => Some("loading (the plugin's render hasn't answered yet)".to_owned()),
        Content::Failed(e) => Some(format!("failed: {e}")),
        Content::Ready { data, fields, .. } => match &data.kind {
            ViewKind::Detail { markdown, metadata } => {
                Some(format!("{markdown}{}", crate::launcher::metadata::describe(metadata)))
            }
            ViewKind::Form { .. } => Some(format!("form:{}", crate::launcher::form::describe(data, fields))),
            ViewKind::List | ViewKind::Grid { .. } => {
                // What the rows alone don't say: the filter, loading, the empty view, more pages.
                let mut notes = Vec::new();
                if let Some(d) = &data.dropdown {
                    let choices = d.options.iter().map(|o| o.value.as_str()).collect::<Vec<_>>().join(", ");
                    let name = d.tooltip.as_deref().unwrap_or("filter");
                    notes.push(format!("{name}: {} (choices: {choices}; `rycast filter VALUE`)", f.live.filter.as_deref().unwrap_or("-")));
                }
                if data.loading {
                    notes.push("loading".to_owned());
                }
                if let (Some(e), true) = (&data.empty, f.rows(query).is_empty()) {
                    notes.push(format!("empty view: {}{}", e.title.as_deref().unwrap_or("No Results"), e.description.as_deref().map(|d| format!(" ({d})")).unwrap_or_default()));
                }
                if data.pagination != crate::launcher::views::Pagination::Done {
                    notes.push("more rows load as the pick nears the end".to_owned());
                }
                (!notes.is_empty()).then(|| notes.join("\n"))
            }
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

pub fn run(s: &mut App, action: &str, launch: crate::shell::actions::Launch, tx: &mut Tx) -> Reply {
    let result = action.parse::<ActionId>().and_then(|id| crate::shell::actions::run(s, &id, launch, tx));
    match result {
        Ok(()) => Reply::done(format!("ran {action}")),
        Err(e) => Reply::error(ErrorCode::NotFound, e),
    }
}
