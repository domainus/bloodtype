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
    /// Its key equivalent as the menu shows it (`⌘⇧S`), if any.
    pub shortcut: Option<String>,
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
    /// Every item in the menu bar of the app `pid`.
    fn menus(&self, pid: i32) -> OsResult<Vec<MenuItem>>;
    fn press_menu(&self, pid: i32, path: &[String]) -> OsResult<()>;
    /// The selected text in the focused field of the frontmost app.
    fn selected_text(&self) -> OsResult<String>;
}
