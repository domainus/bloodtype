//! Synthetic input into the frontmost app: paste, and delete what was just typed (for text
//! expansion).

use crate::OsResult;

pub trait Input: Send + Sync {
    /// Presses the platform's paste chord (⌘V, Ctrl+V) in the frontmost app.
    fn paste(&self) -> OsResult<()>;
    /// Presses Backspace `count` times.
    fn backspace(&self, count: usize) -> OsResult<()>;
    /// Presses the Left arrow `count` times: puts the caret back inside pasted text (a
    /// snippet's `{cursor}`).
    fn left(&self, count: usize) -> OsResult<()>;
    /// The frontmost app's process id and name, recorded when the launcher opens so commands act
    /// on the app the user came from.
    fn frontmost(&self) -> Option<(i32, String)>;
    /// Brings the app with this process id forward.
    fn activate(&self, pid: i32) -> OsResult<()>;
    /// Asks the app to quit, or kills it.
    fn quit(&self, pid: i32, how: Quit) -> OsResult<()>;
    /// Running apps with a user interface: (pid, name, bundle path if known).
    fn running(&self) -> Vec<(i32, String, Option<std::path::PathBuf>)>;
}

/// How to end an app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quit {
    /// Ask it to quit: it may save, prompt or refuse (`terminate`, `SIGTERM`).
    Ask,
    /// Kill it (`forceTerminate`, `SIGKILL`).
    Force,
}
