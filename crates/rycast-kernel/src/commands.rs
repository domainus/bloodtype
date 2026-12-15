//! [`CommandRegistry`]: the launcher's built-in commands. Plugin commands come from
//! `rycast-plugin-runtime` and are merged with these by the desktop shell.

use rune::Tx;

/// What a command does when it is picked.
pub type RunFn<S> = fn(&mut S, &mut Tx);

/// What the launcher does once a command picked from it has run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum After {
    /// It closes: the command's work happens elsewhere (another app, another window).
    #[default]
    Close,
    /// It stays open: the command shows its own view in the panel (Open Camera).
    Stay,
}

/// One built-in launcher command.
pub struct CommandEntry<S> {
    /// Unique id, `<feature>.<name>`.
    pub id: &'static str,
    /// What the launcher lists.
    pub title: &'static str,
    /// Extra words the search field matches (aliases, keywords).
    pub keywords: &'static [&'static str],
    /// The Lucide icon (by name, `camera`) the row draws.
    pub symbol: &'static str,
    pub run: RunFn<S>,
    pub after: After,
}

impl<S> CommandEntry<S> {
    pub fn new(id: &'static str, title: &'static str, run: RunFn<S>) -> Self {
        Self { id, title, keywords: &[], symbol: "command", run, after: After::Close }
    }

    pub fn keywords(mut self, keywords: &'static [&'static str]) -> Self {
        self.keywords = keywords;
        self
    }

    pub fn symbol(mut self, symbol: &'static str) -> Self {
        self.symbol = symbol;
        self
    }

    /// Keeps the launcher open after it runs: the command shows a view of its own there.
    pub fn stays_open(mut self) -> Self {
        self.after = After::Stay;
        self
    }
}

/// Every built-in command, in registration order.
pub struct CommandRegistry<S> {
    entries: Vec<CommandEntry<S>>,
}

impl<S> Default for CommandRegistry<S> {
    fn default() -> Self {
        Self { entries: Vec::new() }
    }
}

impl<S> CommandRegistry<S> {
    pub fn new() -> Self {
        Self::default()
    }

    pub(crate) fn add(&mut self, entry: CommandEntry<S>) {
        self.entries.push(entry);
    }

    pub(crate) fn validate(&self) {
        for (i, e) in self.entries.iter().enumerate() {
            assert!(
                !self.entries[..i].iter().any(|o| o.id == e.id),
                "rycast-kernel: command `{}` registered twice",
                e.id
            );
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = &CommandEntry<S>> {
        self.entries.iter()
    }

    pub fn get(&self, id: &str) -> Option<&CommandEntry<S>> {
        self.entries.iter().find(|e| e.id == id)
    }
}
