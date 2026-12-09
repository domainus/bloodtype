//! Rycast's design-system foundation: the only place colors, type and launcher metrics are
//! chosen. Features and the shell draw with [`Palette`], [`metrics`] and [`widgets`], never with
//! literal colors or sizes. Bottom layer: depends on Rune alone.

#![forbid(unsafe_code)]

pub mod widgets;

use rune::Color;
use rune::tok;

pub use rune::tok::type_;

/// Light or dark appearance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Appearance {
    Light,
    Dark,
}

/// Semantic colors, named for what they are for. Plugin `ui.*` tokens map onto these
/// (`crates/rycast-plugin-spec/contract.json`).
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub appearance: Appearance,
    pub panel: Color,
    pub panel_border: Color,
    pub text_strong: Color,
    pub text_weak: Color,
    pub separator: Color,
    pub row_selected: Color,
    pub text_on_selected: Color,
    /// The quiet fill behind glyph icons, keycaps and secondary buttons.
    pub tile: Color,
    /// Errors and refusals.
    pub danger: Color,
}

impl Palette {
    pub fn new(appearance: Appearance) -> Self {
        // Rune's tokens take the appearance as a flag.
        let dark = appearance == Appearance::Dark;
        let t = tok::theme(dark);
        Self {
            appearance,
            panel: t.card,
            panel_border: t.card_border,
            text_strong: t.text,
            text_weak: t.text_secondary,
            separator: t.separator,
            row_selected: tok::accent(0, dark).alpha(0.85),
            text_on_selected: Color::WHITE,
            tile: t.text_secondary.alpha(0.16),
            danger: tok::accent(2, dark),
        }
    }
}

/// The colours plugins name (the contract's `ColorName`, less the text colours).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hue {
    Red,
    Orange,
    Yellow,
    Green,
    Blue,
    Purple,
    Magenta,
}

impl Palette {
    /// A named colour in this appearance: the same lightness and chroma for every hue, a little
    /// lighter on dark panels.
    pub fn hue(&self, hue: Hue) -> Color {
        let l = if self.appearance == Appearance::Dark { 0.72 } else { 0.62 };
        let (dl, c, h) = match hue {
            Hue::Red => (-0.04, 0.19, 25.0),
            Hue::Orange => (0.02, 0.17, 55.0),
            Hue::Yellow => (0.12, 0.16, 90.0),
            Hue::Green => (0.0, 0.16, 150.0),
            Hue::Blue => (-0.02, 0.16, 255.0),
            Hue::Purple => (-0.02, 0.18, 300.0),
            Hue::Magenta => (-0.02, 0.2, 345.0),
        };
        rune::oklch(l + dl, c, h)
    }
}

/// Launcher geometry, in points.
pub mod metrics {
    /// The launcher panel's width and its height with no results.
    pub const PANEL: (f32, f32) = (680.0, 64.0);
    /// The launcher panel's height with results showing.
    pub const PANEL_OPEN_H: f32 = 470.0;
    pub const PANEL_RADIUS: f32 = 14.0;
    pub const SEARCH_H: f32 = 56.0;
    pub const ROW_H: f32 = 40.0;
    pub const ROW_RADIUS: f32 = 8.0;
    /// A section heading over a group of rows.
    pub const SECTION_H: f32 = 26.0;
    /// The most rows the results list draws at once.
    pub const MAX_ROWS: usize = 8;
    /// The leading icon's side.
    pub const ICON: f32 = 22.0;
    /// The bar along the panel's foot.
    pub const FOOTER_H: f32 = 38.0;
    /// The settings window.
    pub const SETTINGS: (f32, f32) = (780.0, 540.0);
}
