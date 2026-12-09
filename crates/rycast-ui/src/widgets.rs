//! Widgets shared by the shell, features and the plugin host.

use rune::{Color, El, Image, SurfaceFit, col, el, row, spacer, text};

use crate::{Palette, metrics, type_};

/// What sits at the start of a row.
pub enum RowIcon<'a> {
    None,
    /// Already drawn at [`metrics::ICON`] (a plugin's image, with its mask and tint).
    Drawn(El),
    /// A decoded app icon.
    Image(&'a Image),
    /// A glyph or emoji drawn on a quiet tile (commands, plugin items).
    Glyph(&'a str),
}

/// The leading icon slot, always the same size so titles line up.
pub fn icon(icon: RowIcon<'_>, selected: bool, p: &Palette) -> El {
    let slot = el().size(metrics::ICON, metrics::ICON).center().radius(5.0);
    match icon {
        RowIcon::None => slot,
        RowIcon::Drawn(el) => el,
        RowIcon::Image(img) => slot.pixels_fit(img.pixels(), SurfaceFit::Fit),
        RowIcon::Glyph(g) => {
            let ink = if selected { p.text_on_selected } else { p.text_strong };
            slot.fill(p.tile).child(text(g).font(type_::LABEL).color(ink))
        }
    }
}

/// One row of results: icon, title, a quiet detail, and an optional badge (an alias or hotkey).
pub fn result_row(key: impl Into<String>, lead: RowIcon<'_>, title: &str, detail: &str, badge: Option<&str>, selected: bool, p: &Palette) -> El {
    let (fill, ink, quiet) = if selected {
        (p.row_selected, p.text_on_selected, p.text_on_selected.alpha(0.75))
    } else {
        (Color::TRANSPARENT, p.text_strong, p.text_weak)
    };
    let mut r = row()
        .key(key.into())
        .h(metrics::ROW_H)
        .px(10.0)
        .gap(10.0)
        .radius(metrics::ROW_RADIUS)
        .center_y()
        .fill(fill)
        .child(icon(lead, selected, p))
        .child(text(title).font(type_::BODY).color(ink).truncate())
        .child(text(detail).font(type_::LABEL).color(quiet).truncate())
        .child(spacer());
    if let Some(b) = badge {
        r = r.child(if selected { keycap_highlighted(b, p) } else { keycap(b, p) });
    }
    r
}

/// A small rounded label: a shortcut (`⌥ Space`), an alias, a kind.
pub fn keycap(label: &str, p: &Palette) -> El {
    keycap_in(label, p.tile, p.text_weak)
}

/// A keycap on the accent color: on a picked row, or waiting for a chord.
pub fn keycap_highlighted(label: &str, p: &Palette) -> El {
    keycap_in(label, p.text_on_selected.alpha(0.2), p.text_on_selected)
}

fn keycap_in(label: &str, fill: Color, ink: Color) -> El {
    row().px(7.0).h(22.0).center_y().radius(5.0).fill(fill).child(text(label).font(type_::LABEL).color(ink))
}

/// The bar along the panel's foot: a status on the left, key hints on the right.
pub fn footer(status: &str, hints: &[(&str, &str)], p: &Palette) -> El {
    let mut bar = row()
        .key("footer")
        .h(metrics::FOOTER_H)
        .px(14.0)
        .gap(14.0)
        .center_y()
        .child(text(status).font(type_::LABEL).color(p.text_weak))
        .child(spacer());
    for (label, keys) in hints {
        bar = bar.child(row().gap(6.0).center_y().child(text(*label).font(type_::LABEL).color(p.text_weak)).child(keycap(keys, p)));
    }
    bar
}

/// How a button looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonStyle {
    /// The accent color: the action Enter takes, or one in progress.
    Primary,
    Plain,
}

/// A push button.
pub fn button(key: impl Into<String>, label: &str, style: ButtonStyle, p: &Palette) -> El {
    let (fill, ink) = match style {
        ButtonStyle::Primary => (p.row_selected, p.text_on_selected),
        ButtonStyle::Plain => (p.tile, p.text_strong),
    };
    row().key(key.into()).h(30.0).px(14.0).center_y().radius(7.0).fill(fill).child(text(label).font(type_::LABEL).color(ink))
}

/// A section heading over a group of rows.
pub fn heading(label: &str, p: &Palette) -> El {
    row().h(26.0).px(10.0).center_y().child(text(label).font(type_::LABEL).color(p.text_weak))
}

/// A card that groups settings or a question: rounded, bordered, padded.
pub fn card(p: &Palette) -> El {
    col().w_full().min_w(0.0).padding(14.0).gap(10.0).radius(10.0).fill(p.tile.alpha(0.3)).border(1.0, p.panel_border)
}
