//! A list or grid view's life between renders: the search bar dropdown's filter (`onDropdownChange`,
//! `storeValue`), throttled `onSearch`, `onLoadMore` pages, `onSelectionChange`, and what a landed
//! render asks of the launcher (`searchText`, `selectedItemId`).

use std::collections::BTreeMap;

use rune::{TextEdit, Tx};
use rycast_plugin_runtime::{Data, Target, ViewHook};
use rycast_store::Doc;

use super::{Ask, Purpose, invoke, render, state};
use crate::App;
use crate::launcher::items::{self, Target as RowTarget};
use crate::launcher::views::{Frame, Pagination, Paging, Searching, Source, Throttle};
use crate::launcher::{Event, Phase};
use crate::shell::core::core;

/// Dropdown picks kept across launches (`storeValue`), keyed `plugin/view`.
const FILTERS: Doc<BTreeMap<String, String>> = Doc::new("filters");

/// How long typing must pause before a throttled `onSearch` (Raycast's `throttle`).
const THROTTLE_SECS: f64 = 0.2;

const THROTTLE_WAKE: rune::WakeKey = rune::WakeKey::new(0x0074_6872_6f74); // "throt"

/// Whether the top view's plugin defines `hook`.
fn has(s: &App, hook: ViewHook) -> bool {
    let Some(Source::Plugin { plugin, view }) = s.launcher.stack.last().map(|f| &f.source) else { return false };
    state(s).snapshots.iter().find(|p| &p.plugin == plugin).and_then(|p| p.views.iter().find(|v| &v.id == view)).is_some_and(|v| v.hooks.contains(&hook))
}

fn plugin_view(f: &Frame) -> Option<(String, String)> {
    match &f.source {
        Source::Plugin { plugin, view } => Some((plugin.clone(), view.clone())),
        _ => None,
    }
}

/// The picked row of the top view, by its item id.
fn picked_id(s: &App) -> Option<String> {
    let row = match s.launcher.phase {
        Phase::Open { picked } | Phase::Actions { row: picked, .. } | Phase::Dropdown { row: picked, .. } | Phase::Peek { picked } => picked,
        Phase::Asking { .. } | Phase::Arguments { .. } | Phase::Hidden => return None,
    };
    let data = s.launcher.stack.last()?.data()?;
    match items::rows(s).get(row)?.target {
        RowTarget::ViewItem(i) => data.items.get(i).map(|it| it.id.clone()),
        _ => None,
    }
}

/// A render of the top view landed (asked with `asked`): apply what it asks of the launcher.
pub fn landed(s: &mut App, asked: &str, tx: &mut Tx) {
    let Some(frame) = s.launcher.stack.last() else { return };
    let Some(data) = frame.data() else { return };
    let (search_text, selected) = (data.search_text.clone(), data.selected.clone());
    // A remembered pick replaces the plugin's default the first time the view lands.
    if let (Some(d), Some((plugin, view))) = (&data.dropdown, plugin_view(frame))
        && d.store
        && frame.generation == 1
        && let Some(v) = core(s).store.read(&FILTERS).get(&format!("{plugin}/{view}")).cloned()
        && d.options.iter().any(|o| o.value == v)
        && frame.live.filter.as_ref() != Some(&v)
    {
        if let Some(f) = s.launcher.stack.last_mut() {
            f.live.filter = Some(v);
        }
        render(s, Ask::Render);
        return;
    }
    // Controlled search text: only a change the plugin made, never an echo of older typing.
    if let Some(t) = search_text
        && t != asked
        && t != s.launcher.query.text
    {
        let mut q = TextEdit::new(t.as_str());
        q.set_caret(t.len());
        q.focused = true;
        s.launcher.query = q;
        crate::launcher::view::query_changed(s, tx);
    }
    if let Some(id) = selected {
        let rows = items::rows(s);
        let data = s.launcher.stack.last().and_then(Frame::data);
        let at = rows.iter().position(|r| matches!(r.target, RowTarget::ViewItem(i) if data.and_then(|d| d.items.get(i)).is_some_and(|it| it.id == id)));
        if let Some(index) = at {
            crate::launcher::view::dispatch(s, Event::Pick { index, count: rows.len() }, tx);
        }
    }
    follow(s);
}

