//! Settings → Appearance's first card: follow the system or pick light or dark, the theme each
//! appearance uses (a swatch of its colours), and the themes folder. The colour editor under it
//! is Settings' own (`rycast_feature_settings::appearance`).

use rune::{El, Tx, col, el, row, text};
use rycast_ui::theme::Origin;
use rycast_ui::{Appearance, Palette, Theme, type_};

use super::{Mode, current, state};
use crate::App;
use crate::surfaces::settings::ui;

pub fn card_for(s: &App, p: &Palette) -> El {
    let st = state(s);
    let mut modes = ui::segments(p);
    for m in Mode::ALL {
        modes = modes.child(ui::segment(format!("mode-{}", m.title()), m.title(), st.choice.mode == m, p).on_press(move |s: &mut App| {
            super::set_mode(s, m);
        }));
    }
    let mut rows = vec![ui::setting("Appearance", Some("Follow the system, or always use light or dark."), modes, p)];
    for a in Appearance::ALL {
        let label = match a {
            Appearance::Dark => "Dark theme",
            Appearance::Light => "Light theme",
        };
        // The swatches get the row's whole width under the label and wrap into a grid, like
        // macOS System Settings' wallpaper picker: beside the label they were one row that ran
        // off the card's right edge once there were more than three themes.
        let mut swatches = row().w_full().min_w(0.0).gap(12.0).flex_wrap();
        for t in st.themes.iter().filter(|t| t.appearance == a) {
            let picked = current(st, a).is_some_and(|c| c.id == t.id);
            swatches = swatches.child(swatch(&super::shown(st, t), picked, p));
        }
        rows.push(ui::setting_stacked(label, swatches, p));
    }
    for b in st.broken.iter().map(ToString::to_string).chain(st.look_errors.iter().cloned()) {
        rows.push(row().w_full().px(12.0).py(8.0).child(text(b).font(type_::caption()).color(p.danger).w_full().wrap()));
    }
    // Rune's `open_url` refuses `file:` links (only http, https and mailto open), which left
    // these buttons doing nothing on macOS: local paths go through `open_path`/`reveal_path`.
    let file = super::editing(s).filter(|t| t.origin == Origin::User).map(|t| super::path_of(s, &t.id));
    let mut buttons = row().gap(8.0).center_y();
    if let Some(file) = file {
        buttons = buttons.child(ui::push("theme-reveal", crate::launcher::actions::reveal_label(), p).on_press(move |s: &mut App, tx: &mut Tx| {
            if let Err(e) = crate::shell::opens::reveal(tx, &file) {
                crate::surfaces::settings::state_mut(s).notice = Some(format!("Couldn't show the theme file: {e}"));
            }
        }));
    }
    buttons = buttons.child(ui::push("theme-folder", "Open Folder", p).on_press(|s: &mut App, tx: &mut Tx| {
        let dir = super::folder(s);
        let opened = std::fs::create_dir_all(&dir).map_err(|e| e.to_string()).and_then(|()| crate::shell::opens::path(tx, &dir).map_err(|e| e.to_string()));
        if let Err(e) = opened {
            crate::surfaces::settings::state_mut(s).notice = Some(format!("Couldn't open the themes folder: {e}"));
        }
    }));
    rows.push(ui::setting("Theme files", Some("Each theme is a TOML file; write your own in the themes folder. Changes made below or by Quick AI stay on top of a theme until you reset it."), buttons, p));
    ui::section(Some("Appearance"), rows, p)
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
        .child(text(t.name.as_str()).font(type_::label()).color(if picked { p.text } else { p.secondary_text }))
        .on_press(move |s: &mut App| {
            super::set_theme(s, &id);
        })
}
