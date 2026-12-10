//! The launcher panel's view: the search field, then the root results, a plugin view (list,
//! grid, detail or form), the action panel (⌘K) or a permission question, and a footer with
//! the status and key hints. Also [`dispatch`], which steps the launcher's state machine and runs
//! the effects it returns.

use rune::{Color, Cx, El, Key, KeyEvent, TextEdit, Tx, col, el, row, spacer, text, text_input};
use rycast_catalog::Icon;
use rycast_ui::widgets::{ButtonStyle, button, card, footer, heading, keycap, loading_bar};
use rycast_ui::{Appearance, Palette, metrics, type_};

use super::form::{self, FieldKind};
use super::items;
use super::list::{grid, list, split};
use super::metadata::Meta;
use super::views::{Content, Frame, ViewData, ViewKind};
use super::{Effect, Event, Phase, actions, step};
use crate::App;
use crate::plugin_host::engines;
use crate::plugin_host::gate::Grant;
use crate::shell::core::{Msg, core};

pub fn view(s: &App, _: &mut Cx<App>) -> El {
    let p = Palette::new(Appearance::Dark);
    let mut panel = col()
        .key("panel")
        .w_full()
        .grow(1.0)
        .radius(metrics::PANEL_RADIUS)
        .clip_rounded(metrics::PANEL_RADIUS)
        .fill(p.panel)
        .border(1.0, p.panel_border)
        .child(search_bar(s, &p))
        .child(match s.launcher.stack.last().and_then(Frame::data) {
            Some(d) if d.loading => loading_bar(&p),
            _ => el().h(1.0).w_full().fill(p.separator),
        })
        .child(body(s, &p).grow(1.0))
        .child(el().h(1.0).w_full().fill(p.separator));
    panel = panel.child(foot(s, &p));
    // ⌘K floats over the view rather than replacing it.
    if let Phase::Actions { row, picked, menu } = s.launcher.phase {
        panel = panel.child(super::panel::scrim()).child(super::panel::popover(s, row, picked, menu, &p));
    }
    col().w_full().h_full().fill(Color::TRANSPARENT).child(panel)
}

fn search_bar(s: &App, p: &Palette) -> El {
    let frame = s.launcher.stack.last();
    let placeholder = match frame {
        Some(f) if f.source == super::views::Source::Ai => crate::ai::view::placeholder(s),
        Some(f) => f.data().and_then(|d| d.placeholder.clone()).unwrap_or_else(|| match f.data().map(|d| &d.kind) {
            Some(ViewKind::List | ViewKind::Grid { .. }) => format!("Search {}", f.title),
            _ => String::new(),
        }),
        None => "Search for apps and commands".to_owned(),
    };
    let field = text_input(&s.launcher.query, type_::BODY.lh(26.0))
        .key("query")
        .label("Search")
        .single_line()
        .grow(1.0)
        .color(p.text_strong)
        .placeholder(placeholder, p.text_weak)
        .on_edit(|s: &mut App| &mut s.launcher.query)
        .on_input_change(query_changed)
        .on_input_key(on_key)
        .on_submit(on_enter);
    let bar = row().h(metrics::SEARCH_H).px(16.0).gap(10.0).center_y().window_drag();
    let back = button("back", "‹", ButtonStyle::Plain, p).on_press_tx(|s: &mut App, tx: &mut Tx| pop(s, tx));
    let bar = match frame {
        // A form's own fields take the typing: the bar shows its title.
        Some(f) if f.data().is_some_and(|d| d.is_form() || d.kind == ViewKind::Camera) => {
            bar.child(back).child(text(f.title.as_str()).font(type_::BODY.lh(26.0)).color(p.text_strong)).child(spacer())
        }
        Some(f) => {
            let bar = bar.child(back).child(keycap(&f.title, p)).child(field);
            match f.data().and_then(|d| d.dropdown.as_ref()) {
                Some(d) => bar.child(super::list::dropdown_button(d, f.live.filter.as_deref(), matches!(s.launcher.phase, Phase::Dropdown { .. }), p)),
                None => bar,
            }
        }
        None => bar.child(text("⌕").font(type_::TITLE.lh(26.0)).color(p.text_weak)).child(field),
    };
    // A view's link (Raycast's `Form.LinkAccessory`) at the bar's right.
    match frame.and_then(Frame::data).and_then(|d| d.link.clone()) {
        Some(l) => bar.child(
            text(format!("{} ↗", l.title)).key("link").role("link").label(l.title.as_str()).font(type_::LABEL).color(p.row_selected).focusable(true).on_press_tx(
                move |_s: &mut App, tx: &mut Tx| {
                    tx.open_url(&l.url).ok();
                },
            ),
        ),
        None => bar,
    }
}

