//! Synthetic input into the frontmost app: paste, and delete what was just typed (for text
//! expansion).

use crate::OsResult;

pub trait Input: Send + Sync {
    /// Presses the platform's paste chord (⌘V, Ctrl+V) in the frontmost app.
    fn paste(&self) -> OsResult<()>;
    /// Presses Backspace `count` times.
    fn backspace(&self, count: usize) -> OsResult<()>;
    /// The frontmost app's process id and name, recorded when the launcher opens so commands act
    /// on the app the user came from.
    fn frontmost(&self) -> Option<(i32, String)>;
    /// Brings the app with this process id forward.
    fn activate(&self, pid: i32) -> OsResult<()>;
    /// Asks the app to quit (`force`: kill it).
    fn quit(&self, pid: i32, force: bool) -> OsResult<()>;
    /// Running apps with a user interface: (pid, name, bundle path if known).
    fn running(&self) -> Vec<(i32, String, Option<std::path::PathBuf>)>;
}
