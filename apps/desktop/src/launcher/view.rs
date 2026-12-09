//! The launcher panel's view: the search field, then the root results, a plugin view (list,
//! grid, detail or form), the action panel (⌘K) or a permission question, and a footer with
//! the status and key hints. Also [`dispatch`], which steps the launcher's state machine and runs
//! the effects it returns.

use rune::{Color, Cx, El, Image, Key, KeyEvent, TextEdit, Tx, col, el, row, spacer, text, text_input};
use rycast_catalog::Icon;
use rycast_ui::widgets::{ButtonStyle, RowIcon, button, card, footer, heading, keycap, result_row};
use rycast_ui::{Appearance, Palette, metrics, type_};

use super::items::{self, Row};
use super::views::{Content, FieldKind, FieldValue, FormField, Frame, ViewData, ViewKind};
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
        .child(el().h(1.0).w_full().fill(p.separator))
        .child(body(s, &p).grow(1.0))
        .child(el().h(1.0).w_full().fill(p.separator));
    panel = panel.child(foot(s, &p));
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
    match frame {
        // A form's own fields take the typing: the bar shows its title.
        Some(f) if f.data().is_some_and(|d| d.is_form() || d.kind == ViewKind::Camera) => {
            bar.child(back).child(text(f.title.as_str()).font(type_::BODY.lh(26.0)).color(p.text_strong))
        }
        Some(f) => bar.child(back).child(keycap(&f.title, p)).child(field),
        None => bar.child(text("⌕").font(type_::TITLE.lh(26.0)).color(p.text_weak)).child(field),
    }
}

fn body(s: &App, p: &Palette) -> El {
    let area = col().key("body").w_full().padding(6.0).gap(2.0);
    match s.launcher.phase {
        Phase::Asking { .. } => return question(s, p, area),
        Phase::Actions { row, picked } => return action_panel(s, row, picked, p, area),
        _ => {}
    }
    let picked = match s.launcher.phase {
        Phase::Open { picked } => picked,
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
            ViewKind::Detail { markdown, metadata } => detail(markdown, metadata, p, area),
            ViewKind::Form { fields: specs } => form(specs, data, fields, p, area),
            ViewKind::Camera => crate::camera::view::stage(s, p, area),
            ViewKind::Ai => crate::ai::view::transcript(s, p, area),
            ViewKind::List if data.items.iter().any(|it| it.detail.is_some()) => split(s, data, picked, p, area),
            ViewKind::List => list(s, &items::rows(s), picked, p, area),
        },
    }
}

/// The icon for a row: app icons load off-thread and appear when they land.
fn row_image(s: &App, icon: &Icon) -> Option<Image> {
    match icon {
        Icon::File(path) => {
            let c = core(s);
            c.icons.get(path, &c.inbox)
        }
        _ => None,
    }
}

fn lead<'a>(s: &App, icon: &'a Icon, image: Option<&'a Image>, selected: bool, p: &Palette) -> RowIcon<'a> {
    match (icon, image) {
        (_, Some(img)) => RowIcon::Image(img),
        (Icon::Glyph(g), None) => RowIcon::Glyph(g),
        (Icon::Image(_), None) => RowIcon::Drawn(crate::images::icon(s, icon, metrics::ICON, selected, p)),
        _ => RowIcon::None,
    }
}

/// The first row drawn, so the pick stays in view.
fn window_start(picked: usize, count: usize) -> usize {
    picked.saturating_sub(metrics::MAX_ROWS - 1).min(count.saturating_sub(metrics::MAX_ROWS))
}