fn body(s: &App, p: &Palette) -> El {
    // Clicking a row, cell or choice leaves the search field focused, so the keys keep
    // working after a click; a form's fields still take focus when clicked.
    let area = col().key("body").w_full().padding(6.0).gap(2.0).preserve_focus_on_press(true);
    match s.launcher.phase {
        Phase::Asking { .. } => return question(s, p, area),
        Phase::Dropdown { picked, .. } => return super::list::dropdown_panel(s, picked, p, area),
        Phase::Peek { .. } => return super::peek::view(s, p, area),
        _ => {}
    }
    let picked = match s.launcher.phase {
        Phase::Open { picked } | Phase::Actions { row: picked, .. } => picked,
        _ => 0,
    };
    let Some(frame) = s.launcher.stack.last() else { return list(s, &items::rows(s), picked, p, area) };
    match &frame.content {
        Content::Loading => area.child(heading("Loading…", p)),
        Content::Failed(e) => area.child(card(p).child(text("The extension failed").font(type_::BODY).color(p.danger)).child(
            text(e.as_str()).font(type_::LABEL).color(p.text_weak).w_full(),
        )),
        Content::Ready { data, fields, .. } => match &data.kind {
            ViewKind::Grid { columns, cells } if data.items.iter().any(|it| matches!(it.icon, Icon::Image(_) | Icon::File(_))) => {
                super::cells::pictures(s, *columns, *cells, picked, p, area)
            }
            ViewKind::Grid { columns, .. } => grid(s, *columns, picked, p, area),
            ViewKind::Detail { markdown, metadata } => detail(s, markdown, metadata, p, area),
            ViewKind::Form { .. } => form::form(data, fields, p, area),
            ViewKind::Camera => crate::camera::view::stage(s, p, area),
            ViewKind::Ai => crate::ai::view::transcript(s, p, area),
            ViewKind::List if data.items.iter().any(|it| it.detail.is_some() || !it.metadata.is_empty()) => split(s, data, picked, p, area),
            ViewKind::List => list(s, &items::rows(s), picked, p, area),
        },
    }
}

/// Draws the small Markdown subset plugins and Quick AI's answers use: `#`, `##` and `###`
/// headings, paragraphs (their line breaks kept, so lists read as lists), fenced code blocks
/// shown verbatim (clipboard text, snippet bodies), and images on lines of their own
/// (`crate::images::markdown_image`).
pub fn markdown(s: &App, md: &str, p: &Palette, mut area: El) -> El {
    let mut rest = md;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix("```") {
            let body = after.split_once('\n').map_or("", |(_, b)| b);
            let (code, tail) = body.split_once("\n```").unwrap_or((body, ""));
            area = area.child(card(p).w_full().child(text(code).font(type_::LABEL.lh(18.0)).color(p.text_strong).w_full().wrap()));
            rest = tail.trim_start_matches(|c: char| c != '\n').trim_start_matches('\n');
            continue;
        }
        let end = [rest.find("\n\n"), rest.find("\n```").map(|i| i + 1)].into_iter().flatten().min().unwrap_or(rest.len());
        let para = rest[..end].trim();
        if !para.is_empty() {
            let heading = ["# ", "## ", "### "].iter().find_map(|h| para.strip_prefix(h)).filter(|h| !h.contains('\n'));
            area = match heading {
                Some(h) => area.child(text(h).font(type_::TITLE).color(p.text_strong).w_full().wrap()),
                None => crate::images::paragraph(s, para, p, area),
            };
        }
        rest = rest[end..].trim_start_matches('\n');
    }
    area
}

