//! The key monitor behind text expansion, and the [`Expander`] that matches keywords.
//!
//! The monitor turns the user's typing into [`Stroke`]s on a thread of its own; the expander
//! keeps the last few typed characters and says when one of the registered keywords was just
//! completed. Plugins register keywords (`AddTextTrigger`) and get told which fired; they never
//! see a keystroke.

use crate::OsResult;

/// One keystroke, as far as expansion cares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stroke {
    /// A printable character was typed.
    Char(char),
    Backspace,
    /// Anything that moves the caret or changes focus (arrows, Return, a click, a shortcut):
    /// what was typed before no longer sits before the caret.
    Break,
}

/// Stops the monitor when dropped.
pub trait MonitorHandle: Send {}

/// A platform's global key monitor.
pub trait KeyMonitor: Send + Sync {
    /// Starts reporting strokes to `sink` from a thread of the monitor's own. Needs the OS's
    /// input-monitoring permission (macOS: Accessibility).
    fn start(&self, sink: Box<dyn FnMut(Stroke) + Send>) -> OsResult<Box<dyn MonitorHandle>>;
}

/// The longest keyword the expander matches; longer ones are refused at registration.
pub const MAX_KEYWORD: usize = 64;

/// Which keyword was just completed, and how many characters to delete before inserting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fired {
    pub index: usize,
    pub chars: usize,
}

/// Matches registered keywords against what was typed.
#[derive(Default)]
pub struct Expander {
    keywords: Vec<String>,
    typed: String,
}

impl Expander {
    pub fn new() -> Self {
        Self::default()
    }

    /// Replaces every keyword. Empty or over-long ones never match.
    pub fn set_keywords(&mut self, keywords: Vec<String>) {
        self.keywords = keywords;
        self.typed.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.keywords.is_empty()
    }

    /// Feeds one stroke; returns the keyword it completed, if any (the longest wins).
    pub fn feed(&mut self, stroke: Stroke) -> Option<Fired> {
        match stroke {
            Stroke::Break => {
                self.typed.clear();
                None
            }
            Stroke::Backspace => {
                self.typed.pop();
                None
            }
            Stroke::Char(c) => {
                self.typed.push(c);
                let excess = self.typed.chars().count().saturating_sub(MAX_KEYWORD);
                if excess > 0 {
                    let cut = self.typed.char_indices().nth(excess).map_or(0, |(i, _)| i);
                    self.typed.drain(..cut);
                }
                let fired = self
                    .keywords
                    .iter()
                    .enumerate()
                    .filter(|(_, k)| !k.is_empty() && k.chars().count() <= MAX_KEYWORD && self.typed.ends_with(k.as_str()))
                    .max_by_key(|(_, k)| k.len())
                    .map(|(index, k)| Fired { index, chars: k.chars().count() });
                if fired.is_some() {
                    self.typed.clear();
                }
                fired
            }
        }
    }
}
