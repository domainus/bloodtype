//! The launcher panel's view: a search field over the ranked results.

use rune::{Color, Cx, El, Key, KeyEvent, Tx, col, el, row, text, text_input};
use rycast_ui::widgets::result_row;
use rycast_ui::{Palette, metrics, type_};

use super::{Effect, Event, Phase, items, step};
use crate::App;

pub fn view(s: &App, _: &mut Cx<App>) -> El {
    let p = Palette::new(true);
    let found = items::ranked(s);
    let picked = match s.launcher.phase {
        Phase::Open { picked } => picked,
        Phase::Hidden => 0,
    };
    let field = text_input(&s.launcher.query, type_::BODY.lh(26.0))
        .key("query")
        .label("Search")
        .single_line()
        .grow(1.0)
        .color(p.text_strong)
        .placeholder("Search for apps and commands", p.text_weak)
        .on_edit(|s: &mut App| &mut s.launcher.query)
        .on_input_change(|s: &mut App, tx| dispatch(s, Event::QueryEdited, tx))
        .on_input_key(on_key)
        .on_submit(|s: &mut App, tx: &mut Tx| {
            let count = items::ranked(s).len();
            dispatch(s, Event::Submit { count }, tx);
        });
    let mut panel = col()
        .key("panel")
        .w_full()
        .grow(1.0)
        .radius(metrics::PANEL_RADIUS)
        .clip_rounded(metrics::PANEL_RADIUS)
        .fill(p.panel)
        .border(1.0, p.panel_border)
        .child(row().h(metrics::SEARCH_H).px(18.0).gap(12.0).center_y().window_drag()
            .child(text("⌕").font(type_::TITLE.lh(26.0)).color(p.text_weak))
            .child(field));
    if !found.is_empty() {
        let mut results = col().key("results").padding(6.0).gap(2.0);
        for (i, item) in found.iter().take(metrics::MAX_ROWS).enumerate() {
            results = results.child(result_row(format!("result-{i}"), &item.title, &item.detail, i == picked, &p));
        }
        panel = panel.child(el().h(1.0).w_full().fill(p.separator)).child(results);
    }
    col().w_full().h_full().fill(Color::TRANSPARENT).child(panel)
}

fn on_key(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let count = items::ranked(s).len().min(metrics::MAX_ROWS);
    let event = match ev.key {
        Key::Down => Event::Move { delta: 1, count },
        Key::Up => Event::Move { delta: -1, count },
        Key::Escape => Event::Dismiss,
        _ => return false,
    };
    dispatch(s, event, tx);
    true
}

/// Steps the launcher's state machine and runs the effects it returns.
pub fn dispatch(s: &mut App, ev: Event, tx: &mut Tx) {
    for effect in step(&mut s.launcher, ev) {
        match effect {
            Effect::ShowWindow => crate::shell::window::show(s),
            Effect::HideWindow => tx.close_window(),
            Effect::ClearQuery => s.launcher.query.clear(),
            Effect::Run(i) => {
                if let Some(source) = items::ranked(s).into_iter().nth(i).map(|item| item.source) {
                    items::run(s, &source, tx);
                }
            }
        }
    }
}
