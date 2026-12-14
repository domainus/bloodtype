//! The host's own small lists that built-in actions open: Open With (the installed apps, to open
//! a file or URL in) and Pick Date (dates to pick for a plugin's PickDate action, Raycast's
//! `Action.PickDate`). Both are frames on the back stack, searched with the view's search field.

use rune::Tx;
use rycast_catalog::Kind as ItemKind;
use serde_json::Value as Json;

use super::actions::{Action, Kind, action};
use super::views::{Content, Frame, Source, ViewData, ViewItem, ViewKind};
use super::{Event, Phase};
use crate::App;
use crate::shell::core::core;

/// The frame for `source`, its query and pick saved to come back to.
fn frame(s: &App, source: Source, title: &str) -> Frame {
    let picked = match s.launcher.phase {
        Phase::Open { picked } | Phase::Actions { row: picked, .. } | Phase::Peek { picked } => picked,
        _ => 0,
    };
    Frame { source, title: title.to_owned(), props: Json::Null, content: Content::Loading, saved_query: s.launcher.query.text.clone(), saved_picked: picked, generation: 0, live: Default::default(), then: None }
}

fn push(s: &mut App, mut f: Frame, data: ViewData, tx: &mut Tx) {
    f.land(data);
    s.launcher.query.clear();
    s.launcher.query.focused = true;
    s.launcher.stack.push(f);
    super::view::dispatch(s, Event::Pushed, tx);
}

/// Open With: every installed app, by name; picking one opens `target` in it.
pub fn open_with(s: &mut App, target: &str, tx: &mut Tx) {
    let mut apps: Vec<ViewItem> = core(s)
        .catalog
        .items()
        .filter(|i| i.kind == ItemKind::App && i.target.is_some())
        .map(|i| ViewItem { id: i.key.clone(), title: i.title.clone(), icon: i.icon.clone(), ..ViewItem::default() })
        .collect();
    apps.sort_by_key(|a| a.title.to_lowercase());
    let shown = std::path::Path::new(target).file_name().map_or_else(|| target.to_owned(), |n| n.to_string_lossy().into_owned());
    let data = ViewData { kind: ViewKind::List, title: Some(format!("Open {shown} With")), placeholder: Some("Search apps".into()), items: apps, ..ViewData::default() };
    let f = frame(s, Source::OpenWith { target: target.to_owned() }, "Open With");
    push(s, f, data, tx);
}

/// Pick Date for action `action` of the view showing, picked on row `item`.
pub fn pick_date(s: &mut App, action: String, item: Option<String>, tx: &mut Tx) {
    let f = frame(s, Source::PickDate { action, item }, "Pick Date");
    let data = dates(s, "");
    push(s, f, data, tx);
}

/// The search field changed under Pick Date: the typed date leads, the presets that match follow.
pub fn typed(s: &mut App) {
    if !matches!(s.launcher.stack.last().map(|f| &f.source), Some(Source::PickDate { .. })) {
        return;
    }
    let q = s.launcher.query.text.clone();
    let data = dates(s, &q);
    if let Some(f) = s.launcher.stack.last_mut() {
        f.land(data);
    }
}

/// Raycast's Pick Date offers the same few: today, tomorrow, a week and a month out.
const PRESETS: &[(&str, &str)] = &[("Today", "today"), ("Tomorrow", "tomorrow"), ("Next Week", "today + 1 week"), ("Next Month", "today + 1 month")];

fn dates(s: &App, query: &str) -> ViewData {
    let q = query.trim();
    let row = |title: String, (at, timed): (jiff::Zoned, bool)| {
        let shown = at.strftime(if timed { "%a %-d %b %Y, %H:%M" } else { "%a %-d %b %Y" }).to_string();
        // Midnight local when only a day was picked, so `new Date(date)` lands on that day.
        let at = if timed { at } else { at.start_of_day().unwrap_or(at) };
        ViewItem { id: at.strftime("%Y-%m-%dT%H:%M:%S%:z").to_string(), title, subtitle: Some(shown), icon: rycast_catalog::Icon::Glyph("📅".into()), ..ViewItem::default() }
    };
    let mut items = Vec::new();
    if !q.is_empty()
        && let Some(m) = typed_date(s, q)
    {
        items.push(row(q.to_owned(), m));
    }
    let lower = q.to_lowercase();
    for (title, expr) in PRESETS {
        if (lower.is_empty() || title.to_lowercase().contains(&lower))
            && let Some(m) = typed_date(s, expr)
        {
            items.push(row((*title).to_owned(), m));
        }
    }
    ViewData { kind: ViewKind::List, title: Some("Pick Date".into()), placeholder: Some("Type a date: dec 25, tomorrow 9am, 2026-12-25".into()), items, searching: super::views::Searching::Plugin, ..ViewData::default() }
}

/// A typed date, read by the calculator: `dec 25`, `tomorrow`, `5pm`, and a day then a time
/// (`dec 25 9am`, `tomorrow 17:30`), which the calculator alone reads as neither.
fn typed_date(s: &App, q: &str) -> Option<(jiff::Zoned, bool)> {
    let read = |t: &str| rycast_feature_calculator::moment(s, t).map(|(at, p)| (at, p == rycast_calc::Precision::Minute));
    if let Some(m) = read(q) {
        return Some(m);
    }
    let (day, time) = q.rsplit_once(' ')?;
    let ((day, _), (time, true)) = (read(day)?, read(time)?) else { return None };
    day.with().time(time.time()).build().ok().map(|at| (at, true))
}

/// The ⌘K actions in Open With and Pick Date: their one action, for the picked row.
pub fn actions(s: &App, item: Option<usize>) -> Vec<Action> {
    let Some(frame) = s.launcher.stack.last() else { return Vec::new() };
    let Some(it) = item.and_then(|i| frame.data()?.items.get(i)) else { return Vec::new() };
    match &frame.source {
        Source::OpenWith { target } => match core(s).catalog.get(&it.id).and_then(|i| i.target.clone()) {
            Some(app) => vec![action(&format!("Open in {}", it.title), Some("↵"), Kind::OpenIn { app, target: target.clone() })],
            None => Vec::new(),
        },
        Source::PickDate { .. } => vec![action("Pick Date", Some("↵"), Kind::DatePicked(it.id.clone()))],
        _ => Vec::new(),
    }
}

/// A date was picked: back to the view, whose `onAction` gets it.
pub fn picked(s: &mut App, date: String, tx: &mut Tx) {
    let Some(Source::PickDate { action, item }) = s.launcher.stack.last().map(|f| f.source.clone()) else { return };
    super::view::pop(s, tx);
    crate::plugin_host::view_action(s, &action, item, Some(date));
}
