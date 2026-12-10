//! Lightweight shell kernel for Rycast, modelled on `opencode-kernel` in anomalyco/opencode-rune.
//!
//! It unites the registries that let a feature plug in without adding fields to the host's state
//! struct or editing a central switchboard:
//! - [`StateSlots`]: per-window feature state, indexed by static [`Slot`] handles.
//! - [`CommandRegistry`]: launcher commands (what the search field lists and runs).
//! - [`HotkeyRegistry`]: chords bound to action ids (summon, commands, apps, plugin
//!   commands): global ones (defaults from features plus the user's overrides) and window
//!   ones that fire only while a Rycast window has the keyboard.
//!
//! A feature implements [`Feature`] and registers itself once in `apps/desktop/src/kernel.rs`.
//! Add registries here (overlays, per-frame systems, lifecycle hooks) as the app needs them;
//! keep this crate free of launcher-specific concepts.

#![forbid(unsafe_code)]

pub mod commands;
pub mod feature;
pub mod hotkeys;
pub mod slots;

pub use commands::{After, CommandEntry, CommandRegistry, RunFn};
pub use feature::{Feature, KernelBuilder};
pub use hotkeys::{HotkeyDefault, HotkeyError, HotkeyRegistry, WindowKey, normalize};
pub use slots::{Slot, StateSlots};

/// The registries for host state `S`, built once by [`KernelBuilder::build`].
pub struct Kernel<S> {
    pub slots: StateSlots,
    pub commands: CommandRegistry<S>,
    pub hotkeys: HotkeyRegistry,
    features: Vec<&'static str>,
}

impl<S> Kernel<S> {
    /// The ids of every registered feature, in registration order.
    pub fn features(&self) -> &[&'static str] {
        &self.features
    }
}
