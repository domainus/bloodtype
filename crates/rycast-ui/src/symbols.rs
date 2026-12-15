//! Rycast's own line symbols for the host's built-in actions (the ⌘K panel), drawn in the
//! text's ink at 1.5 pt on a 16 pt grid, so they sit with macOS's SF Symbols without copying
//! them. Plugins bring their own pictures; these are only for what Rycast itself offers.

use rune::{Color, El};

/// A built-in action's symbol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Symbol {
    /// Open, run (an arrow out of a box).
    Open,
    /// Show in Finder.
    Folder,
    Copy,
    Paste,
    /// Open With… (a grid of apps).
    Apps,
    /// Move to Trash, delete.
    Trash,
    /// Quick Look (an eye).
    Eye,
    /// Set Alias… (a tag).
    Tag,
    /// Set Hotkey… (the ⌘ key).
    Command,
    /// Reset Ranking (an arrow turning back).
    Reset,
    /// Pick Date (a calendar).
    Calendar,
    /// Add to Favorites (a star).
    Star,
    /// Remove from Favorites (a star struck through).
    Unstar,
    /// Move Up in Favorites.
    Up,
    /// Move Down in Favorites.
    Down,
    /// Disable Plugin (a circle struck through).
    Disable,
}

macro_rules! icons {
    ($($id:ident $name:literal $body:literal;)*) => {$(
        static $id: rune::Icon = rune::Icon { name: $name, view: 16.0, body: concat!(r#"<g stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" fill="none">"#, $body, "</g>") };
    )*};
}

icons! {
    OPEN "rycast-sym-open" r#"<path d="M9.5 2.75H13.25V6.5M13.25 2.75L7.5 8.5"/><path d="M11.75 9.5V12.25C11.75 12.8 11.3 13.25 10.75 13.25H3.75C3.2 13.25 2.75 12.8 2.75 12.25V5.25C2.75 4.7 3.2 4.25 3.75 4.25H6.5"/>"#;
    FOLDER "rycast-sym-folder" r#"<path d="M2.25 4.5C2.25 3.95 2.7 3.5 3.25 3.5H6.2L7.6 5H12.75C13.3 5 13.75 5.45 13.75 6V11.75C13.75 12.3 13.3 12.75 12.75 12.75H3.25C2.7 12.75 2.25 12.3 2.25 11.75Z"/>"#;
    COPY "rycast-sym-copy" r#"<rect x="5.5" y="5.5" width="8" height="8" rx="1.5"/><path d="M10.5 3.25V3.5C10.5 2.95 10.05 2.5 9.5 2.5H4C3.2 2.5 2.5 3.2 2.5 4V9.5C2.5 10.05 2.95 10.5 3.5 10.5"/>"#;
    PASTE "rycast-sym-paste" r#"<path d="M5.5 3H4.25C3.7 3 3.25 3.45 3.25 4V13C3.25 13.55 3.7 14 4.25 14H11.75C12.3 14 12.75 13.55 12.75 13V4C12.75 3.45 12.3 3 11.75 3H10.5"/><rect x="5.5" y="2" width="5" height="2.5" rx="0.75"/>"#;
    APPS "rycast-sym-apps" r#"<rect x="2.5" y="2.5" width="4.25" height="4.25" rx="1.2"/><rect x="9.25" y="2.5" width="4.25" height="4.25" rx="1.2"/><rect x="2.5" y="9.25" width="4.25" height="4.25" rx="1.2"/><rect x="9.25" y="9.25" width="4.25" height="4.25" rx="1.2"/>"#;
    TRASH "rycast-sym-trash" r#"<path d="M2.75 4.25H13.25M6.25 4.25V2.75H9.75V4.25M4.25 4.25L4.9 12.6C4.95 13.15 5.4 13.5 5.9 13.5H10.1C10.6 13.5 11.05 13.15 11.1 12.6L11.75 4.25"/>"#;
    EYE "rycast-sym-eye" r#"<path d="M1.75 8C3.1 5.3 5.4 3.75 8 3.75C10.6 3.75 12.9 5.3 14.25 8C12.9 10.7 10.6 12.25 8 12.25C5.4 12.25 3.1 10.7 1.75 8Z"/><circle cx="8" cy="8" r="2"/>"#;
    TAG "rycast-sym-tag" r#"<path d="M2.5 3.5V7.4C2.5 7.65 2.6 7.9 2.8 8.1L8.4 13.7C8.8 14.1 9.4 14.1 9.8 13.7L13.7 9.8C14.1 9.4 14.1 8.8 13.7 8.4L8.1 2.8C7.9 2.6 7.65 2.5 7.4 2.5H3.5C2.95 2.5 2.5 2.95 2.5 3.5Z"/><circle cx="5.5" cy="5.5" r="0.9" fill="currentColor" stroke="none"/>"#;
    COMMAND "rycast-sym-command" r#"<path d="M6 6V4.5A1.75 1.75 0 1 0 4.25 6.25H11.75A1.75 1.75 0 1 0 10 4.5V11.5A1.75 1.75 0 1 0 11.75 9.75H4.25A1.75 1.75 0 1 0 6 11.5Z"/>"#;
    RESET "rycast-sym-reset" r#"<path d="M3 3.5V6.5H6"/><path d="M3.4 6.4A5 5 0 1 1 3.25 9.5"/>"#;
    STAR "rycast-sym-star" r#"<path d="M8.00 2.40 L9.59 6.22 L13.71 6.55 L10.57 9.23 L11.53 13.25 L8.00 11.10 L4.47 13.25 L5.43 9.23 L2.29 6.55 L6.41 6.22Z"/>"#;
    UNSTAR "rycast-sym-unstar" r#"<path d="M8.00 2.40 L9.59 6.22 L13.71 6.55 L10.57 9.23 L11.53 13.25 L8.00 11.10 L4.47 13.25 L5.43 9.23 L2.29 6.55 L6.41 6.22Z"/><path d="M2.5 2.5L13.5 13.5"/>"#;
    UP "rycast-sym-up" r#"<path d="M8 13.25V2.75M3.75 7L8 2.75L12.25 7"/>"#;
    DOWN "rycast-sym-down" r#"<path d="M8 2.75V13.25M3.75 9L8 13.25L12.25 9"/>"#;
    DISABLE "rycast-sym-disable" r#"<circle cx="8" cy="8" r="5.5"/><path d="M4.1 11.9L11.9 4.1"/>"#;
    CALENDAR "rycast-sym-calendar" r#"<rect x="2.5" y="3.5" width="11" height="10" rx="1.5"/><path d="M2.5 6.75H13.5M5.5 2.25V4.5M10.5 2.25V4.5"/>"#;
}

/// `symbol` drawn `size` points square in `ink`.
pub fn draw(symbol: Symbol, size: f32, ink: Color) -> El {
    let icon = match symbol {
        Symbol::Open => &OPEN,
        Symbol::Folder => &FOLDER,
        Symbol::Copy => &COPY,
        Symbol::Paste => &PASTE,
        Symbol::Apps => &APPS,
        Symbol::Trash => &TRASH,
        Symbol::Eye => &EYE,
        Symbol::Tag => &TAG,
        Symbol::Command => &COMMAND,
        Symbol::Reset => &RESET,
        Symbol::Calendar => &CALENDAR,
        Symbol::Star => &STAR,
        Symbol::Unstar => &UNSTAR,
        Symbol::Up => &UP,
        Symbol::Down => &DOWN,
        Symbol::Disable => &DISABLE,
    };
    rune::icon(icon, size).color(ink)
}
