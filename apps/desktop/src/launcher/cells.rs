//! A grid of pictures (Raycast's `Grid` with image content: `aspectRatio`, `fit`, `inset`): each
//! cell a tile holding the item's picture, its title underneath. Glyph-only grids (emoji) keep
//! the denser glyph layout in `view::grid`.

use rune::{El, SurfaceFit, Tx, col, row, text};
use rycast_ui::{Palette, metrics, type_};

use super::actions;
use super::items;
use super::views::{Cells, Fit};
use crate::App;

/// Space between cells.
const GAP: f32 = 8.0;
/// A title line under each tile.
const TITLE_H: f32 = 20.0;

pub fn pictures(s: &App, cols: usize, cells: Cells, picked: usize, p: &Palette, mut area: El) -> El {
    let rows = items::rows(s);
    if rows.is_empty() {
        let message = if s.launcher.query.text.trim().is_empty() { "Nothing here yet" } else { "No results" };
        return area.child(rycast_ui::widgets::heading(message, p));
    }
    let cell_w = (metrics::PANEL.0 - 2.0 * metrics::LIST_INSET - GAP * (cols - 1) as f32) / cols as f32;
    let tile_h = cell_w / cells.aspect_ratio.ratio();
    // As many whole rows as the body holds, scrolled by rows so the pick stays in view.
    let body_h = metrics::BODY_H - metrics::FOOT_H - 2.0 * metrics::LIST_INSET;
    let fits = ((body_h + GAP) / (tile_h + TITLE_H + GAP)).floor().max(1.0) as usize;
    let lines = rows.len().div_ceil(cols);
    let first = (picked / cols).saturating_sub(fits - 1).min(lines.saturating_sub(fits));
    let inset = cell_w.min(tile_h) * cells.inset.fraction();
    let fit = match cells.fit {
        Fit::Contain => SurfaceFit::Fit,
        Fit::Fill => SurfaceFit::Fill,
    };
    let data = s.launcher.stack.last().and_then(|f| f.data());
    for (r, chunk) in rows.chunks(cols).enumerate().skip(first).take(fits) {
        let mut line = row().w_full().gap(GAP);
        for (c, item) in chunk.iter().enumerate() {
            let i = r * cols + c;
            let selected = i == picked;
            let icon = match (&item.target, data) {
                (items::Target::ViewItem(k), Some(d)) => d.items.get(*k).map(|it| &it.icon),
                _ => None,
            };
            let picture = icon.map_or_else(rune::el, |icon| crate::images::picture(s, icon, cell_w - 6.0 - inset * 2.0, tile_h - 6.0 - inset * 2.0, fit, false, p));
            // The pick is a ring around the tile, outside the picture so a photo can't cover it.
            let tile = col().w(cell_w - 6.0).h(tile_h - 6.0).radius(8.0).clip_rounded(8.0).fill(p.control).center().child(picture);
            let ring = col().w(cell_w).h(tile_h).radius(11.0).center().fill(if selected { p.selection } else { rune::Color::TRANSPARENT }).child(tile);
            let ink = if selected { p.text } else { p.secondary_text };
            let cell = col()
                .key(format!("cell-{i}"))
                .w(cell_w)
                .gap(2.0)
                .child(ring)
                .child(text(item.title.as_str()).font(type_::LABEL.lh(TITLE_H - 2.0)).color(ink).truncate().w(cell_w))
                .on_press_tx(move |s: &mut App, tx: &mut Tx| {
                    if let Some(r) = items::rows(s).into_iter().nth(i) {
                        actions::run_row(s, &r, tx);
                    }
                });
            line = line.child(cell);
        }
        area = area.child(line);
    }
    area.gap(GAP)
}
