//! Rycast's design-system foundation: the only place colors, type and launcher metrics are
//! chosen. Features and the shell draw with [`Palette`] (a [`theme`]'s resolved tokens), [`metrics`]
//! and [`widgets`], never with literal colors or sizes. Bottom layer: depends on Rune (and serde to
//! read theme files).

#![forbid(unsafe_code)]

pub mod look;
pub mod motion;
pub mod symbols;
pub mod theme;
pub mod widgets;

pub use theme::{Appearance, Hue, Palette, Theme, Token};

/// Type styles (SCRATCH: functions of the look, see [`look`]).
#[allow(non_snake_case)]
pub mod type_ {
    use rune::tok::TextStyle;
    use crate::look::k;
    pub fn SEARCH() -> TextStyle { k().search }
    pub fn ROW() -> TextStyle { k().row }
    pub fn ROW_DETAIL() -> TextStyle { k().row_detail }
    pub fn HEADING() -> TextStyle { k().heading }
    pub fn HERO() -> TextStyle { k().hero }
    pub fn CAP() -> TextStyle { k().cap }
    pub fn BAR() -> TextStyle { k().bar }
    pub fn BODY() -> TextStyle { k().body }
    pub fn LABEL() -> TextStyle { k().label }
    pub fn TITLE() -> TextStyle { k().title }
    pub fn KIND() -> TextStyle { k().kind }
    pub fn MONO_CAPTION() -> TextStyle { TextStyle::new(12.0, 500.0) }
}

/// Launcher geometry, in points (SCRATCH: functions of the look).
#[allow(non_snake_case)]
pub mod metrics {
    use crate::look::k;
    pub fn PANEL() -> (f32, f32) { k().panel }
    pub fn PANEL_OPEN_H() -> f32 { k().panel_open_h }
    pub fn PANEL_RADIUS() -> f32 { k().panel_r }
    pub fn SEARCH_H() -> f32 { k().search_h }
    pub fn ROW_H() -> f32 { k().row_h }
    pub fn ROW_RADIUS() -> f32 { k().row_r }
    pub fn SECTION_H() -> f32 { k().section_h }
    pub fn LIST_INSET() -> f32 { k().list_inset }
    pub fn ICON() -> f32 { k().icon.max(1.0) }
    pub fn BAR_H() -> f32 { k().bar_h }
    pub fn BAR_INSET() -> f32 { k().bar_inset }
    pub fn FOOT_H() -> f32 { BAR_H() + 2.0 * BAR_INSET() }
    pub fn BODY_H() -> f32 { PANEL_OPEN_H() - SEARCH_H() }
    pub fn CARD_H() -> f32 { k().card_h }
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