fn list(s: &App, rows: &[Row], picked: usize, p: &Palette, mut area: El) -> El {
    if rows.is_empty() {
        let message = if s.launcher.query.text.trim().is_empty() { "Nothing here yet" } else { "No results" };
        return area.child(heading(message, p));
    }
    let start = window_start(picked, rows.len());
    for (i, r) in rows.iter().enumerate().skip(start).take(metrics::MAX_ROWS) {
        let image = row_image(s, &r.icon);
        // An app whose icon hasn't landed (or has none) shows its initial.
        let initial = r.title.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
        let icon = match (&r.icon, image.as_ref()) {
            (Icon::File(_), None) => RowIcon::Glyph(&initial),
            (icon, image) => lead(s, icon, image, i == picked, p),
        };
        let row = result_row(format!("result-{i}"), icon, &r.title, &r.detail, r.badge.as_deref(), i == picked, p)
            .on_press_tx(move |s: &mut App, tx: &mut Tx| {
                if let Some(r) = items::rows(s).into_iter().nth(i) {
                    actions::run_row(s, &r, tx);
                }
            });
        area = area.child(row);
    }
    area
}

/// A list whose rows carry `detail`: the rows on the left, the picked row's detail on the right
/// (clipboard history, snippets).
fn split(s: &App, data: &ViewData, picked: usize, p: &Palette, area: El) -> El {
    let rows = items::rows(s);
    let left = list(s, &rows, picked, p, col().key("rows").w(300.0).h_full().padding(6.0).gap(2.0));
    let shown = match rows.get(picked).map(|r| &r.target) {
        Some(items::Target::ViewItem(i)) => data.items.get(*i).and_then(|it| it.detail.as_deref()),
        _ => None,
    };
    let right = markdown(shown.unwrap_or_default(), p, col().key("detail").w(metrics::PANEL.0 - 301.0).h_full().padding(14.0).gap(8.0).clip_rounded(0.0));
    area.padding(0.0).gap(0.0).child(row().w_full().grow(1.0).child(left).child(el().w(1.0).h_full().fill(p.separator)).child(right))
}

/// The rows of a grid shown at once.
const GRID_ROWS: usize = 4;

fn grid(s: &App, cols: usize, picked: usize, p: &Palette, mut area: El) -> El {
    let rows = items::rows(s);
    if rows.is_empty() {
        return area.child(heading(if s.launcher.query.text.trim().is_empty() { "Nothing here yet" } else { "No results" }, p));
    }
    // Scroll by whole rows so the pick stays in view.
    let lines = rows.len().div_ceil(cols);
    let first = (picked / cols).saturating_sub(GRID_ROWS - 1).min(lines.saturating_sub(GRID_ROWS));
    // Equal cells across the panel; narrow ones show only the glyph (the footer names the pick).
    let gap = 6.0;
    let cell_w = (metrics::PANEL.0 - 12.0 - gap * (cols - 1) as f32) / cols as f32;
    let titled = cols <= 5;
    let glyph_style = rune::tok::TextStyle { size: if titled { 30.0 } else { 34.0 }, ..type_::BODY }.lh(42.0);
    for (r, chunk) in rows.chunks(cols).enumerate().skip(first).take(GRID_ROWS) {
        let mut line = row().w_full().gap(gap);
        for (c, item) in chunk.iter().enumerate() {
            let i = r * cols + c;
            let selected = i == picked;
            let (fill, ink) = if selected { (p.row_selected, p.text_on_selected) } else { (p.tile, p.text_strong) };
            let glyph = match &item.icon {
                Icon::Glyph(g) => g.as_str(),
                _ => "",
            };
            let mut cell = col()
                .key(format!("cell-{i}"))
                .w(cell_w)
                .h(if titled { 84.0 } else { 76.0 })
                .radius(10.0)
                .fill(fill)
                .center()
                .gap(4.0)
                .clip_rounded(10.0)
                .child(text(glyph).font(glyph_style).color(ink));
            if titled {
                cell = cell.child(text(item.title.as_str()).font(type_::LABEL).color(ink).truncate().px(6.0));
            }
            line = line.child(cell.on_press_tx(move |s: &mut App, tx: &mut Tx| {
                if let Some(r) = items::rows(s).into_iter().nth(i) {
                    actions::run_row(s, &r, tx);
                }
            }));
        }
        area = area.child(line);
    }
    area
}