/// A detail view: its markdown, and its metadata in a column at the right (as Raycast's
/// `Detail.Metadata`).
fn detail(s: &App, md: &str, metadata: &[Meta], p: &Palette, area: El) -> El {
    if metadata.is_empty() {
        return markdown(s, md, p, area.padding(16.0).gap(10.0));
    }
    let body = markdown(s, md, p, col().key("markdown").grow(1.0).min_w(0.0).h_full().padding(16.0).gap(10.0).clip_rounded(0.0));
    let side = super::metadata::panel(s, metadata, p, col().key("metadata").w(META_W).h_full().padding(16.0).gap(12.0));
    area.padding(0.0).gap(0.0).child(row().w_full().grow(1.0).child(body).child(el().w(1.0).h_full().fill(p.separator)).child(side))
}

/// The metadata column's width in a detail view.
const META_W: f32 = 240.0;

fn question(s: &App, p: &Palette, area: El) -> El {
    let Some((name, permission, doc)) = engines::question(s) else { return area };
    area.padding(18.0).child(
        card(p)
            .child(text(format!("“{name}” wants to use {permission}")).font(type_::TITLE).color(p.text_strong).w_full())
            .child(text(doc).font(type_::BODY).color(p.text_weak).w_full())
            .child(text("Your answer is remembered. Settings → Extensions changes it.").font(type_::LABEL).color(p.text_weak))
            .child(
                row()
                    .w_full()
                    .gap(8.0)
                    .child(spacer())
                    .child(button("deny", "Don't Allow", ButtonStyle::Plain, p).on_press_tx(|s: &mut App, tx: &mut Tx| engines::answer(s, Grant::Denied, tx)))
                    .child(button("allow", "Allow", ButtonStyle::Primary, p).on_press_tx(|s: &mut App, tx: &mut Tx| engines::answer(s, Grant::Granted, tx))),
            ),
    )
}

fn foot(s: &App, p: &Palette) -> El {
    let toast = crate::plugin_host::toast_text(s);
    let frame = s.launcher.stack.last();
    let status = toast.unwrap_or_else(|| match frame {
        // A grid's cells may be glyphs only: name the picked one.
        Some(f) if f.data().is_some_and(|d| matches!(d.kind, ViewKind::Grid { .. })) => {
            items::rows(s).get(picked_row(s)).map_or_else(|| f.title.clone(), |r| r.title.clone())
        }
        Some(f) => f.title.clone(),
        None => format!("Rycast · {} items", core(s).catalog.len()),
    });
    let hints: &[(&str, &str)] = match (s.launcher.phase, frame.and_then(Frame::data).map(|d| &d.kind)) {
        (Phase::Asking { .. }, _) => &[("Allow", "↵"), ("Don't Allow", "esc")],
        (Phase::Actions { menu: super::Menu::Sub(_), .. }, _) => &[("Run", "↵"), ("Back", "esc"), ("Close", "⌘K")],
        (Phase::Actions { .. }, _) => &[("Run", "↵"), ("Close", "⌘K")],
        (Phase::Dropdown { .. }, _) => &[("Pick", "↵"), ("Close", "⌘P")],
        (Phase::Peek { .. }, _) => &[("Open", "↵"), ("Close", "⌘Y"), ("Actions", "⌘K")],
        (_, Some(ViewKind::Form { fields })) if fields.iter().any(|f| f.kind == FieldKind::TextArea) => &[("Submit", "⌘↵"), ("Back", "esc")],
        (_, Some(ViewKind::Form { .. })) => &[("Submit", "↵"), ("Back", "esc")],
        (_, Some(ViewKind::Camera)) => &[("Take Photo", "↵"), ("Actions", "⌘K"), ("Back", "esc")],
        (_, Some(ViewKind::Ai)) => crate::ai::view::hints(s),
        (_, Some(_)) if frame.and_then(Frame::data).is_some_and(|d| d.dropdown.is_some()) => &[("Open", "↵"), ("Actions", "⌘K"), ("Filter", "⌘P"), ("Back", "esc")],
        (_, Some(_)) => &[("Open", "↵"), ("Actions", "⌘K"), ("Back", "esc")],
        _ if matches!(items::rows(s).get(picked_row(s)).map(|r| &r.target), Some(items::Target::Answer(_))) => &[("Copy", "↵"), ("Paste", "⌘↵"), ("Actions", "⌘K")],
        _ => &[("Open", "↵"), ("Actions", "⌘K")],
    };
    footer(&status, hints, p)
}

