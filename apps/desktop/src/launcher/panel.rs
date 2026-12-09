//! Draws the action panel (⌘K): the picked row's actions in their sections (a heading for a
//! titled one, a line between them), each with its glyph, its shortcut and, for a submenu, a
//! chevron. Destructive actions draw in red. Keyboard order is the flat order drawn here, so the
//! headings are never picked.

use rune::{El, Tx, el, row, spacer, text};
use rycast_ui::widgets::{heading, keycap, keycap_highlighted};
use rycast_ui::{Palette, metrics, type_};

use super::action_spec::Style;
use super::actions::{self, Action, Kind};
use super::view::dispatch;
use super::{Event, Menu, items};
use crate::App;

/// Action rows drawn at once; the pick scrolls them.
const SHOWN: usize = 8;
/// An action row's height: tighter than a result row, as Raycast's panel is.
const ROW_H: f32 = 34.0;

pub fn view(s: &App, row_index: usize, picked: usize, menu: Menu, p: &Palette, mut area: El) -> El {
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
    area = area.child(heading(&heading_text, p));
    // The icon slot only when some action has an icon, so titles line up either way.
    let icons = list.iter().any(|a| a.icon != rycast_catalog::Icon::None);
    let start = picked.saturating_sub(SHOWN - 1).min(list.len().saturating_sub(SHOWN));
    let mut last_section = None;
    for (i, a) in list.iter().enumerate().skip(start).take(SHOWN) {
        if last_section.is_some_and(|s| s != a.section) {
            area = area.child(el().h(1.0).w_full().my(3.0).fill(p.separator));
        }
        if last_section != Some(a.section)
            && let Some(h) = &a.heading
        {
            area = area.child(heading(h, p));
        }
        last_section = Some(a.section);
        area = area.child(action_row(s, i, a, icons, i == picked, p).on_press_tx(move |s: &mut App, tx: &mut Tx| {
            // Clicking runs the action as ↵ would: pick it, then submit.
            let count = actions::showing(s, row_index, menu).len();
            dispatch(s, Event::Pick { index: i, count }, tx);
            dispatch(s, Event::Submit { count }, tx);
        }));
    }
    area
}

fn action_row(s: &App, i: usize, a: &Action, icons: bool, selected: bool, p: &Palette) -> El {
    let (fill, ink) = match (selected, a.style) {
        (true, _) => (p.row_selected, p.text_on_selected),
        (false, Style::Destructive) => (rune::Color::TRANSPARENT, p.danger),
        (false, Style::Default) => (rune::Color::TRANSPARENT, p.text_strong),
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
        r = r.child(if selected { keycap_highlighted(&label, p) } else { keycap(&label, p) });
    }
    if matches!(a.kind, Kind::Submenu(_)) {
        r = r.child(text("›").font(type_::BODY).color(ink));
    }
    r
}