/// Draws the small Markdown subset plugins and Quick AI's answers use: `#`, `##` and `###`
/// headings, paragraphs (their line breaks kept, so lists read as lists), and fenced code
/// blocks shown verbatim (clipboard text, snippet bodies).
pub fn markdown(md: &str, p: &Palette, mut area: El) -> El {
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
                None => area.child(text(para).font(type_::BODY).color(p.text_strong).w_full().wrap()),
            };
        }
        rest = rest[end..].trim_start_matches('\n');
    }
    area
}

fn detail(md: &str, metadata: &[(String, String)], p: &Palette, area: El) -> El {
    let mut area = markdown(md, p, area.padding(16.0).gap(10.0));
    if !metadata.is_empty() {
        let mut meta = card(p);
        for (k, v) in metadata {
            meta = meta.child(row().gap(10.0).child(text(k.as_str()).font(type_::LABEL).color(p.text_weak).w(140.0)).child(text(v.as_str()).font(type_::LABEL).color(p.text_strong)));
        }
        area = area.child(meta);
    }
    area
}

/// The text field `i` of the top form, or a scratch edit when the form changed underneath.
fn field_text(s: &mut App, i: usize) -> &mut TextEdit {
    let has = matches!(s.launcher.stack.last_mut().and_then(|f| f.field_mut(i)), Some(FieldValue::Text(_)));
    if has && let Some(FieldValue::Text(t)) = s.launcher.stack.last_mut().and_then(|f| f.field_mut(i)) {
        return t;
    }
    &mut s.launcher.scratch
}

fn form(specs: &[FormField], data: &ViewData, fields: &[FieldValue], p: &Palette, mut area: El) -> El {
    area = area.padding(16.0).gap(12.0);
    for (i, (f, v)) in specs.iter().zip(fields).enumerate() {
        let control = match v {
            FieldValue::Text(t) => {
                let mut input = text_input(t, type_::BODY.lh(22.0))
                    .key(format!("field-{i}"))
                    .label(f.title.as_str())
                    .grow(1.0)
                    .px(10.0)
                    .py(6.0)
                    .radius(7.0)
                    .fill(p.tile)
                    .color(p.text_strong)
                    .placeholder(f.placeholder.clone().unwrap_or_default(), p.text_weak)
                    .on_edit(move |s: &mut App| field_text(s, i))
                    .on_input_key(form_key);
                // Enter submits from a one-line field; in a text area it starts a new line and
                // ⌘↵ submits (`form_key`).
                input = if f.kind == FieldKind::TextArea { input.return_inserts_newline(true) } else { input.single_line() }
                    .on_submit(|s: &mut App, tx: &mut Tx| actions::submit_form(s, tx));
                if f.kind == FieldKind::Password {
                    input = input.secure();
                }
                input
            }
            FieldValue::Check(on) => row()
                .key(format!("field-{i}"))
                .gap(8.0)
                .center_y()
                .child(text(if *on { "☑" } else { "☐" }).font(type_::BODY).color(p.text_strong))
                .child(text(f.placeholder.as_deref().unwrap_or_default()).font(type_::LABEL).color(p.text_weak))
                .on_press(move |s: &mut App| {
                    if let Some(FieldValue::Check(b)) = s.launcher.stack.last_mut().and_then(|f| f.field_mut(i)) {
                        *b = !*b;
                    }
                }),
            FieldValue::Choice(k) => {
                let options: &[String] = match &f.kind {
                    FieldKind::Dropdown { options } => options,
                    _ => &[],
                };
                let n = options.len().max(1);
                button(format!("field-{i}"), &format!("{} ▾", options.get(*k).map_or("", String::as_str)), ButtonStyle::Plain, p).on_press(
                    move |s: &mut App| {
                        if let Some(FieldValue::Choice(c)) = s.launcher.stack.last_mut().and_then(|f| f.field_mut(i)) {
                            *c = (*c + 1) % n;
                        }
                    },
                )
            }
        };
        area = area.child(row().w_full().gap(12.0).center_y().child(text(f.title.as_str()).font(type_::LABEL).color(p.text_weak).w(120.0)).child(control));
    }
    let submit = data.actions.first().map_or("Submit", |a| a.title.as_str());
    area.child(row().w_full().child(spacer()).child(button("submit", submit, ButtonStyle::Primary, p).on_press_tx(|s: &mut App, tx: &mut Tx| actions::submit_form(s, tx))))
}