/// How many rows (or actions) the arrows move among now.
/// The search field's text changed (typed, or set by `rycast type`).
pub fn query_changed(s: &mut App, tx: &mut Tx) {
    dispatch(s, Event::QueryEdited, tx);
    if s.launcher.stack.is_empty() {
        let q = s.launcher.query.text.clone();
        crate::calc::typed(s, &q);
        crate::files::typed(s, &q);
    }
    super::pickers::typed(s);
    crate::plugin_host::live::typed(s);
}

/// Escape, as the keyboard sends it: answers a permission question with no, else backs out.
pub fn escape(s: &mut App, tx: &mut Tx) {
    if let Phase::Asking { .. } = s.launcher.phase {
        engines::answer(s, Grant::Denied, tx);
        return;
    }
    let depth = s.launcher.stack.len();
    dispatch(s, Event::Escape { depth }, tx);
}

/// How many rows (or actions, with ⌘K open) are showing.
pub fn count(s: &App) -> usize {
    match s.launcher.phase {
        Phase::Actions { row, menu, .. } => actions::showing(s, row, menu).len(),
        Phase::Dropdown { .. } => s.launcher.stack.last().and_then(Frame::data).and_then(|d| d.dropdown.as_ref()).map_or(0, |d| d.options.len()),
        _ => items::rows(s).len(),
    }
}

fn picked_row(s: &App) -> usize {
    match s.launcher.phase {
        Phase::Open { picked } | Phase::Actions { row: picked, .. } | Phase::Asking { picked } | Phase::Dropdown { row: picked, .. } | Phase::Peek { picked } => picked,
        Phase::Hidden => 0,
    }
}

fn is_grid(s: &App) -> Option<usize> {
    let d = s.launcher.stack.last().and_then(Frame::data)?;
    match d.kind {
        ViewKind::Grid { columns, .. } => Some(columns),
        _ => None,
    }
}

