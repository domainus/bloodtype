//! Draws the action panel (⌘K) as Raycast does: a small menu floating over the launcher's
//! bottom-right corner, over the action bar, with the view still showing under it
//! (developers.raycast.com, "Terminology": "Action Panel is located on the bottom right and can
//! be opened with ⌘K"; the look follows Raycast's own panel). The picked row's title heads it;
//! its actions follow in their sections (a heading for a titled one, a line between them), each
//! with its glyph, its shortcut and, for a submenu, a chevron. Destructive actions draw in red.
//! At its foot, "Search for actions…" narrows the list as you type, and takes the keys while the
//! menu shows. Keyboard order is the flat order drawn here, so headings are never picked. The
//! menu's height is bounded and its lines scroll (by wheel, or to keep the pick in view); a click outside it
//! closes it.

use rune::{Color, El, KeyEvent, Tx, el, row, spacer, text, text_input};
use rycast_ui::widgets::{keys, popover, popover_heading, popover_rule};
use rycast_ui::{Palette, metrics, type_};

use super::action_spec::Style;
use super::actions::{self, Action, Kind};
use super::view::dispatch;
use super::{Event, Menu, items, scroll};
use crate::App;

/// An action row's height: tighter than a result row, as Raycast's panel is.
const ROW_H: f32 = 36.0;
/// The menu's width.
const WIDTH: f32 = 350.0;
/// The menu's distance from the panel's right and bottom edges: it covers the action bar, as
/// Raycast's does.
const INSET: f32 = 8.0;
/// The menu's padding around its rows.
const PAD: f32 = 6.0;
/// A heading line's height, and a separator's (1 pt and its margins).
const HEADING_H: f32 = 26.0;
const SEPARATOR_H: f32 = 9.0;
/// The search field at the menu's foot (and at the dropdown's head).
pub const FIND_H: f32 = 42.0;
/// The tallest the menu grows: the launcher's body, less a margin.
#[allow(non_snake_case)]
fn MAX_H() -> f32 { metrics::BODY_H() - 2.0 * INSET }

/// One line of the menu under its title: a section's heading (that of action `n`'s section), the
/// line between sections, or action `n`.
#[derive(Clone, Copy)]
enum Line {
    Heading(usize),
    Separator,
    Action(usize),
}

impl Line {
    fn height(self) -> f32 {
        match self {
            Line::Heading(_) => HEADING_H,
            Line::Separator => SEPARATOR_H,
            Line::Action(_) => ROW_H,
        }
    }
}

/// A clear layer over the whole launcher under a menu: a click on it closes the menu (as a
/// click outside Raycast's does), rather than reaching the rows beneath. Also under ⌘P's.
pub fn scrim(close: fn(&mut App, &mut Tx)) -> El {
    el().key("menu-scrim").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).fill(Color::TRANSPARENT).preserve_focus_on_press(true).on_press_tx(close)
}

/// Closes ⌘K (a click outside it).
pub fn close(s: &mut App, tx: &mut Tx) {
    dispatch(s, Event::ToggleActions { count: 0 }, tx);
}

/// A menu's search field (⌘K's "Search for actions…", ⌘P's "Search…"): typing narrows the
/// menu; the arrows, ↵ and esc drive it as they drive the search bar.
pub fn find_field(s: &App, placeholder: &str, p: &Palette) -> El {
    text_input(&s.launcher.find, type_::BODY().lh(20.0))
        .key("find")
        .label(placeholder)
        .single_line()
        .w_full()
        .color(p.text)
        .placeholder(placeholder, p.tertiary_text)
        .on_edit(|s: &mut App| &mut s.launcher.find)
        .on_input_change(|s: &mut App, tx: &mut Tx| dispatch(s, Event::FindEdited, tx))
        .on_input_key(|s: &mut App, ev: &KeyEvent, tx: &mut Tx| super::view::on_key(s, ev, tx))
        .on_submit(super::view::on_enter)
}

/// The menu's lines under its title in their viewport, for row `row_index`'s `menu`.
fn layout(s: &App, row_index: usize, picked: usize, menu: Menu) -> (Vec<Line>, scroll::Lines) {
    let list = actions::shown(s, row_index, menu);
    let mut lines = Vec::with_capacity(list.len() + 4);
    let mut last_section = None;
    for (i, (_, a)) in list.iter().enumerate() {
        if last_section.is_some_and(|s| s != a.section) {
            lines.push(Line::Separator);
        }
        if last_section != Some(a.section) && a.heading.is_some() {
            lines.push(Line::Heading(i));
        }
        last_section = Some(a.section);
        lines.push(Line::Action(i));
    }
    let heights = lines.iter().map(|l| l.height()).collect();
    let keys = lines
        .iter()
        .enumerate()
        .map(|(n, l)| match l {
            Line::Heading(_) => format!("action-heading-{n}"),
            Line::Separator => format!("action-rule-{n}"),
            Line::Action(i) => format!("action-{i}"),
        })
        .collect();
    let focus = lines.iter().position(|l| matches!(l, Line::Action(n) if *n == picked)).unwrap_or(0);
    let lead = scroll::lead(focus, |n| !matches!(lines[n], Line::Action(_)));
    // The title and the search field stay put; the lines between them scroll.
    let budget = MAX_H() - 2.0 * PAD - HEADING_H - FIND_H;
    (lines, scroll::Lines::new("actions-lines".into(), keys, heights, focus, lead).height(budget))
}

