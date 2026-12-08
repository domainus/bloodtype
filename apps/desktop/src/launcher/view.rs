//! The launcher panel's view: the search field, then the root results, a plugin view (list,
//! grid, detail or form), the action panel (⌘K) or a permission question, and a footer with
//! the status and key hints. Also [`dispatch`], which steps the launcher's state machine and runs
//! the effects it returns.

use rune::{Color, Cx, El, Image, Key, KeyEvent, TextEdit, Tx, col, el, row, spacer, text, text_input};
use rycast_catalog::Icon;
use rycast_ui::widgets::{RowIcon, button, card, footer, heading, keycap, result_row};
use rycast_ui::{Palette, metrics, type_};

use super::items::{self, Row};
use super::views::{Content, FieldValue, Frame, ViewData};
use super::{Effect, Event, Phase, actions, step};
use crate::App;
use crate::plugin_host::engines;
use crate::shell::core::{Msg, core};

pub fn view(s: &App, _: &mut Cx<App>) -> El {
    let p = Palette::new(true);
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
        Some(f) => f.data().and_then(|d| d.placeholder.clone()).unwrap_or_else(|| match f.data().map(|d| d.kind.as_str()) {
            Some("list" | "grid") => format!("Search {}", f.title),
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
        .on_input_change(|s: &mut App, tx| {
            dispatch(s, Event::QueryEdited, tx);
            if s.launcher.stack.last().and_then(Frame::data).is_some_and(|d| d.searchable) {
                let q = s.launcher.query.text.clone();
                crate::plugin_host::render(s, Some(q));
            }
        })
        .on_input_key(on_key)
        .on_submit(on_enter);
    let bar = row().h(metrics::SEARCH_H).px(16.0).gap(10.0).center_y().window_drag();
    let back = button("back", "‹", false, p).on_press_tx(|s: &mut App, tx: &mut Tx| pop(s, tx));
    match frame {
        // A form's own fields take the typing: the bar shows its title.
        Some(f) if f.data().is_some_and(|d| d.kind == "form") => {
            bar.child(back).child(text(f.title.as_str()).font(type_::BODY.lh(26.0)).color(p.text_strong))
        }
        Some(f) => bar.child(back).child(keycap(&f.title, false, p)).child(field),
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
        Content::Ready { data, fields, .. } => match data.kind.as_str() {
            "grid" => grid(s, data, picked, p, area),
            "detail" => detail(data, p, area),
            "form" => form(data, fields, p, area),
            _ => list(s, &items::rows(s), picked, p, area),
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

fn lead<'a>(icon: &'a Icon, image: Option<&'a Image>) -> RowIcon<'a> {
    match (icon, image) {
        (_, Some(img)) => RowIcon::Image(img),
        (Icon::Glyph(g), None) => RowIcon::Glyph(g),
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
            (icon, image) => lead(icon, image),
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

fn grid(s: &App, data: &ViewData, picked: usize, p: &Palette, mut area: El) -> El {
    let rows = items::rows(s);
    let cols = data.columns.unwrap_or(5).clamp(2, 8);
    for (r, chunk) in rows.chunks(cols).enumerate().take(4) {
        let mut line = row().w_full().gap(6.0);
        for (c, item) in chunk.iter().enumerate() {
            let i = r * cols + c;
            let selected = i == picked;
            let (fill, ink) = if selected { (p.row_selected, p.text_on_selected) } else { (p.tile, p.text_strong) };
            let glyph = match &item.icon {
                Icon::Glyph(g) => g.as_str(),
                _ => "",
            };
            line = line.child(
                col()
                    .key(format!("cell-{i}"))
                    .grow(1.0)
                    .h(84.0)
                    .radius(10.0)
                    .fill(fill)
                    .center()
                    .gap(4.0)
                    .child(text(glyph).font(type_::TITLE.lh(32.0)).color(ink))
                    .child(text(item.title.as_str()).font(type_::LABEL).color(ink))
                    .on_press_tx(move |s: &mut App, tx: &mut Tx| {
                        if let Some(r) = items::rows(s).into_iter().nth(i) {
                            actions::run_row(s, &r, tx);
                        }
                    }),
            );
        }
        for _ in chunk.len()..cols {
            line = line.child(el().grow(1.0));
        }
        area = area.child(line);
    }
    area
}

fn detail(data: &ViewData, p: &Palette, mut area: El) -> El {
    area = area.padding(16.0).gap(10.0);
    for para in data.markdown.as_deref().unwrap_or_default().split("\n\n") {
        let (font, ink) = match para.strip_prefix("# ") {
            Some(_) => (type_::TITLE, p.text_strong),
            None => (type_::BODY, p.text_strong),
        };
        area = area.child(text(para.trim_start_matches("# ")).font(font).color(ink).w_full());
    }
    if !data.metadata.is_empty() {
        let mut meta = card(p);
        for (k, v) in &data.metadata {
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

fn form(data: &ViewData, fields: &[FieldValue], p: &Palette, mut area: El) -> El {
    area = area.padding(16.0).gap(12.0);
    for (i, (f, v)) in data.fields.iter().zip(fields).enumerate() {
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
                    .on_input_key(form_key)
                    .on_submit(|s: &mut App, tx: &mut Tx| actions::submit_form(s, tx));
                if f.kind != "textarea" {
                    input = input.single_line();
                }
                if f.kind == "password" {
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
                let n = f.options.len().max(1);
                button(format!("field-{i}"), &format!("{} ▾", f.options.get(*k).map_or("", String::as_str)), false, p).on_press(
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
    area.child(row().w_full().child(spacer()).child(button("submit", submit, true, p).on_press_tx(|s: &mut App, tx: &mut Tx| actions::submit_form(s, tx))))
}

fn action_panel(s: &App, row_index: usize, picked: usize, p: &Palette, mut area: El) -> El {
    let rows = items::rows(s);
    let title = rows.get(row_index).map_or_else(|| s.launcher.stack.last().map(|f| f.title.clone()).unwrap_or_default(), |r| r.title.clone());
    area = area.child(heading(&format!("Actions for {title}"), p));
    for (i, a) in actions::for_picked(s, row_index).iter().enumerate() {
        area = area.child(
            result_row(format!("action-{i}"), RowIcon::None, &a.title, "", a.shortcut.as_deref(), i == picked, p).on_press_tx(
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
                    .child(button("deny", "Don't Allow", false, p).on_press_tx(|s: &mut App, tx: &mut Tx| engines::answer(s, false, tx)))
                    .child(button("allow", "Allow", true, p).on_press_tx(|s: &mut App, tx: &mut Tx| engines::answer(s, true, tx))),
            ),
    )
}

fn foot(s: &App, p: &Palette) -> El {
    let toast = crate::plugin_host::toast_text(s);
    let frame = s.launcher.stack.last();
    let status = toast.unwrap_or_else(|| match frame {
        Some(f) => f.title.clone(),
        None => format!("Rycast · {} items", core(s).catalog.len()),
    });
    let hints: &[(&str, &str)] = match (s.launcher.phase, frame.and_then(Frame::data).map(|d| d.kind.as_str())) {
        (Phase::Asking { .. }, _) => &[("Allow", "↵"), ("Don't Allow", "esc")],
        (Phase::Actions { .. }, _) => &[("Run", "↵"), ("Close", "⌘K")],
        (_, Some("form")) => &[("Submit", "↵"), ("Back", "esc")],
        (_, Some(_)) => &[("Open", "↵"), ("Actions", "⌘K"), ("Back", "esc")],
        _ => &[("Open", "↵"), ("Actions", "⌘K")],
    };
    footer(&status, hints, p)
}

/// How many rows (or actions) the arrows move among now.
fn count(s: &App) -> usize {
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
    (d.kind == "grid").then(|| d.columns.unwrap_or(5).clamp(2, 8))
}

fn on_key(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if let Phase::Asking { .. } = s.launcher.phase {
        if ev.key == Key::Escape {
            engines::answer(s, false, tx);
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
    let step = match (is_grid(s), s.launcher.phase) {
        (Some(cols), Phase::Open { .. }) => cols as i32,
        _ => 1,
    };
    let event = match &ev.key {
        Key::Down => Event::Move { delta: step, count: count(s) },
        Key::Up => Event::Move { delta: -step, count: count(s) },
        Key::Right if step > 1 && s.launcher.query.text.is_empty() => Event::Move { delta: 1, count: count(s) },
        Key::Left if step > 1 && s.launcher.query.text.is_empty() => Event::Move { delta: -1, count: count(s) },
        Key::Escape => Event::Escape { depth },
        Key::Backspace if depth > 0 && s.launcher.query.text.is_empty() => Event::Escape { depth },
        _ => return false,
    };
    dispatch(s, event, tx);
    true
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

fn on_enter(s: &mut App, tx: &mut Tx) {
    match s.launcher.phase {
        Phase::Asking { .. } => engines::answer(s, true, tx),
        Phase::Actions { .. } => {
            let count = count(s);
            dispatch(s, Event::Submit { count }, tx);
        }
        _ if s.launcher.stack.last().and_then(Frame::data).is_some_and(|d| d.kind == "form") => actions::submit_form(s, tx),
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
            Effect::ClearQuery => s.launcher.query.clear(),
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
}