fn action_panel(s: &App, row_index: usize, picked: usize, p: &Palette, mut area: El) -> El {
    let rows = items::rows(s);
    let title = rows.get(row_index).map_or_else(|| s.launcher.stack.last().map(|f| f.title.clone()).unwrap_or_default(), |r| r.title.clone());
    area = area.child(heading(&format!("Actions for {title}"), p));
    for (i, a) in actions::for_picked(s, row_index).iter().enumerate() {
        area = area.child(
            result_row(format!("action-{i}"), RowIcon::None, &a.title, "", a.label().as_deref(), i == picked, p).on_press_tx(
                move |s: &mut App, tx: &mut Tx| {
                    dispatch(s, Event::ToggleActions { count: 0 }, tx);
                    actions::run_at(s, row_index, i, tx);
                },
            ),
        );
    }
    area
}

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
        (Phase::Actions { .. }, _) => &[("Run", "↵"), ("Close", "⌘K")],
        (_, Some(ViewKind::Form { fields })) if fields.iter().any(|f| f.kind == FieldKind::TextArea) => &[("Submit", "⌘↵"), ("Back", "esc")],
        (_, Some(ViewKind::Form { .. })) => &[("Submit", "↵"), ("Back", "esc")],
        (_, Some(ViewKind::Camera)) => &[("Take Photo", "↵"), ("Actions", "⌘K"), ("Back", "esc")],
        (_, Some(ViewKind::Ai)) => crate::ai::view::hints(s),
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
    if s.launcher.stack.last().and_then(Frame::data).is_some_and(|d| d.searchable) {
        let q = s.launcher.query.text.clone();
        crate::plugin_host::render(s, Some(q));
    }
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
        Phase::Actions { row, .. } => actions::for_picked(s, row).len(),
        _ => items::rows(s).len(),
    }
}

fn picked_row(s: &App) -> usize {
    match s.launcher.phase {
        Phase::Open { picked } | Phase::Actions { row: picked, .. } | Phase::Asking { picked } => picked,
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
    if ev.is_command('k') {
        let count = actions::for_picked(s, picked_row(s)).len();
        dispatch(s, Event::ToggleActions { count }, tx);
        return true;
    }
    // An action's own shortcut (a plugin's `cmd+c`, a file row's ⌘↵), for the picked row or
    // the view.
    if matches!(s.launcher.phase, Phase::Open { .. }) {
        let row = picked_row(s);
        if let Some(i) = actions::for_picked(s, row).iter().position(|a| a.chord().is_some_and(|c| c.matches(ev))) {
            actions::run_at(s, row, i, tx);
            return true;
        }
    }
    // A grid owns all four directions while it shows: the caret stays put, as in Raycast's
    // emoji grid. A list (and the action panel) moves only up and down, so ←/→ and ⌃F/⌃B
    // still move the caret there, as in any macOS field.
    let grid = match (is_grid(s), s.launcher.phase) {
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

/// Keys inside a form field: Escape goes back, ⌘↵ submits.
fn form_key(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    match ev.key {
        Key::Escape => {
            let depth = s.launcher.stack.len();
            dispatch(s, Event::Escape { depth }, tx);
            true
        }
        Key::Enter if ev.mods.cmd || ev.mods.ctrl => {
            actions::submit_form(s, tx);
            true
        }
        _ => false,
    }
}

/// Enter, as the keyboard sends it.
pub fn on_enter(s: &mut App, tx: &mut Tx) {
    match s.launcher.phase {
        Phase::Asking { .. } => engines::answer(s, Grant::Granted, tx),
        Phase::Actions { .. } => {
            let count = count(s);
            dispatch(s, Event::Submit { count }, tx);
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
        crate::plugin_host::render(s, None);
    }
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
            Effect::RunAction { row, action } => actions::run_at(s, row, action, tx),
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
}
