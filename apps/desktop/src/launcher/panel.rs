//! Draws the action panel (⌘K) as Raycast does: a small menu floating over the launcher's
//! bottom-right corner, just above the action bar, with the view still showing under it
//! (developers.raycast.com, "Terminology": "Action Panel is located on the bottom right and can
//! be opened with ⌘K"). It lists the picked row's actions in their sections (a heading for a
//! titled one, a line between them), each with its glyph, its shortcut and, for a submenu, a
//! chevron. Destructive actions draw in red. Keyboard order is the flat order drawn here, so the
//! headings are never picked. The menu's height is bounded and its lines scroll so the pick
//! stays in view; a click outside it closes it.

use rune::{Color, El, Tx, col, el, row, spacer, text};
use rycast_ui::widgets::{heading, keys};
use rycast_ui::{Palette, metrics, type_};

use super::action_spec::Style;
use super::actions::{self, Action, Kind};
use super::list::window;
use super::view::dispatch;
use super::{Event, Menu, items};
use crate::App;

/// An action row's height: tighter than a result row, as Raycast's panel is.
const ROW_H: f32 = 34.0;
/// The menu's width.
const WIDTH: f32 = 340.0;
/// The menu's distance from the panel's right edge (lined up with the action bar's).
const INSET: f32 = metrics::BAR_INSET;
/// The lines' spacing, and the menu's own padding.
const GAP: f32 = 2.0;
const PAD: f32 = 6.0;
/// A heading line's height (`rycast_ui::widgets::heading`), and a separator's (1 pt and its margins).
const HEADING_H: f32 = metrics::SECTION_H;
const SEPARATOR_H: f32 = 7.0;
/// The tallest the menu grows: the launcher's body, less a margin above and below.
const MAX_H: f32 = metrics::BODY_H - metrics::FOOT_H - INSET;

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
            Line::Heading(_) => HEADING_H + GAP,
            Line::Separator => SEPARATOR_H + GAP,
            Line::Action(_) => ROW_H + GAP,
        }
    }
}

/// A clear layer over the whole launcher under the menu: a click on it closes the menu (as a
/// click outside Raycast's does), rather than reaching the rows beneath.
pub fn scrim() -> El {
    el().key("actions-scrim").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).fill(Color::TRANSPARENT).preserve_focus_on_press(true).on_press_tx(
        |s: &mut App, tx: &mut Tx| {
            dispatch(s, Event::ToggleActions { count: 0 }, tx);
        },
    )
}

/// The menu itself, pinned to the launcher's bottom-right corner above the footer.
pub fn popover(s: &App, row_index: usize, picked: usize, menu: Menu, p: &Palette) -> El {
    let rows = items::rows(s);
    let title = rows.get(row_index).map_or_else(|| s.launcher.stack.last().map(|f| f.title.clone()).unwrap_or_default(), |r| r.title.clone());
    let list = actions::showing(s, row_index, menu);
    let heading_text = match menu {
        Menu::Top => format!("Actions for {title}"),
        Menu::Sub(i) => {
            let parent = actions::for_picked(s, row_index).into_iter().nth(i).map(|a| a.title).unwrap_or_default();
            format!("{title} › {parent}")
        }
    };
    let mut lines = Vec::with_capacity(list.len() + 4);
    let mut last_section = None;
    for (i, a) in list.iter().enumerate() {
        if last_section.is_some_and(|s| s != a.section) {
            lines.push(Line::Separator);
        }
        if last_section != Some(a.section) && a.heading.is_some() {
            lines.push(Line::Heading(i));
        }
        last_section = Some(a.section);
        lines.push(Line::Action(i));
    }
    let heights: Vec<f32> = lines.iter().map(|l| l.height()).collect();
    let focus = lines.iter().position(|l| matches!(l, Line::Action(n) if *n == picked)).unwrap_or(0);
    // The title stays put; the lines under it scroll.
    let budget = MAX_H - 2.0 * PAD - HEADING_H - GAP;
    let shown = window(&heights, focus, budget);
    // The icon slot only when some action has an icon, so titles line up either way.
    let icons = list.iter().any(|a| a.icon != rycast_catalog::Icon::None);
    let mut area = col()
        .key("actions")
        .w(WIDTH)
        .padding(PAD)
        .gap(GAP)
        .pin(None, None, Some(INSET), Some(metrics::FOOT_H))
        .radius(12.0)
        .clip_rounded(12.0)
        .fill(p.raised)
        .border(1.0, p.border)
        .shadow(8.0, 24.0, p.shadow)
        .preserve_focus_on_press(true)
        .child(heading(&heading_text, p));
    for line in &lines[shown] {
        area = match *line {
            Line::Heading(i) => area.child(heading(list[i].heading.as_deref().unwrap_or_default(), p)),
            Line::Separator => area.child(el().h(1.0).w_full().my(3.0).fill(p.separator)),
            Line::Action(i) => area.child(action_row(s, i, &list[i], icons, i == picked, p).on_press_tx(move |s: &mut App, tx: &mut Tx| {
                // Clicking runs the action as ↵ would: pick it, then submit.
                let count = actions::showing(s, row_index, menu).len();
                dispatch(s, Event::Pick { index: i, count }, tx);
                dispatch(s, Event::Submit { count }, tx);
            })),
        };
    }
    area
}

fn action_row(s: &App, i: usize, a: &Action, icons: bool, selected: bool, p: &Palette) -> El {
    let fill = if selected { p.selection } else { Color::TRANSPARENT };
    let ink = match (selected, a.style) {
        (_, Style::Destructive) => p.danger,
        (true, Style::Default) => p.selection_text,
        (false, Style::Default) => p.text,
    };
    let mut r = row()
        .key(format!("action-{i}"))
        .h(ROW_H)
        .px(10.0)
        .gap(10.0)
        .radius(metrics::ROW_RADIUS)
        .center_y()
        .fill(fill);
    if icons {
        r = r.child(crate::images::icon(s, &a.icon, metrics::ICON, selected, p));
    }
    r = r.child(text(a.title.as_str()).font(type_::BODY).color(ink).truncate()).child(spacer());
    if let Some(label) = a.label() {
        r = r.child(keys(&label, p));
    }
    if matches!(a.kind, Kind::Submenu(_)) {
        r = r.child(text("›").font(type_::BODY).color(ink));
    }
    r
}
