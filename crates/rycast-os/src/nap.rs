//! Keeps macOS's App Nap off Rycast, so a hotkey answers in milliseconds while the launcher is
//! hidden.
//!
//! A hidden agent app (`LSUIElement`, no window on screen) is exactly what App Nap throttles:
//! its timers are coalesced by seconds and its threads drop in priority. A hotkey run plugin
//! command crosses threads several times (each service call goes to a worker and its answer
//! comes back to the UI thread), and under App Nap each crossing could wait out a throttled
//! wake, so Window Management's halves landed a second or more late, or only once another press
//! woke the app. A user-initiated activity that still allows idle system sleep turns App Nap off
//! for the process and nothing else (Apple's "Prioritize Work at the App Level" in the Energy
//! Efficiency Guide for Mac Apps). Tinycast never meets this: it moves the window on the main
//! thread inside the hotkey's own event (`Tinycast/Features/WindowManagement/UI/WindowCommandCoordinator.swift`).

/// Turns App Nap off for the rest of the process's life. Call it once at startup; on other
/// platforms it does nothing.
pub fn stay_responsive() {
    #[cfg(target_os = "macos")]
    {
        use objc2_foundation::{NSActivityOptions, NSProcessInfo, ns_string};
        let activity = NSProcessInfo::processInfo().beginActivityWithOptions_reason(
            NSActivityOptions::UserInitiatedAllowingIdleSystemSleep,
            ns_string!("Rycast answers global hotkeys"),
        );
        // Never ended: the activity lasts as long as Rycast runs.
        std::mem::forget(activity);
    }
}
