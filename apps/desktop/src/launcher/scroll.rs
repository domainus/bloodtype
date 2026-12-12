//! Scrolling the launcher's lines: root search, a view's list or grid, and the ⌘K and ⌘P menus.
//! Each is a scroll viewport that builds only the lines in view (Rune's `virtual_rows`), so a
//! mouse wheel or trackpad scrolls it as any list scrolls, without moving the pick, as Raycast's
//! lists do. The keys move the pick, and [`reveal`] then scrolls the least that shows it, above
//! the action bar where a list runs under it.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use rune::{El, GrowthSpec, ScrollPos, ScrollSpec, Tx, col};

use crate::App;

/// Where each of the launcher's viewports is scrolled and how tall it is, `(offset, height)`
/// by viewport key, as Rune last reported it: [`reveal`] reads it to know whether the pick shows.
#[derive(Clone, Default)]
pub struct Seen(Rc<RefCell<HashMap<String, (f32, f32)>>>);

impl Seen {
    fn get(&self, key: &str) -> Option<(f32, f32)> {
        self.0.borrow().get(key).copied()
    }

    fn set(&self, key: &str, at: (f32, f32)) {
        self.0.borrow_mut().insert(key.to_owned(), at);
    }
}

/// A scrolling column of lines, laid out before it's drawn: what [`viewport`] draws and
/// [`reveal`] scrolls.
pub struct Lines {
    /// The viewport's key.
    pub key: String,
    /// Each line's element key and height, in order.
    pub keys: Vec<String>,
    pub heights: Vec<f32>,
    /// The lines that show with the pick: its own, and the headings just above it.
    pub pick: Range<usize>,
    /// How much of the viewport's foot something drawn over it covers (the action bar), and so
    /// the room left under the last line.
    pub cover: f32,
    /// The viewport's height until Rune reports it.
    pub height: f32,
}

impl Lines {
    /// Lines keyed `keys` and `heights` tall in the viewport `key`, the pick on line `focus` with
    /// `lead` lines (headings) above it showing with it.
    pub fn new(key: String, keys: Vec<String>, heights: Vec<f32>, focus: usize, lead: usize) -> Self {
        let focus = focus.min(heights.len().saturating_sub(1));
        let pick = focus.saturating_sub(lead)..(focus + 1).min(heights.len());
        Self { key, keys, heights, pick, cover: 0.0, height: 0.0 }
    }

    pub fn cover(self, cover: f32) -> Self {
        Self { cover, ..self }
    }

    pub fn height(self, height: f32) -> Self {
        Self { height, ..self }
    }

    pub fn total(&self) -> f32 {
        self.heights.iter().sum()
    }
}

/// How many heading lines sit directly above line `focus`, given which lines are headings.
pub fn lead(focus: usize, heading: impl Fn(usize) -> bool) -> usize {
    (0..focus).rev().take_while(|&n| heading(n)).count()
}

/// The viewport for `lines`, line `i` built by `build(s, i)` only while it's in view (or near
/// it). Rows must find their item by index into what they captured, never by reading the pick.
pub fn viewport(s: &App, lines: &Lines, build: impl Fn(&App, usize) -> El + 'static) -> El {
    let seen = s.launcher.seen.clone();
    let key = lines.key.clone();
    let keys: Rc<[String]> = lines.keys.as_slice().into();
    let heights: Rc<[f32]> = lines.heights.as_slice().into();
    let estimate = heights.iter().copied().fold(0.0_f32, f32::max).max(1.0);
    let rows = col()
        .key(format!("{key}-lines"))
        .w_full()
        .growth(GrowthSpec::default())
        .virtual_rows(heights.len(), estimate, move |_: &App, i| Cow::Owned(keys[i].clone()), build)
        .virtual_row_heights(move |_: &App, i| heights[i]);
    col()
        .key(key.clone())
        .w_full()
        .min_w(0.0)
        .min_h(0.0)
        .clip_rounded(0.0)
        .scroll(ScrollSpec::default())
        // Rows scrolled under the search bar fade out rather than being cut by a hard line.
        .scroll_edge_fade(20.0)
        .on_scroll_offset(move |at: ScrollPos| seen.set(&key, (at.offset[1], at.viewport[1])))
        .child(col().w_full().pb(lines.cover).child(rows))
}

/// Scrolls `lines`' viewport the least that shows the pick's lines clear of its cover. `fresh`
/// when the viewport may have been rebuilt (the panel opened, a view pushed or popped, the query
/// changed): where it was is then unknown, so the pick is placed as if from the top.
pub fn reveal(s: &App, lines: &Lines, fresh: bool, tx: &mut Tx) {
    let seen = s.launcher.seen.get(&lines.key);
    let height = seen.map(|(_, h)| h).filter(|h| *h > 0.0).unwrap_or(lines.height);
    let at = if fresh { 0.0 } else { seen.map_or(0.0, |(y, _)| y) };
    let top: f32 = lines.heights[..lines.pick.start].iter().sum();
    let bottom = top + lines.heights[lines.pick.clone()].iter().sum::<f32>();
    let room = height - lines.cover;
    let mut y = at;
    if bottom > y + room {
        y = bottom - room;
    }
    if top < y {
        y = top;
    }
    if fresh || y != at {
        s.launcher.seen.set(&lines.key, (y, height));
        tx.scroll_to_y(lines.key.clone(), y);
    }
}
