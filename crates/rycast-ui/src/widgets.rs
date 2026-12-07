//! Widgets shared by the shell, features and the plugin host.

use rune::{Color, El, row, spacer, text};

use crate::{Palette, metrics, type_};

/// One row of the launcher's results: a title, a quiet trailing detail, selected or not.
pub fn result_row(key: impl Into<String>, title: &str, detail: &str, selected: bool, p: &Palette) -> El {
    let (fill, ink, quiet) = if selected {
        (p.row_selected, p.text_on_selected, p.text_on_selected.alpha(0.75))
    } else {
        (Color::TRANSPARENT, p.text_strong, p.text_weak)
    };
    row()
        .key(key.into())
        .h(metrics::ROW_H)
        .px(12.0)
        .gap(10.0)
        .radius(metrics::ROW_RADIUS)
        .center_y()
        .fill(fill)
        .child(text(title).font(type_::BODY).color(ink))
        .child(spacer())
        .child(text(detail).font(type_::LABEL).color(quiet))
}
