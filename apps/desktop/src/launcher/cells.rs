//! A grid of pictures (Raycast's `Grid` with image content: `aspectRatio`, `fit`, `inset`): each
//! cell a rounded tile holding the item's picture, its title underneath, under its section's
//! heading. The pick is a bright ring around the tile, as in Raycast's GIF grids. Glyph-only
//! grids (emoji) keep the denser glyph layout in `list::grid`.

use rune::{Color, El, SurfaceFit, Tx, col, row, text};
use rycast_ui::{Palette, metrics};

use super::actions;
use super::items;
use super::list::{GridLine, grid_heading, grid_lines, window};
use super::views::{Cells, Fit};
use crate::App;

/// Space between cells.
const GAP: f32 = 8.0;
/// The room around a tile for the pick's ring.
const RING: f32 = 3.0;
/// A title line under each tile.
const TITLE_H: f32 = 24.0;
/// The cell titles: Raycast's are white and a little heavy.
const TITLE: rune::tok::TextStyle = rune::tok::TextStyle::new(12.5, 500.0);

pub fn pictures(s: &App, cols: usize, cells: Cells, picked: usize, p: &Palette, mut area: El) -> El {
    let rows = items::rows(s);
    if rows.is_empty() {
        let message = if s.launcher.query.text.trim().is_empty() { "Nothing here yet" } else { "No results" };
        return area.child(rycast_ui::widgets::heading(message, p));
    }
    let cell_w = (metrics::PANEL.0 - 2.0 * metrics::LIST_INSET - GAP * (cols - 1) as f32) / cols as f32;
    let tile_h = cell_w / cells.aspect_ratio.ratio();
    let data = s.launcher.stack.last().and_then(|f| f.data());
    let lines = grid_lines(&rows, data, cols);
    // Whole lines, scrolled so the pick's stays in view above the action bar.
    let heights: Vec<f32> = lines
        .iter()
        .map(|l| match l {
            GridLine::Heading(_) => metrics::SECTION_H,
            GridLine::Cells(_) => tile_h + TITLE_H + GAP,
        })
        .collect();
    let focus = lines.iter().position(|l| matches!(l, GridLine::Cells(c) if c.contains(&picked))).unwrap_or(0);
    let body_h = metrics::BODY_H - metrics::FOOT_H - metrics::LIST_INSET;
    let inset = cell_w.min(tile_h) * cells.inset.fraction();
    let fit = match cells.fit {
        Fit::Contain => SurfaceFit::Fit,
        Fit::Fill => SurfaceFit::Fill,
    };
    // Then more lines under the action bar, where they fade out.
    let mut shown = window(&heights, focus, body_h);
    while shown.end < lines.len() && heights[shown.start..=shown.end].iter().sum::<f32>() <= metrics::BODY_H {
        shown.end += 1;
    }
    for line in &lines[shown] {
        let chunk = match line {
            GridLine::Heading(sec) => {
                if let Some(h) = grid_heading(data, *sec, p) {
                    area = area.child(h.px(2.0));
                }
                continue;
            }
            GridLine::Cells(c) => c,
        };
        let mut strip = row().w_full().gap(GAP).mb(GAP);
        for &i in chunk {
            let item = &rows[i];
            let selected = i == picked;
            let icon = match (&item.target, data) {
                (items::Target::ViewItem(k), Some(d)) => d.items.get(*k).map(|it| &it.icon),
                _ => None,
            };
            let picture = icon.map_or_else(rune::el, |icon| crate::images::picture(s, icon, cell_w - RING * 2.0 - inset * 2.0, tile_h - RING * 2.0 - inset * 2.0, fit, false, p));
            // The pick is a bright ring just outside the tile, so a photo can't hide it.
            let ring = if selected { p.focus } else { Color::TRANSPARENT };
            let tile = col().w(cell_w - RING * 2.0).h(tile_h - RING * 2.0).radius(9.0).clip_rounded(9.0).fill(p.control).center().child(picture);
            let tile = col().w(cell_w).h(tile_h).center().radius(12.0).border(2.0, ring).child(tile);
            let cell = col()
                .key(format!("cell-{i}"))
                .w(cell_w)
                .gap(5.0)
                .child(tile)
                .child(text(item.title.as_str()).font(TITLE.lh(TITLE_H - 6.0)).color(if selected { p.text } else { p.text.alpha(p.text.a * 0.85) }).truncate().w(cell_w))
                .on_press_tx(move |s: &mut App, tx: &mut Tx| {
                    if let Some(r) = items::rows(s).into_iter().nth(i) {
                        actions::run_row(s, &r, tx);
                    }
                });
            strip = strip.child(cell);
        }
        area = area.child(strip);
    }
    area.gap(0.0)
}
