//! [`Feature`]: the one trait a feature implements to plug into the shell.

use crate::commands::{CommandEntry, CommandRegistry};
use crate::hotkeys::{HotkeyDefault, HotkeyRegistry, WindowKey};
use crate::slots::{Slot, StateSlots};
use crate::Kernel;

/// A unit of the app that registers state and commands with the kernel. Implement it on a unit
/// struct in the feature's desktop adapter (`apps/desktop/src/<domain>/<feature>.rs`) and add it
/// to `apps/desktop/src/kernel.rs::build()`.
pub trait Feature<S>: Sync {
    /// A stable, unique id (kebab-case, the feature's folder name).
    fn id(&self) -> &'static str;
    /// Registers slots and commands.
    fn register(&self, builder: &mut KernelBuilder<S>);
}

/// Collects every feature's registrations, then validates them once in [`Self::build`].
pub struct KernelBuilder<S> {
    slots: StateSlots,
    commands: CommandRegistry<S>,
    hotkeys: HotkeyRegistry,
    features: Vec<&'static str>,
}

impl<S> Default for KernelBuilder<S> {
    fn default() -> Self {
        Self { slots: StateSlots::new(), commands: CommandRegistry::new(), hotkeys: HotkeyRegistry::default(), features: Vec::new() }
    }
}

impl<S> KernelBuilder<S> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a feature. Panics on a duplicate id: that is a wiring bug, caught at startup.
    pub fn with_feature(&mut self, feature: &dyn Feature<S>) -> &mut Self {
        let id = feature.id();
        assert!(!self.features.contains(&id), "rycast-kernel: feature `{id}` registered twice");
        self.features.push(id);
        feature.register(self);
        self
    }

    /// Gives `slot` its default value in this window's [`StateSlots`].
    pub fn register_slot<T: Default + 'static>(&mut self, slot: &'static Slot<T>) -> &mut Self {
        self.slots.insert(slot, T::default());
        self
    }

    /// Adds a launcher command.
    pub fn add_command(&mut self, entry: CommandEntry<S>) -> &mut Self {
        self.commands.add(entry);
        self
    }

    /// Binds a global chord to an action by default (the user can rebind or clear it).
    pub fn add_hotkey(&mut self, action: &'static str, title: &'static str, chord: &'static str) -> &mut Self {
        self.hotkeys.add_default(HotkeyDefault { action, title, chord });
        self
    }

    /// Binds a chord to an action while a Rycast window has the keyboard (`mod+comma` for
    /// Settings), never with the OS.
    pub fn add_window_key(&mut self, action: &'static str, chord: &'static str) -> &mut Self {
        self.hotkeys.add_window_key(WindowKey { action, chord });
        self
    }

    /// Validates every registration and returns the kernel. Panics on a duplicate command id.
    pub fn build(self) -> Kernel<S> {
        self.commands.validate();
        Kernel { slots: self.slots, commands: self.commands, hotkeys: self.hotkeys, features: self.features }
    }
}