/// Keys in the search field (and, while the camera shows, from the window: `camera::view::keys`).
pub fn on_key(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if let Some(taken) = crate::ai::view::key(s, ev, tx) {
        return taken;
    }
    if let Phase::Asking { .. } = s.launcher.phase {
        if ev.key == Key::Escape {
            engines::answer(s, Grant::Denied, tx);
            return true;
        }
        return false;
    }
    let depth = s.launcher.stack.len();
    // ⌘P opens a view's dropdown, as in Raycast. Where ⌘ is Ctrl (Linux), this takes ⌃P from
    // moving up, but only in a view that has a dropdown.
    if ev.is_command('p') && matches!(s.launcher.phase, Phase::Open { .. } | Phase::Dropdown { .. }) && super::list::toggle_dropdown(s, tx) {
        return true;
    }
    if matches!(s.launcher.phase, Phase::Dropdown { .. }) && ev.is_command('k') {
        return true;
    }
    if ev.is_command('k') {
        let count = actions::for_picked(s, picked_row(s)).len();
        dispatch(s, Event::ToggleActions { count }, tx);
        return true;
    }
    // Quick Look, as Finder's and Raycast's ⌘Y: on a row with a file, or closing it.
    if ev.is_command('y') && matches!(s.launcher.phase, Phase::Open { .. } | Phase::Peek { .. }) && actions::preview_path(s, picked_row(s)).is_some() {
        super::peek::toggle(s, tx);
        return true;
    }
    // An action's own shortcut (a plugin's `cmd+c`, a file row's ⌘↵), for the picked row or
    // the view.
    if matches!(s.launcher.phase, Phase::Open { .. }) {
        let row = picked_row(s);
        if let Some(i) = actions::for_picked(s, row).iter().position(|a| a.chord().is_some_and(|c| c.matches(ev))) {
            actions::run_at(s, row, super::Menu::Top, i, tx);
            return true;
        }
    }
    // A grid owns all four directions while it shows: the caret stays put, as in Raycast's
    // emoji grid. A list (and the action panel) moves only up and down, so ←/→ and ⌃F/⌃B
    // still move the caret there, as in any macOS field.
    let grid = match (is_grid(s).filter(|_| !matches!(s.launcher.phase, Phase::Peek { .. })), s.launcher.phase) {
        (Some(cols), Phase::Open { .. }) => Some(cols as i32),
        _ => None,
    };
    let event = match (nav(ev), grid) {
        (Some(Nav::Down), cols) => Event::Move { delta: cols.unwrap_or(1), count: count(s) },
        (Some(Nav::Up), cols) => Event::Move { delta: -cols.unwrap_or(1), count: count(s) },
        (Some(Nav::Right), Some(_)) => Event::Move { delta: 1, count: count(s) },
        (Some(Nav::Left), Some(_)) => Event::Move { delta: -1, count: count(s) },
        (Some(_), None) => return false,
        (None, _) => match &ev.key {
            Key::Escape => Event::Escape { depth },
            Key::Backspace if depth > 0 && s.launcher.query.text.is_empty() => Event::Escape { depth },
            _ => return false,
        },
    };
    dispatch(s, event, tx);
    true
}

/// A direction the pick can move.
#[derive(Clone, Copy)]
enum Nav {
    Up,
    Down,
    Left,
    Right,
}

/// The arrow keys, and the Emacs keys every macOS field and Raycast know: ⌃N/⌃P down and up,
/// ⌃F/⌃B right and left. ↑/↓ move with any modifier (as before); ←/→ only bare, so ⌥← and ⌘←
/// still reach the caret.
fn nav(ev: &KeyEvent) -> Option<Nav> {
    let m = ev.mods;
    let bare = !m.cmd && !m.ctrl && !m.alt && !m.shift && !m.logo;
    match &ev.key {
        Key::Down => return Some(Nav::Down),
        Key::Up => return Some(Nav::Up),
        Key::Right if bare => return Some(Nav::Right),
        Key::Left if bare => return Some(Nav::Left),
        _ => {}
    }
    if !m.ctrl || m.alt || m.shift || m.logo {
        return None;
    }
    // ⌃N arrives as `Text("n")` with `ctrl` on macOS and as `Command('n')` (with `cmd` set
    // too) elsewhere; see `rune_headless::list_nav`, which reads Ctrl+N/P the same way.
    let letter = match &ev.key {
        Key::Text(t) if !m.cmd && t.chars().count() == 1 => t.chars().next()?.to_ascii_lowercase(),
        Key::Command(c) if !cfg!(target_os = "macos") => *c,
        _ => return None,
    };
    match letter {
        'n' => Some(Nav::Down),
        'p' => Some(Nav::Up),
        'f' => Some(Nav::Right),
        'b' => Some(Nav::Left),
        _ => None,
    }
}

