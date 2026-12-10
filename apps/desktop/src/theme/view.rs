//! Settings → General's Appearance card: follow the system or pick light or dark, the theme each
//! appearance uses (a swatch of its colours), and the way to a theme file of one's own.

use rune::{El, Tx, col, el, row, spacer, text};
use rycast_ui::widgets::{ButtonStyle, button, card};
use rycast_ui::{Appearance, Palette, Theme, type_};

use super::{Mode, current, state};
use crate::App;

pub fn card_for(s: &App, p: &Palette) -> El {
    let st = state(s);
    let mut modes = row().gap(4.0).padding(3.0).radius(8.0).fill(p.control);
    for m in Mode::ALL {
        let on = st.choice.mode == m;
        modes = modes.child(
            row()
                .key(format!("mode-{}", m.title()))
                .h(26.0)
                .px(12.0)
                .center_y()
                .radius(6.0)
                .fill(if on { p.raised } else { rune::Color::TRANSPARENT })
                .child(text(m.title()).font(type_::LABEL).color(if on { p.text } else { p.secondary_text }))
                .on_press(move |s: &mut App| {
                    super::set_mode(s, m);
                }),
        );
    }
    let mut c = card(p).child(line("Appearance", modes, p));
    for a in Appearance::ALL {
        let label = match a {
            Appearance::Dark => "Dark theme",
            Appearance::Light => "Light theme",
        };
        let mut swatches = row().gap(10.0).flex_wrap().grow(1.0).min_w(0.0);
        for t in st.themes.iter().filter(|t| t.appearance == a) {
            let picked = current(st, a).is_some_and(|c| c.id == t.id);
            swatches = swatches.child(swatch(t, picked, p));
        }
        c = c.child(line(label, swatches, p));
    }
    for b in &st.broken {
        c = c.child(text(b.to_string()).font(type_::LABEL).color(p.danger).w_full().wrap());
    }
    c.child(
        row()
            .gap(8.0)
            .child(text("Themes are TOML files: edit one and Rycast picks the change up at once.").font(type_::LABEL).color(p.secondary_text).grow(1.0).min_w(0.0).wrap())
            .child(spacer())
            .child(button("theme-customize", "Customize Theme…", ButtonStyle::Plain, p).on_press_tx(|s: &mut App, tx: &mut Tx| {
                let a = super::showing(s);
                let notice = match super::customize(s, a) {
                    Ok(path) => {
                        tx.open_url(&format!("file://{}", path.display())).ok();
                        format!("Editing {}", path.display())
                    }
                    Err(e) => format!("Couldn't write the theme file: {e}"),
                };
                crate::settings::state_mut(s).notice = Some(notice);
            }))
            .child(button("theme-folder", "Open Themes Folder", ButtonStyle::Plain, p).on_press_tx(|s: &mut App, tx: &mut Tx| {
                let dir = super::folder(s);
                std::fs::create_dir_all(&dir).ok();
                tx.open_url(&format!("file://{}", dir.display())).ok();
            })),
    )
}

fn line(label: &str, value: El, p: &Palette) -> El {
    row().w_full().gap(12.0).center_y().child(text(label).font(type_::LABEL).color(p.secondary_text).w(150.0)).child(value)
}

/// A theme as a little picture of itself: its surface, a selected row and its accent, and its
/// name under it. The one in use has an accent ring.
fn swatch(t: &Theme, picked: bool, p: &Palette) -> El {
    let tp = t.palette();
    let id = t.id.clone();
    let preview = col()
        .w(96.0)
        .h(58.0)
        .padding(8.0)
        .gap(5.0)
        .radius(8.0)
        .fill(tp.background.alpha(1.0))
        .border(1.0, tp.border)
        .child(row().h(8.0).w(48.0).radius(3.0).fill(tp.secondary_text.alpha(0.5)))
        .child(row().h(12.0).w_full().px(4.0).gap(4.0).center_y().radius(4.0).fill(tp.selection).child(el().size(5.0, 5.0).radius(2.5).fill(tp.accent)).child(row().h(4.0).w(30.0).radius(2.0).fill(tp.text)))
        .child(row().h(6.0).w(60.0).radius(3.0).fill(tp.secondary_text.alpha(0.35)));
    let ring = col().padding(2.0).radius(10.0).border(2.0, if picked { p.accent } else { rune::Color::TRANSPARENT }).child(preview);
    col()
        .key(format!("theme-{}", t.id))
        .gap(4.0)
        .items_center()
        .child(ring)
        .child(text(t.name.as_str()).font(type_::LABEL).color(if picked { p.text } else { p.secondary_text }))
        .on_press(move |s: &mut App| {
            super::set_theme(s, &id);
        })
}
