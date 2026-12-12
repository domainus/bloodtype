//! Accessibility: windows (list, focus, move, resize), the frontmost app's menus, and the
//! selected text. On macOS each needs the Accessibility permission, granted in System Settings;
//! [`Accessibility::trusted`] checks it and can show the OS prompt.

use crate::OsResult;

/// A rectangle in screen points, origin top-left of the main display.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// A window, addressed by its app's process id and its position in that app's window list.
#[derive(Clone, Debug, PartialEq)]
pub struct WindowInfo {
    pub pid: i32,
    pub index: usize,
    pub app: String,
    pub title: String,
    pub frame: Rect,
    pub minimized: bool,
}

/// One pressable menu item, by its title path (`["File", "Export", "PDF…"]`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuItem {
    pub path: Vec<String>,
    pub enabled: bool,
    /// Its key equivalent, if any.
    pub shortcut: Option<MenuShortcut>,
}

/// A menu item's key equivalent: which modifiers it holds and the key it names. The four
/// modifiers are independent facts, so they are flags.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuShortcut {
    pub control: bool,
    pub option: bool,
    pub shift: bool,
    pub command: bool,
    /// The key as its keycap reads (`S`, `⌫`, `F5`).
    pub key: String,
}

impl MenuShortcut {
    /// From the Accessibility attributes `AXMenuItemCmdChar` (`character`) and
    /// `AXMenuItemCmdModifiers` (`modifiers`): bit 0 Shift, 1 Option, 2 Control, and 3 clears
    /// the ⌘ every key equivalent otherwise implies (after
    /// `Tinycast/Features/MenuSearch/Model/MenuSearchShortcut.swift`).
    pub fn from_char(character: &str, modifiers: i64) -> Option<Self> {
        let key = char_key(character)?;
        Self::with(key, modifiers)
    }

    /// From `AXMenuItemCmdGlyph`, which a menu sets instead of a character for a key that types
    /// nothing (⌫, arrows, F-keys). Tinycast reads only the character, which leaves these rows
    /// bare (Raycast shows `⇧⌘⌫`); the codes are Carbon's `kMenu…Glyph` constants.
    pub fn from_glyph(glyph: i64, modifiers: i64) -> Option<Self> {
        let key = match glyph {
            0x02 => "⇥",
            0x03 => "⇤",
            0x04 => "⌤",
            0x09 => "␣",
            0x0A => "⌦",
            0x0B | 0x0D => "↩",
            0x17 => "⌫",
            0x1B => "⎋",
            0x1C => "⌧",
            0x62 => "⇞",
            0x63 => "⇪",
            0x64 => "←",
            0x65 => "→",
            0x66 => "↖",
            0x68 => "↑",
            0x69 => "↘",
            0x6A => "↓",
            0x6B => "⇟",
            0x6F..=0x7A => return Self::with(format!("F{}", glyph - 0x6E), modifiers),
            0x87..=0x89 => return Self::with(format!("F{}", glyph - 0x87 + 13), modifiers),
            _ => return None,
        };
        Self::with(key.to_owned(), modifiers)
    }

    fn with(key: String, modifiers: i64) -> Option<Self> {
        // Unknown bits mean an attribute we can't read right: show nothing rather than a lie.
        if modifiers & !0b1111 != 0 {
            return None;
        }
        Some(Self { shift: modifiers & 0b1 != 0, option: modifiers & 0b10 != 0, control: modifiers & 0b100 != 0, command: modifiers & 0b1000 == 0, key })
    }

    /// One keycap per key, modifiers in the order macOS menus draw them (`⌃⌥⇧⌘`).
    pub fn keycaps(&self) -> Vec<String> {
        let mods = [(self.control, "⌃"), (self.option, "⌥"), (self.shift, "⇧"), (self.command, "⌘")];
        mods.into_iter().filter(|(on, _)| *on).map(|(_, cap)| cap.to_owned()).chain([self.key.clone()]).collect()
    }
}

/// A key equivalent's character as its keycap: control characters and the private-use codes
/// AppKit gives non-typing keys are named, as no font draws them (Tinycast's table).
fn char_key(character: &str) -> Option<String> {
    let mut chars = character.chars();
    let (Some(c), None) = (chars.next(), chars.next()) else {
        return (!character.trim().is_empty()).then(|| character.to_uppercase());
    };
    let named = match c as u32 {
        0x03 => "⌤",
        0x08 | 0x7F => "⌫",
        0x09 => "⇥",
        0x0D => "↩",
        0x19 => "⇤",
        0x1B => "⎋",
        0x20 => "␣",
        0xF700 => "↑",
        0xF701 => "↓",
        0xF702 => "←",
        0xF703 => "→",
        0xF728 => "⌦",
        0xF729 => "↖",
        0xF72B => "↘",
        0xF72C => "⇞",
        0xF72D => "⇟",
        0xF739 => "⌧",
        n @ 0xF704..=0xF726 => return Some(format!("F{}", n - 0xF704 + 1)),
        _ if c.is_whitespace() || c.is_control() => return None,
        _ => return Some(c.to_uppercase().collect()),
    };
    Some(named.to_owned())
}

pub trait Accessibility: Send + Sync {
    /// Whether Rycast may use accessibility; with `prompt`, asks the OS to show its prompt.
    fn trusted(&self, prompt: bool) -> bool;
    /// Every window of the app `pid`, or of every regular app when `pid` is `None`.
    fn windows(&self, pid: Option<i32>) -> OsResult<Vec<WindowInfo>>;
    fn focus(&self, pid: i32, index: usize) -> OsResult<()>;
    fn set_frame(&self, pid: i32, index: usize, frame: Rect) -> OsResult<()>;
    /// The usable area of each display (menu bar and dock left out where the OS says so).
    fn screens(&self) -> OsResult<Vec<Rect>>;
    /// Every item in the menu bar of the app `pid` but the Apple menu's, in menu order.
    fn menus(&self, pid: i32) -> OsResult<Vec<MenuItem>>;
    /// Brings the app `pid` forward and presses its menu item at `path` (as [`Self::menus`]
    /// gave it).
    fn press_menu(&self, pid: i32, path: &[String]) -> OsResult<()>;
    /// The selected text in the focused field of the frontmost app.
    fn selected_text(&self) -> OsResult<String>;
}