/// Enter, as the keyboard sends it.
pub fn on_enter(s: &mut App, tx: &mut Tx) {
    match s.launcher.phase {
        Phase::Asking { .. } => engines::answer(s, Grant::Granted, tx),
        Phase::Actions { .. } | Phase::Dropdown { .. } => {
            let count = count(s);
            dispatch(s, Event::Submit { count }, tx);
        }
        // An empty list's empty view: ↵ runs its first action.
        Phase::Open { .. } if items::rows(s).is_empty() && s.launcher.stack.last().and_then(Frame::data).is_some_and(|d| d.empty.as_ref().is_some_and(|e| !e.actions.is_empty())) => {
            actions::run_at(s, 0, super::Menu::Top, 0, tx);
        }
        _ if s.launcher.stack.last().and_then(Frame::data).is_some_and(ViewData::is_form) => actions::submit_form(s, tx),
        _ if crate::ai::showing(s) => crate::ai::submit(s),
        _ if crate::camera::showing(s) => crate::camera::act(s, rycast_control::proto::CameraAction::Photo, None, tx),
        _ => {
            let count = count(s);
            dispatch(s, Event::Submit { count }, tx);
        }
    }
}

/// Pops the top view, restoring the query and pick of the screen below.
pub fn pop(s: &mut App, tx: &mut Tx) {
    let Some(frame) = s.launcher.stack.pop() else { return };
    let mut query = TextEdit::new(frame.saved_query.as_str());
    query.set_caret(frame.saved_query.len());
    query.focused = true;
    s.launcher.query = query;
    dispatch(s, Event::Popped { picked: frame.saved_picked }, tx);
    // The view underneath may be stale (a form above it saved something): render it again.
    // Its rows stay showing until the new ones land.
    if s.launcher.stack.last().is_some_and(|f| matches!(f.source, super::views::Source::Plugin { .. })) {
        crate::plugin_host::render(s, crate::plugin_host::Ask::Render);
    }
}

/// Drops every pushed view: back to root search, with its query and pick as they were.
pub fn pop_to_root(s: &mut App, tx: &mut Tx) {
    if s.launcher.stack.is_empty() {
        return;
    }
    s.launcher.stack.truncate(1);
    pop(s, tx);
}

/// Empties the search field (`clearSearchBar`), as typing it away would.
pub fn clear_search(s: &mut App, tx: &mut Tx) {
    if s.launcher.query.text.is_empty() {
        return;
    }
    s.launcher.query.clear();
    query_changed(s, tx);
}

/// Steps the launcher's state machine and runs the effects it returns.
pub fn dispatch(s: &mut App, ev: Event, tx: &mut Tx) {
    for effect in step(&mut s.launcher, ev) {
        match effect {
            Effect::RecordFrontmost => {
                let c = core(s);
                let (input, inbox) = (c.os.input.clone(), c.inbox.clone());
                rune::task::spawn("rycast-frontmost", move || inbox.send(Msg::Frontmost(input.frontmost()))).ok();
            }
            Effect::ShowWindow => {
                crate::plugin_host::clear_toast(s);
                crate::shell::window::show(s);
            }
            Effect::HideWindow => {
                crate::plugin_host::clear_toast(s);
                tx.close_window();
            }
            Effect::ClearQuery => {
                s.launcher.query.clear();
                crate::files::dispatch(s, crate::files::Event::Cleared);
            }
            Effect::Rescan => crate::catalog::apps::request(s),
            Effect::Run(i) => {
                if let Some(r) = items::rows(s).into_iter().nth(i) {
                    actions::run_row(s, &r, tx);
                }
            }
            Effect::RunAction { row, menu, action } => actions::run_at(s, row, menu, action, tx),
            Effect::PickFilter(i) => crate::plugin_host::live::pick_filter(s, i),
            Effect::Preview => super::peek::load(s),
            Effect::ClosePreview => super::peek::close(s),
            Effect::PopView => pop(s, tx),
            Effect::ClearStack => {
                s.launcher.stack.clear();
                s.launcher.query.focused = true;
            }
        }
    }
    // A question that was asked while the panel was hidden shows on the next open.
    if matches!(ev, Event::Summon) && matches!(s.launcher.phase, Phase::Open { .. }) && engines::question(s).is_some() {
        dispatch(s, Event::Ask, tx);
    }
    // The camera runs only while its preview shows.
    crate::camera::follow(s);
    crate::plugin_host::live::follow(s);
}
