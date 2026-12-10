//! Registers the kernel's [`HotkeyRegistry`](rycast_kernel::HotkeyRegistry) bindings with the OS,
//! and re-registers them after every change. The user's overrides persist as `hotkeys.json`.

use std::collections::BTreeMap;

use rune::{Shortcut, ShortcutId};
use rycast_kernel::{HotkeyError, Slot};
use rycast_store::Doc;

use crate::App;
use crate::shell::core::core;

/// Whether the OS holds the registry's current bindings.
#[derive(Debug)]
pub enum Registration {
    /// Needs registering (first run, or after a change); `stale` are the old ids to drop first.
    Pending { stale: Vec<ShortcutId> },
    Live(Vec<ShortcutId>),
}

impl Default for Registration {
    fn default() -> Self {
        Registration::Pending { stale: Vec::new() }
    }
}

#[derive(Default)]
pub struct HotkeyState {
    pub registration: Registration,
    /// Chords the OS refused at the last registration, for the shortcut editor to show.
    pub refused: Vec<(String, String)>,
}

pub static HOTKEYS: Slot<HotkeyState> = Slot::new();

/// The user's hotkey changes: action id → chord, or `None` for a default they cleared.
const OVERRIDES: Doc<BTreeMap<String, Option<String>>> = Doc::new("hotkeys");

/// Reads the user's overrides into the registry (startup).
pub fn load(s: &mut App) {
    let mut overrides = core(s).store.read(&OVERRIDES);
    for chord in overrides.values_mut().flatten() {
        *chord = repair(chord);
    }
    s.kernel.hotkeys.set_overrides(overrides);
}

/// Older builds saved the character Shift typed ("cmd+shift+!" for ⌘⇧1), which no OS accepts.
/// Maps it back to the key that types it on a US layout, so those bindings work again.
fn repair(chord: &str) -> String {
    let Some((mods, key)) = chord.rsplit_once('+') else { return chord.to_owned() };
    let fixed = match key {
        "!" => "1", "@" => "2", "#" => "3", "$" => "4", "%" => "5", "^" => "6", "&" => "7", "*" => "8", "(" => "9", ")" => "0",
        "_" => "minus", "+" => "equal", "{" => "bracketleft", "}" => "bracketright", "|" => "backslash", ":" => "semicolon",
        "\"" => "quote", "<" => "comma", ">" => "period", "?" => "slash", "~" => "backquote",
        _ => return chord.to_owned(),
    };
    rycast_kernel::normalize(&format!("{mods}+{fixed}"))
}

/// Binds (or with `None` clears) `action`'s chord, saves, and schedules re-registration.
pub fn bind(s: &mut App, action: &str, chord: Option<&str>) -> Result<(), HotkeyError> {
    s.kernel.hotkeys.bind(action, chord)?;
    changed(s);
    Ok(())
}

/// Puts `action` back to its default.
pub fn reset(s: &mut App, action: &str) {
    s.kernel.hotkeys.reset(action);
    changed(s);
}

fn changed(s: &mut App) {
    core(s).store.write(&OVERRIDES, s.kernel.hotkeys.overrides());
    let st = s.kernel.slots.get_mut(&HOTKEYS);
    let stale = match std::mem::take(&mut st.registration) {
        Registration::Live(ids) => ids,
        Registration::Pending { stale } => stale,
    };
    st.registration = Registration::Pending { stale };
}

/// Registers pending bindings once the window's handle exists. Returns whether anything changed.
pub fn poll(s: &mut App) -> bool {
    let Some(me) = s.me.clone() else { return false };
    let bindings = s.kernel.hotkeys.bindings();
    let st = s.kernel.slots.get_mut(&HOTKEYS);
    let Registration::Pending { stale } = &mut st.registration else { return false };
    for id in stale.drain(..) {
        me.unregister_shortcut(id).ok();
    }
    let mut ids = Vec::new();
    st.refused.clear();
    for (action, chord) in bindings {
        // Saved bindings hold the id as text: parsed once here, not on every press.
        let id = match action.parse::<crate::shell::actions::ActionId>() {
            Ok(id) => id,
            Err(e) => {
                st.refused.push((action, e));
                continue;
            }
        };
        let result = chord.parse::<Shortcut>().and_then(|sc| {
            me.register_shortcut_named(sc, action.clone(), format!("Rycast: {action}"), move |s: &mut App, tx| {
                if let Err(e) = crate::shell::actions::run(s, &id, crate::shell::actions::Launch::new(crate::shell::actions::LaunchType::Hotkey), tx) {
                    eprintln!("rycast: {e}");
                }
            })
        });
        match result {
            Ok(id) => ids.push(id),
            Err(e) => {
                eprintln!("rycast: can't bind {chord} to {action}: {e}");
                st.refused.push((action, format!("{chord}: {e}")));
            }
        }
    }
    st.registration = Registration::Live(ids);
    true
}
