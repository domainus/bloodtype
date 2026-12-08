//! [`CommandRegistry`]: the launcher's built-in commands. Plugin commands come from
//! `rycast-plugin-runtime` and are merged with these by the desktop shell.

use rune::Tx;

/// What a command does when it is picked.
pub type RunFn<S> = fn(&mut S, &mut Tx);

/// One built-in launcher command.
pub struct CommandEntry<S> {
    /// Unique id, `<feature>.<name>`.
    pub id: &'static str,
    /// What the launcher lists.
    pub title: &'static str,
    /// Extra words the search field matches (aliases, keywords).
    pub keywords: &'static [&'static str],
    /// A short glyph the row draws as its icon.
    pub glyph: &'static str,
    pub run: RunFn<S>,
}

impl<S> CommandEntry<S> {
    pub fn new(id: &'static str, title: &'static str, run: RunFn<S>) -> Self {
        Self { id, title, keywords: &[], glyph: "›", run }
    }

    pub fn keywords(mut self, keywords: &'static [&'static str]) -> Self {
        self.keywords = keywords;
        self
    }

    pub fn glyph(mut self, glyph: &'static str) -> Self {
        self.glyph = glyph;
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
