//! Rycast's design-system foundation: the only place colors, type and launcher metrics are
//! chosen. Features and the shell draw with [`Palette`] (a [`theme`]'s resolved tokens), [`metrics`]
//! and [`widgets`], never with literal colors or sizes. Bottom layer: depends on Rune (and serde to
//! read theme files).

#![forbid(unsafe_code)]

pub mod motion;
pub mod symbols;
pub mod theme;
pub mod widgets;

pub use theme::{Appearance, Hue, Palette, Theme, Token};

/// Type styles: Rune's, and the launcher's larger ones (after Raycast's root search).
pub mod type_ {
    pub use rune::tok::type_::*;
    use rune::tok::TextStyle;

    /// The search field's text and placeholder.
    pub const SEARCH: TextStyle = TextStyle::new(19.0, 400.0).lh(26.0);
    /// A result row's title: regular, as Raycast's are (500 drew noticeably heavier than
    /// Raycast's SF titles).
    pub const ROW: TextStyle = TextStyle::new(14.0, 400.0);
    /// A result row's subtitle and kind.
    pub const ROW_DETAIL: TextStyle = TextStyle::new(14.0, 400.0);
    /// A section's heading over rows.
    pub const HEADING: TextStyle = TextStyle::new(12.5, 450.0);
    /// The calculator card's question and answer: large but not heavy (macOS draws heavier
    /// than headless snaps).
    pub const HERO: TextStyle = TextStyle::new(28.0, 500.0);
    /// Keycaps and pill captions.
    pub const CAP: TextStyle = TextStyle::new(12.0, 450.0);
    /// The action bar's labels.
    pub const BAR: TextStyle = TextStyle::new(12.5, 450.0);
}

/// Launcher geometry, in points.
pub mod metrics {
    /// The launcher panel's width and its height with no results.
    pub const PANEL: (f32, f32) = (750.0, 64.0);
    /// The launcher panel's height with results showing.
    pub const PANEL_OPEN_H: f32 = 475.0;
    pub const PANEL_RADIUS: f32 = 16.0;
    pub const SEARCH_H: f32 = 58.0;
    pub const ROW_H: f32 = 38.0;
    pub const ROW_RADIUS: f32 = 8.0;
    /// A section heading over a group of rows.
    pub const SECTION_H: f32 = 28.0;
    /// The list's inset from the panel's sides.
    pub const LIST_INSET: f32 = 8.0;
    /// The leading icon's side.
    pub const ICON: f32 = 22.0;
    /// The floating action bar's height, and its inset from the panel's corner.
    pub const BAR_H: f32 = 34.0;
    pub const BAR_INSET: f32 = 10.0;
    /// The band at the panel's foot that the action bar floats in: rows scroll under it, fading.
    pub const FOOT_H: f32 = BAR_H + 2.0 * BAR_INSET;
    /// The body under the search field.
    pub const BODY_H: f32 = PANEL_OPEN_H - SEARCH_H;
    /// The calculator card's height.
    pub const CARD_H: f32 = 124.0;
    /// The settings window.
    pub const SETTINGS: (f32, f32) = (880.0, 620.0);
}

/// A chord as keycaps for display: `alt+space` → `⌥ Space` on macOS, `Alt+Space` elsewhere.
pub fn keycaps(chord: &str) -> String {
    let mac = cfg!(target_os = "macos");
    let parts: Vec<String> = chord
        .split('+')
        .map(|p| {
            let p = p.trim();
            match (p, mac) {
                ("cmd" | "super" | "command", true) => "⌘".into(),
                ("cmd" | "super" | "command", false) => "Super".into(),
                ("alt" | "option", true) => "⌥".into(),
                ("ctrl" | "control", true) => "⌃".into(),
                ("shift", true) => "⇧".into(),
                ("space", _) => "Space".into(),
                // Physical key names (Rune's accelerator syntax) as the US keycap they print.
                ("minus", _) => "-".into(),
                ("equal" | "plus", _) => "=".into(),
                ("comma", _) => ",".into(),
                ("period", _) => ".".into(),
                ("slash", _) => "/".into(),
                ("backslash", _) => "\\".into(),
                ("semicolon", _) => ";".into(),
                ("quote", _) => "'".into(),
                ("backquote", _) => "`".into(),
                ("bracketleft", _) => "[".into(),
                ("bracketright", _) => "]".into(),
                // Arrows and Return print as glyphs on every keyboard; ↵ is the glyph the action
                // bar and every other hint already draw for Return.
                ("up", _) => "↑".into(),
                ("down", _) => "↓".into(),
                ("left", _) => "←".into(),
                ("right", _) => "→".into(),
                ("enter" | "return", _) => "↵".into(),
                ("escape", _) => "Esc".into(),
                (k, _) if k.chars().count() == 1 => k.to_uppercase(),
                (k, _) => {
                    let mut c = k.chars();
                    c.next().map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
                }
            }
        })
        .collect();
    if mac { parts.join(" ") } else { parts.join("+") }
}
