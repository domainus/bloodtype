//! A grid of pictures (Raycast's `Grid` with image content: `aspectRatio`, `fit`, `inset`): each
//! cell a rounded tile holding the item's picture, its title underneath, under its section's
//! heading. The pick is a bright ring around the tile, as in Raycast's GIF grids. Glyph-only
//! grids (emoji) keep the denser glyph layout in `list::grid`.

use rune::{El, SurfaceFit, Tx, col, row, text};
use rycast_ui::{Palette, metrics};

use super::{actions, items, scroll};
use super::list::{GridLine, grid_heading, grid_laid, grid_lines};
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

/// How a picture grid draws: each cell's width and its tile's height.
fn sizes(cols: usize, cells: Cells) -> (f32, f32) {
    let cell_w = (metrics::PANEL.0 - 2.0 * metrics::LIST_INSET - GAP * (cols - 1) as f32) / cols as f32;
    (cell_w, cell_w / cells.aspect_ratio.ratio())
}

/// The picture grid's lines, for `scroll::reveal`.
pub(super) fn laid(s: &App, cols: usize, cells: Cells, picked: usize) -> scroll::Lines {
    let data = s.launcher.stack.last().and_then(|f| f.data());
    let (_, tile_h) = sizes(cols, cells);
    grid_laid(s, &grid_lines(&items::rows(s), data, cols), picked, tile_h + TITLE_H + GAP)
}

/// The grid, scrolling by wheel or trackpad; the keys move the pick and `scroll::reveal`
/// keeps it in view above the action bar.
pub fn pictures(s: &App, cols: usize, cells: Cells, picked: usize, p: &Palette, area: El) -> El {
    let rows = items::rows(s);
    if rows.is_empty() {
        let message = if s.launcher.query.text.trim().is_empty() { "Nothing here yet" } else { "No results" };
        return area.child(rycast_ui::widgets::heading(message, p));
    }
    let (_, tile_h) = sizes(cols, cells);
    let data = s.launcher.stack.last().and_then(|f| f.data());
    let lines = grid_lines(&rows, data, cols);
    let laid = grid_laid(s, &lines, picked, tile_h + TITLE_H + GAP);
    let p = *p;
    area.gap(0.0).child(scroll::viewport(s, &laid, move |s: &App, n| line(s, &lines[n], &rows, (cols, cells), picked, &p)).grow(1.0))
}

/// One line of the grid: a heading, or a strip of tiles.
fn line(s: &App, line: &GridLine, rows: &[items::Row], (cols, cells): (usize, Cells), picked: usize, p: &Palette) -> El {
    let data = s.launcher.stack.last().and_then(|f| f.data());
    let chunk = match line {
        GridLine::Heading(sec) => return grid_heading(data, *sec, p).map_or_else(rune::el, |h| h.px(2.0)),
        GridLine::Cells(c) => c,
    };
    let (cell_w, tile_h) = sizes(cols, cells);
    let inset = cell_w.min(tile_h) * cells.inset.fraction();
    let fit = match cells.fit {
        Fit::Contain => SurfaceFit::Fit,
        Fit::Fill => SurfaceFit::Fill,
    };
    let mut strip = row().w_full().gap(GAP).pb(GAP);
    for &i in chunk {
        let item = &rows[i];
        let selected = i == picked;
        let icon = match (&item.target, data) {
            (items::Target::ViewItem(k), Some(d)) => d.items.get(*k).map(|it| &it.icon),
            _ => None,
        };
        let picture = icon.map_or_else(rune::el, |icon| crate::images::picture(s, icon, cell_w - RING * 2.0 - inset * 2.0, tile_h - RING * 2.0 - inset * 2.0, fit, false, p));
        // The pick is a bright ring just outside the tile, so a photo can't hide it; it glides
        // from tile to tile as the pick moves.
        let ring = match selected {
            true => rune::el().key("pick").matched("pick-tile").motion(rycast_ui::motion::GLIDE).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).radius(12.0).border(2.0, p.focus),
            false => rune::el().key("unpicked").pin(Some(0.0), Some(0.0), None, None),
        };
        let tile = col().w(cell_w - RING * 2.0).h(tile_h - RING * 2.0).radius(9.0).clip_rounded(9.0).fill(p.control).hover_brightness(if p.is_dark() { 1.12 } else { 0.96 }).center().child(picture);
        let tile = col().w(cell_w).h(tile_h).center().radius(12.0).child(tile).child(ring);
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
    strip
}
