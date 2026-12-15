//! Where the mouse pointer is on the desktop, for a drag that moves its own window: the window's
//! events can't say, since the pointer stays put inside a window that follows it.
//!
//! The point is in the space `rune::Display::native_bounds` uses: global points from the top-left
//! of the main display on macOS (`CGEventGetLocation`). It's one cheap call, safe on the UI thread.

/// The pointer now, or `None` where this isn't built (Linux: a drag reads its window's events).
pub fn location() -> Option<(f64, f64)> {
    platform()
}

#[cfg(target_os = "macos")]
fn platform() -> Option<(f64, f64)> {
    crate::macos::pointer_location()
}

#[cfg(not(target_os = "macos"))]
fn platform() -> Option<(f64, f64)> {
    None
}
