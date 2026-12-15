//! The symbols for the host's built-in actions (the ⌘K panel): [Lucide](crate::lucide) icons,
//! drawn in the text's ink, the same set built-in commands and plugins use.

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

/// `symbol` drawn `size` points square in `ink`.
pub fn draw(symbol: Symbol, size: f32, ink: Color) -> El {
    let name = match symbol {
        Symbol::Open => "square-arrow-out-up-right",
        Symbol::Folder => "folder",
        Symbol::Copy => "copy",
        Symbol::Paste => "clipboard-paste",
        Symbol::Apps => "layout-grid",
        Symbol::Trash => "trash-2",
        Symbol::Eye => "eye",
        Symbol::Tag => "tag",
        Symbol::Command => "command",
        Symbol::Reset => "rotate-ccw",
        Symbol::Calendar => "calendar",
        Symbol::Star => "star",
        Symbol::Unstar => "star-off",
        Symbol::Up => "arrow-up",
        Symbol::Down => "arrow-down",
        Symbol::Disable => "ban",
    };
    crate::lucide::draw(name, size, ink).unwrap_or_else(|| rune::el().size(size, size))
}