/// The text in a view's search field changed: a searchable view asks its plugin now, or once
/// typing pauses.
pub fn typed(s: &mut App) {
    let Some(frame) = s.launcher.stack.last_mut() else { return };
    match frame.data().map(|d| d.searching) {
        Some(Searching::PluginThrottled) => frame.live.throttle = Throttle::Typed,
        Some(Searching::Plugin) => render(s, Ask::Search),
        Some(Searching::Host) | None => {}
    }
}

/// The frame clock: a throttled search comes due.
pub fn tick(s: &mut App, now: f64, tx: &mut Tx) {
    let Some(frame) = s.launcher.stack.last_mut() else { return };
    match frame.live.throttle {
        Throttle::Idle => {}
        Throttle::Typed => {
            frame.live.throttle = Throttle::Due { at: now + THROTTLE_SECS };
            tx.wake_at_key(THROTTLE_WAKE, now + THROTTLE_SECS);
        }
        Throttle::Due { at } if now >= at => {
            frame.live.throttle = Throttle::Idle;
            render(s, Ask::Search);
        }
        Throttle::Due { .. } => {}
    }
}

/// Tells the plugin when the picked row changed (`onSelectionChange`), and asks for the next
/// page once the pick nears the end (`onLoadMore`). Runs after every launcher transition.
pub fn follow(s: &mut App) {
    if !matches!(s.launcher.stack.last().map(|f| &f.source), Some(Source::Plugin { .. })) {
        return;
    }
    let id = picked_id(s);
    let count = items::rows(s).len();
    let Some(frame) = s.launcher.stack.last_mut() else { return };
    let Some(data) = frame.data() else { return };
    let near_end = match (data.pagination, frame.live.paging) {
        (Pagination::More { ahead }, Paging::Idle) => match s.launcher.phase {
            Phase::Open { picked } => picked + ahead >= count,
            _ => false,
        },
        _ => false,
    };
    let changed = frame.live.selection != id;
    frame.live.selection = id.clone();
    let props = Data::from_json(&frame.props);
    let Some((plugin, view)) = plugin_view(frame) else { return };
    if near_end {
        load_more(s);
    }
    if changed && has(s, ViewHook::SelectionChange) {
        let args = vec![id.map_or(Data::Nil, Data::String), props];
        invoke(s, &plugin, Target::View(view, ViewHook::SelectionChange), args, Purpose::Nav { plugin: plugin.clone() });
    }
}

/// Asks the top view for its next page (`onLoadMore`) when it has one to give and none is on
/// the way: once the pick nears the end, or the list is scrolled near its end by wheel or
/// trackpad (as Raycast's lists load more). True when it asked.
pub fn load_more(s: &mut App) -> bool {
    let more = s.launcher.stack.last().is_some_and(|f| matches!(f.source, Source::Plugin { .. }) && f.live.paging == Paging::Idle && matches!(f.data().map(|d| d.pagination), Some(Pagination::More { .. })));
    if !more || !has(s, ViewHook::LoadMore) {
        return false;
    }
    if let Some(f) = s.launcher.stack.last_mut() {
        f.live.paging = Paging::Loading;
    }
    render(s, Ask::LoadMore);
    true
}

/// Picks dropdown choice `index` of the top view: remembers it, tells the plugin, renders again.
pub fn pick_filter(s: &mut App, index: usize) {
    let Some(frame) = s.launcher.stack.last_mut() else { return };
    let Some(d) = frame.data().and_then(|d| d.dropdown.as_ref()) else { return };
    let Some(value) = d.options.get(index).map(|o| o.value.clone()) else { return };
    let store = d.store;
    frame.live.filter = Some(value.clone());
    let props = Data::from_json(&frame.props);
    let Some((plugin, view)) = plugin_view(frame) else { return };
    if store {
        let c = core(s);
        let mut saved = c.store.read(&FILTERS);
        saved.insert(format!("{plugin}/{view}"), value.clone());
        c.store.write(&FILTERS, &saved);
    }
    if has(s, ViewHook::DropdownChange) {
        let args = vec![Data::String(value), props];
        invoke(s, &plugin, Target::View(view, ViewHook::DropdownChange), args, Purpose::Nav { plugin: plugin.clone() });
    }
    render(s, Ask::Render);
}

/// The dropdown choice matching `wanted` (its value, else its title, case ignored).
pub fn find_filter(s: &App, wanted: &str) -> Option<usize> {
    let d = s.launcher.stack.last()?.data()?.dropdown.as_ref()?;
    let w = wanted.trim();
    d.options.iter().position(|o| o.value == w).or_else(|| d.options.iter().position(|o| o.title.eq_ignore_ascii_case(w)))
}