/// The menu's lines, for `scroll::reveal`.
pub(super) fn laid(s: &App, row_index: usize, picked: usize, menu: Menu) -> scroll::Lines {
    layout(s, row_index, picked, menu).1
}

/// The menu itself, pinned to the launcher's bottom-right corner. Its lines scroll by wheel or
/// trackpad when they outgrow it.
pub fn popover_menu(s: &App, row_index: usize, picked: usize, menu: Menu, p: &Palette) -> El {
    let rows = items::rows(s);
    let title = rows.get(row_index).map_or_else(|| s.launcher.stack.last().map(|f| f.title.clone()).unwrap_or_default(), |r| r.title.clone());
    let heading_text = match menu {
        Menu::Top => title,
        Menu::Sub(i) => actions::for_picked(s, row_index).into_iter().nth(i).map(|a| a.title).unwrap_or_default(),
    };
    let (lines, laid) = layout(s, row_index, picked, menu);
    // Rows inset by the padding; separators run edge to edge, as Raycast's lines do.
    // A submenu's heading leads with ‹ and takes you back to the menu it came from.
    let head = match menu {
        Menu::Top => popover_heading(&heading_text, None, p),
        Menu::Sub(_) => popover_heading(&heading_text, Some(rycast_ui::widgets::back_chevron(p)), p)
            .key("submenu-back")
            .radius(6.0)
            .hover_fill(rycast_ui::widgets::hovered(p))
            .help("Back  esc")
            .on_press_tx(|s: &mut App, tx: &mut Tx| super::view::escape(s, tx)),
    };
    let mut body = rune::col().w_full().py(PAD).gap(0.0).child(head.mx(PAD));
    if lines.is_empty() {
        body = body.child(row().h(ROW_H).px(12.0).mx(PAD).center_y().child(text("No actions").font(type_::BODY()).color(p.tertiary_text)));
    } else {
        let (p, list) = (*p, actions::shown(s, row_index, menu));
        let h = laid.total().min(laid.height);
        body = body.child(scroll::viewport(s, &laid, move |s: &App, n| menu_line(s, lines[n], &list, (row_index, menu), picked, &p)).h(h));
    }
    let placeholder = match menu {
        Menu::Top => "Search for actions…",
        Menu::Sub(_) => "Search…",
    };
    let find = row().h(FIND_H).px(14.0).center_y().child(find_field(s, placeholder, p));
    rycast_ui::motion::popover(popover("actions", WIDTH, p), (1.0, 1.0)).pin(None, None, Some(INSET), Some(INSET)).child(body).child(popover_rule(p).my(0.0)).child(find)
}

/// One line of the menu: a heading, a separator or an action.
fn menu_line(s: &App, line: Line, list: &[(usize, Action)], (row_index, menu): (usize, Menu), picked: usize, p: &Palette) -> El {
    // The icon slot only when some action has an icon, so titles line up either way.
    let icons = list.iter().any(|(_, a)| a.icon != rycast_catalog::Icon::None || a.symbol().is_some());
    match line {
        Line::Heading(i) => popover_heading(list.get(i).and_then(|(_, a)| a.heading.as_deref()).unwrap_or_default(), None, p).mx(PAD),
        // Padded rather than margined: a virtual row's height leaves its margins out.
        Line::Separator => rune::col().w_full().py(4.0).child(popover_rule(p).my(0.0)),
        Line::Action(i) => match list.get(i) {
            Some((_, a)) => action_row(s, i, a, icons, i == picked, p).mx(PAD).on_press_tx(move |s: &mut App, tx: &mut Tx| {
                // Clicking runs the action as ↵ would: pick it, then submit.
                let count = actions::shown(s, row_index, menu).len();
                dispatch(s, Event::Pick { index: i, count }, tx);
                dispatch(s, Event::Submit { count }, tx);
            }),
            None => el(),
        },
    }
}

fn action_row(s: &App, i: usize, a: &Action, icons: bool, selected: bool, p: &Palette) -> El {
    let ink = match (selected, a.style) {
        (_, Style::Destructive) => p.danger,
        (true, Style::Default) => p.selection_text,
        (false, Style::Default) => p.text,
    };
    let mut r = row().key(format!("action-{i}")).h(ROW_H).px(8.0).gap(10.0).radius(metrics::ROW_RADIUS()).center_y().hover_fill(rycast_ui::widgets::hovered(p));
    r = r.child(rycast_ui::widgets::pick_slot("pick-action", selected, metrics::ROW_RADIUS(), p));
    if icons {
        r = r.child(match (&a.icon, a.symbol()) {
            (rycast_catalog::Icon::None, Some(sym)) => {
                let quiet = if a.style == Style::Destructive { p.danger } else if selected { p.selection_text } else { p.secondary_text };
                rune::el().size(18.0, 18.0).center().child(rycast_ui::symbols::draw(sym, 16.0, quiet))
            }
            (icon, _) => crate::images::icon(s, icon, 18.0, selected, p),
        });
    }
    r = r.child(text(a.title.as_str()).font(type_::BODY()).color(ink).truncate()).child(spacer());
    if let Some(label) = a.label() {
        r = r.child(keys(&label, p));
    }
    if matches!(a.kind, Kind::Submenu(_)) {
        r = r.child(text("›").font(type_::BODY()).color(ink));
    }
    r
}
