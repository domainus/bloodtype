//! [`HotkeyRegistry`]: chords bound to action ids. Many bindings, one dispatcher: the
//! launcher's summon is only the first entry.
//!
//! Two scopes. **Global** chords fire from any app (the OS registers them). **Window** chords
//! ([`WindowKey`]) fire only while a Rycast window has the keyboard, so they can use keys
//! that mean something everywhere, such as ⌘, for the app's settings (as in every macOS app,
//! and Raycast's launcher): binding those globally would take them from every other app.
//!
//! An action id is anything the shell knows how to run: `launcher.summon`, a built-in command
//! (`cmd:shell.quit`), an app (`app:com.apple.Safari`), a plugin command
//! (`plugin:snippets.search`). Features register **defaults**; the user's **overrides** (from the
//! shortcut editor, persisted by the shell) win over them, and can bind actions that have no
//! default at all. A plugin may *suggest* a chord for its command; a suggestion is never bound
//! until the user accepts it, so plugins can't fight over keys.
//!
//! The registry is data only: the shell registers the resulting [`HotkeyRegistry::bindings`] with
//! the OS (Rune's `AppHandle::register_shortcut`) and re-registers after every change.

use std::collections::BTreeMap;

/// A chord a feature binds out of the box.
#[derive(Clone, Debug)]
pub struct HotkeyDefault {
    pub action: &'static str,
    /// What the shortcut editor lists.
    pub title: &'static str,
    /// Rune accelerator syntax (`alt+space`, `cmd+shift+v`).
    pub chord: &'static str,
}

/// A chord that runs an action while a Rycast window has the keyboard (never registered with
/// the OS). Fixed by the feature for now; the shortcut editor lists only global chords.
#[derive(Clone, Debug)]
pub struct WindowKey {
    pub action: &'static str,
    /// Rune chord syntax, where `mod` is ⌘ on macOS and Ctrl elsewhere (`mod+comma`).
    pub chord: &'static str,
}

/// Why a chord can't be bound.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HotkeyError {
    /// Another action already uses it.
    Conflict { chord: String, action: String },
}

impl std::fmt::Display for HotkeyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HotkeyError::Conflict { chord, action } => write!(f, "{chord} is already bound to {action}"),
        }
    }
}

/// Every default, and the user's overrides on top.
#[derive(Clone, Debug, Default)]
pub struct HotkeyRegistry {
    defaults: Vec<HotkeyDefault>,
    /// action id → chord, or `None` where the user cleared a default.
    overrides: BTreeMap<String, Option<String>>,
    window: Vec<WindowKey>,
}

/// Normalizes a chord for comparison: lowercase, `+`-separated, modifiers sorted.
pub fn normalize(chord: &str) -> String {
    let mut parts: Vec<String> = chord.split('+').map(|p| p.trim().to_lowercase()).filter(|p| !p.is_empty()).collect();
    let key = parts.pop().unwrap_or_default();
    let canon = |m: &str| -> String {
        match m {
            "command" | "super" | "meta" | "⌘" => "cmd".into(),
            "option" | "opt" | "⌥" => "alt".into(),
            "control" | "⌃" => "ctrl".into(),
            "⇧" => "shift".into(),
            other => other.into(),
        }
    };
    let mut mods: Vec<String> = parts.iter().map(|m| canon(m)).collect();
    mods.sort();
    mods.dedup();
    mods.push(key);
    mods.join("+")
}

impl HotkeyRegistry {
    pub(crate) fn add_default(&mut self, d: HotkeyDefault) {
        assert!(!self.defaults.iter().any(|o| o.action == d.action), "rycast-kernel: hotkey for `{}` registered twice", d.action);
        self.defaults.push(d);
    }

    pub(crate) fn add_window_key(&mut self, k: WindowKey) {
        assert!(!self.window.iter().any(|o| normalize(o.chord) == normalize(k.chord)), "rycast-kernel: window key `{}` registered twice", k.chord);
        self.window.push(k);
    }

    /// The chords that run an action while a Rycast window has the keyboard.
    pub fn window_keys(&self) -> &[WindowKey] {
        &self.window
    }

    pub fn defaults(&self) -> &[HotkeyDefault] {
        &self.defaults
    }

    /// Replaces the overrides (read back from disk). Entries that would conflict are dropped,
    /// earlier actions first.
    pub fn set_overrides(&mut self, overrides: BTreeMap<String, Option<String>>) {
        self.overrides.clear();
        for (action, chord) in overrides {
            match chord {
                Some(c) => {
                    self.bind(&action, Some(&c)).ok();
                }
                None => {
                    self.overrides.insert(action, None);
                }
            }
        }
    }

    pub fn overrides(&self) -> &BTreeMap<String, Option<String>> {
        &self.overrides
    }

    /// The chord bound to `action` now (override, else default).
    pub fn chord(&self, action: &str) -> Option<&str> {
        match self.overrides.get(action) {
            Some(o) => o.as_deref(),
            None => self.defaults.iter().find(|d| d.action == action).map(|d| d.chord),
        }
    }

    /// Every bound (action, chord), defaults first in registration order, then the user's own.
    pub fn bindings(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> =
            self.defaults.iter().filter_map(|d| self.chord(d.action).map(|c| (d.action.to_owned(), c.to_owned()))).collect();
        for (action, chord) in &self.overrides {
            if let Some(c) = chord
                && !self.defaults.iter().any(|d| d.action == action)
            {
                out.push((action.clone(), c.clone()));
            }
        }
        out
    }

    /// The action already using `chord`, other than `except`.
    pub fn owner(&self, chord: &str, except: &str) -> Option<String> {
        let n = normalize(chord);
        self.bindings().into_iter().find(|(a, c)| a != except && normalize(c) == n).map(|(a, _)| a)
    }

    /// Binds `chord` to `action` (`None` clears it). Refuses a chord another action holds.
    pub fn bind(&mut self, action: &str, chord: Option<&str>) -> Result<(), HotkeyError> {
        if let Some(c) = chord
            && let Some(other) = self.owner(c, action)
        {
            return Err(HotkeyError::Conflict { chord: c.to_owned(), action: other });
        }
        let default = self.defaults.iter().find(|d| d.action == action).map(|d| d.chord);
        match (chord, default) {
            // Back to the default: no override needed.
            (Some(c), Some(d)) if normalize(c) == normalize(d) => {
                self.overrides.remove(action);
            }
            (None, None) => {
                self.overrides.remove(action);
            }
            (c, _) => {
                self.overrides.insert(action.to_owned(), c.map(str::to_owned));
            }
        }
        Ok(())
    }

    /// Restores `action`'s default (or unbinds it when it has none).
    pub fn reset(&mut self, action: &str) {
        self.overrides.remove(action);
    }
}
