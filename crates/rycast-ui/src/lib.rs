//! Rycast's design-system foundation: the only place colors, type and launcher metrics are
//! chosen. Features and the shell draw with [`Palette`] (a [`theme`]'s resolved tokens), [`metrics`]
//! and [`widgets`], never with literal colors or sizes. Bottom layer: depends on Rune (and serde to
//! read theme files).

#![forbid(unsafe_code)]

pub mod effects;
pub mod looks;
pub mod lucide;
pub mod motion;
pub mod outline;
pub mod style;
pub mod symbols;
pub mod theme;
pub mod widgets;

pub use style::Style;
pub use theme::{Appearance, Hue, Palette, Theme, Token};

/// Text styles, from the theme showing's `[type]` (see [`style`]).
pub mod type_ {
    use rune::tok::TextStyle;

    use crate::style::{self, TypeToken};

    /// `token`'s text style in the theme showing.
    pub fn of(token: TypeToken) -> TextStyle {
        style::with(|s| s.text(s.types.get(token)))
    }

    pub fn search() -> TextStyle {
        of(TypeToken::Search)
    }
    pub fn row() -> TextStyle {
        of(TypeToken::Row)
    }
    pub fn row_detail() -> TextStyle {
        of(TypeToken::RowDetail)
    }
    pub fn kind() -> TextStyle {
        of(TypeToken::Kind)
    }
    pub fn heading() -> TextStyle {
        of(TypeToken::Heading)
    }
    pub fn hero() -> TextStyle {
        of(TypeToken::Hero)
    }
    pub fn body() -> TextStyle {
        of(TypeToken::Body)
    }
    pub fn label() -> TextStyle {
        of(TypeToken::Label)
    }
    pub fn title() -> TextStyle {
        of(TypeToken::Title)
    }
    pub fn cap() -> TextStyle {
        of(TypeToken::Cap)
    }
    pub fn bar() -> TextStyle {
        of(TypeToken::Bar)
    }
    pub fn button() -> TextStyle {
        of(TypeToken::Button)
    }
    pub fn page_title() -> TextStyle {
        of(TypeToken::PageTitle)
    }
    pub fn section() -> TextStyle {
        of(TypeToken::Section)
    }
    pub fn caption() -> TextStyle {
        of(TypeToken::Caption)
    }
    pub fn group() -> TextStyle {
        of(TypeToken::Group)
    }
    /// Code (a colour's hex) in small monospace, whatever the theme.
    pub fn mono_caption() -> TextStyle {
        rune::tok::type_::MONO_CAPTION.mono()
    }
}

/// Launcher geometry, in points. The panel's size is fixed (it is the window's); the rest
/// comes from the theme showing's `[style]` (see [`style`]).
pub mod metrics {
    use crate::style::with;

    /// The launcher panel's width and its height with no results.
    pub const PANEL: (f32, f32) = (750.0, 64.0);
    /// The launcher panel's height with results showing.
    pub const PANEL_OPEN_H: f32 = 475.0;
    /// The settings window.
    pub const SETTINGS: (f32, f32) = (880.0, 620.0);

    pub fn panel_radius() -> f32 {
        with(|s| s.panel_radius)
    }
    pub fn search_height() -> f32 {
        with(|s| s.search_height)
    }
    pub fn row_height() -> f32 {
        with(|s| s.row_height)
    }
    pub fn row_radius() -> f32 {
        with(|s| s.row_radius)
    }
    /// A section heading over a group of rows.
    pub fn section_height() -> f32 {
        with(|s| s.section_height)
    }
    /// The list's inset from the panel's sides.
    pub fn list_inset() -> f32 {
        with(|s| s.list_inset)
    }
    /// The leading icon's side.
    pub fn icon_size() -> f32 {
        with(|s| s.icon_size)
    }
    /// The floating action bar's height, and its inset from the panel's corner.
    pub fn bar_height() -> f32 {
        with(|s| s.bar_height)
    }
    pub fn bar_inset() -> f32 {
        with(|s| s.bar_inset)
    }
    /// The band at the panel's foot that the action bar floats in: rows scroll under it, fading.
    pub fn foot_height() -> f32 {
        bar_height() + 2.0 * bar_inset()
    }
    /// The body under the search field.
    pub fn body_height() -> f32 {
        PANEL_OPEN_H - search_height()
    }
    /// The calculator card's height.
    pub fn card_height() -> f32 {
        with(|s| s.card_height)
    }
}

/// What the Hyper Key's chord is drawn as: nothing (off), or ✦ in place of ⌃⌥⌘ (or ⌃⌥⇧⌘), as
/// Raycast's "Replace occurrences of ⌃⌥⇧⌘ with ✦". 0 off, 1 ⌃⌥⌘, 2 ⌃⌥⇧⌘. Set by the Hyper Key
/// feature; every keycap below reads it.
static HYPER_GLYPH: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// The glyph that stands for the Hyper Key's chord.
pub const HYPER: &str = "✦";

/// Draw the Hyper Key's chord as [`HYPER`]: `Some(include_shift)` for ⌃⌥⇧⌘ (or ⌃⌥⌘ without
/// Shift), `None` to draw every modifier.
pub fn set_hyper_glyph(chord: Option<bool>) {
    let v = match chord {
        None => 0,
        Some(false) => 1,
        Some(true) => 2,
    };
    HYPER_GLYPH.store(v, std::sync::atomic::Ordering::Relaxed);
}

/// Replaces the Hyper chord's modifier caps (`⌃` `⌥` `⇧` `⌘`) with one [`HYPER`] cap where it
/// is on and every one of them is there; other caps stay (⌃⌥⇧⌘K with ⌃⌥⌘ as Hyper is ✦ ⇧ K).
pub fn collapse_hyper(caps: Vec<String>) -> Vec<String> {
    let chord: &[&str] = match HYPER_GLYPH.load(std::sync::atomic::Ordering::Relaxed) {
        1 => &["⌃", "⌥", "⌘"],
        2 => &["⌃", "⌥", "⇧", "⌘"],
        _ => return caps,
    };
    if !chord.iter().all(|m| caps.iter().any(|c| c == m)) {
        return caps;
    }
    let first = caps.iter().position(|c| chord.contains(&c.as_str())).unwrap_or(0);
    let mut out: Vec<String> = caps.into_iter().filter(|c| !chord.contains(&c.as_str())).collect();
    out.insert(first.min(out.len()), HYPER.to_owned());
    out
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
    let parts = collapse_hyper(parts);
    if mac { parts.join(" ") } else { parts.join("+") }
}
