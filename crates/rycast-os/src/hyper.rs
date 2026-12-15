//! The Hyper Key: one physical key (Caps Lock or a side-specific modifier) held down acts as
//! ⌃⌥⇧⌘ (or ⌃⌥⌘) system-wide, so every global hotkey can live on a chord no app uses.
//!
//! Ported from Tinycast (`Tinycast/Features/HotKeys/Model/HyperKey.swift`,
//! `Model/HyperKeyEngine.swift`, `Service/HyperKeyTap.swift`, `docs/features/hotkeys.md` "The Hyper
//! Key"). The shape is the same: a *modifying* keyboard event tap rewrites the flags of every key
//! pressed while the Hyper key is held, so the OS's own hotkey matching (Rycast's global chords
//! included) sees ⌃⌥⇧⌘ and needs no registration of its own. Caps Lock has no release of its own (it
//! latches), so it is first remapped to F18 for every keyboard (`UserKeyMapping`, what `hidutil`
//! sets), and the tap reads F18's down and up instead.
//!
//! [`Engine`] is the platform-free decision for each key event, an explicit state machine
//! ([`Hold`], [`Engine::step`]). The flag and key-code values are macOS's (`CGEventFlags`,
//! `kVK_*`), because macOS is the only backend; another platform maps its own events onto them.
//!
//! Left out of Tinycast's version, on purpose: Secure Input compatibility (Caps Lock to Right
//! Control), Universal Control forwarding, switching input sources on a quick Caps Lock press,
//! pausing while the screen is locked, and the conflict scanner for other Hyper Key apps
//! (Hyperkey, Superkey, Karabiner). Each is a refinement for a case Rycast can add when it bites.

use serde::{Deserialize, Serialize};

use crate::OsResult;

/// The physical key that acts as Hyper.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HyperKey {
    CapsLock,
    LeftControl,
    LeftShift,
    LeftOption,
    LeftCommand,
    RightControl,
    RightShift,
    RightOption,
    RightCommand,
}

/// What a quick press of the Hyper key on its own does (only offered for Caps Lock, the one
/// choice with a job of its own: a modifier pressed alone already does nothing).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum QuickPress {
    #[default]
    Nothing,
    Escape,
    /// Caps Lock's own job: a press turns it off, a deliberate one (75 ms or longer) turns it on,
    /// as macOS itself does.
    CapsLock,
}

/// What the Hyper key does, as the user set it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct HyperConfig {
    pub key: HyperKey,
    /// Whether Hyper is ⌃⌥⇧⌘ (Tinycast's default) or ⌃⌥⌘.
    pub include_shift: bool,
    pub quick_press: QuickPress,
}

/// A running Hyper key. Dropping it removes the tap and gives Caps Lock back (which may take a
/// moment: it waits for the remap to be undone, so a new Hyper key started next never races it).
pub trait HyperHandle: Send {
    /// What the tap has seen, for `rycast hyper` when the key seems to do nothing.
    fn report(&self) -> String;
}

/// What the tap has done since it started, counted on its thread, read anywhere.
#[derive(Debug, Default)]
pub struct Stats {
    /// Key downs, key ups and modifier changes that reached the tap.
    pub events: std::sync::atomic::AtomicU64,
    /// Presses of the Hyper key itself.
    pub presses: std::sync::atomic::AtomicU64,
    /// Other keys sent on with the chord's flags.
    pub rewritten: std::sync::atomic::AtomicU64,
    /// Times macOS switched the tap off (too slow, or the user's input) and it was turned back on.
    pub reenabled: std::sync::atomic::AtomicU64,
    /// The last key down that went on unchanged: its code and flags.
    pub passed_code: std::sync::atomic::AtomicU64,
    pub passed_flags: std::sync::atomic::AtomicU64,
    /// Key downs that went on unchanged.
    pub passed: std::sync::atomic::AtomicU64,
    /// The last rewritten key: its code, and its flags before and after.
    pub last_code: std::sync::atomic::AtomicU64,
    pub last_in: std::sync::atomic::AtomicU64,
    pub last_out: std::sync::atomic::AtomicU64,
}

impl Stats {
    /// One line: what reached the tap and what it changed.
    pub fn describe(&self) -> String {
        use std::sync::atomic::Ordering::Relaxed;
        let mut out = format!(
            "{} key events seen, {} Hyper presses, {} keys rewritten, tap re-enabled {} times",
            self.events.load(Relaxed),
            self.presses.load(Relaxed),
            self.rewritten.load(Relaxed),
            self.reenabled.load(Relaxed)
        );
        if self.passed.load(Relaxed) > 0 {
            out.push_str(&format!("; {} key downs passed, last: key {} flags {:#x}", self.passed.load(Relaxed), self.passed_code.load(Relaxed), self.passed_flags.load(Relaxed)));
        }
        if self.rewritten.load(Relaxed) > 0 {
            out.push_str(&format!("; last: key {} flags {:#x} -> {:#x}", self.last_code.load(Relaxed), self.last_in.load(Relaxed), self.last_out.load(Relaxed)));
        }
        out
    }
}

/// One OS permission the Hyper key needs (macOS's Privacy & Security lists).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grant {
    /// To change the keys pressed (post events).
    Accessibility,
    /// To see key presses at all (listen to events).
    InputMonitoring,
}

/// Which of the [`Grant`]s Rycast has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Grants {
    pub accessibility: bool,
    pub input_monitoring: bool,
}

impl Grants {
    pub const ALL: Grants = Grants { accessibility: true, input_monitoring: true };

    pub fn has(&self, grant: Grant) -> bool {
        match grant {
            Grant::Accessibility => self.accessibility,
            Grant::InputMonitoring => self.input_monitoring,
        }
    }

    pub fn all(&self) -> bool {
        self.accessibility && self.input_monitoring
    }

    /// The first grant still missing, in the order macOS asks for them.
    pub fn missing(&self) -> Option<Grant> {
        [Grant::Accessibility, Grant::InputMonitoring].into_iter().find(|g| !self.has(*g))
    }
}

/// A platform's Hyper key.
pub trait HyperKeys: Send + Sync {
    /// Installs the tap (and, for Caps Lock, the remap to F18). macOS: needs Rycast trusted
    /// under Accessibility and Input Monitoring ([`Self::grants`]), or fails with
    /// [`crate::OsError::Denied`]. Blocks for the remap.
    fn start(&self, config: HyperConfig) -> OsResult<Box<dyn HyperHandle>>;
    /// Which grants the tap needs are in place (macOS: Accessibility, to change events, and
    /// Input Monitoring, to see key presses at all).
    fn grants(&self) -> Grants;
    /// Shows the OS's prompt for `grant` and opens its pane of the OS's settings.
    fn ask(&self, grant: Grant);
    /// Removes a Caps Lock → F18 remap left behind by a Rycast that didn't quit cleanly (a
    /// crash). Call once at startup while no Hyper key runs. Blocks.
    fn clear_leftovers(&self);
}

/// A backend without a Hyper key yet (Linux: it needs an evdev/uinput remapper, a later step).
pub struct NoHyper(pub &'static str);

impl HyperKeys for NoHyper {
    fn start(&self, _config: HyperConfig) -> OsResult<Box<dyn HyperHandle>> {
        Err(crate::OsError::Unsupported(format!("the Hyper Key on {}", self.0)))
    }

    fn clear_leftovers(&self) {}

    fn grants(&self) -> Grants {
        Grants::ALL
    }

    fn ask(&self, _grant: Grant) {}
}

impl HyperKey {
    pub const ALL: [HyperKey; 9] = [
        HyperKey::CapsLock,
        HyperKey::LeftControl,
        HyperKey::LeftShift,
        HyperKey::LeftOption,
        HyperKey::LeftCommand,
        HyperKey::RightControl,
        HyperKey::RightShift,
        HyperKey::RightOption,
        HyperKey::RightCommand,
    ];

    pub fn title(self) -> &'static str {
        match self {
            HyperKey::CapsLock => "Caps Lock (⇪)",
            HyperKey::LeftControl => "Left Control (⌃)",
            HyperKey::LeftShift => "Left Shift (⇧)",
            HyperKey::LeftOption => "Left Option (⌥)",
            HyperKey::LeftCommand => "Left Command (⌘)",
            HyperKey::RightControl => "Right Control (⌃)",
            HyperKey::RightShift => "Right Shift (⇧)",
            HyperKey::RightOption => "Right Option (⌥)",
            HyperKey::RightCommand => "Right Command (⌘)",
        }
    }

    /// Whether the key does something of its own when it isn't Hyper (so a quick press can
    /// still do it).
    pub fn has_quick_press(self) -> bool {
        self == HyperKey::CapsLock
    }

    /// The modifier it is, if it is one (Caps Lock isn't).
    pub fn modifier(self) -> Option<Side> {
        match self {
            HyperKey::CapsLock => None,
            HyperKey::LeftControl => Some(Side::LEFT_CONTROL),
            HyperKey::LeftShift => Some(Side::LEFT_SHIFT),
            HyperKey::LeftOption => Some(Side::LEFT_OPTION),
            HyperKey::LeftCommand => Some(Side::LEFT_COMMAND),
            HyperKey::RightControl => Some(Side::RIGHT_CONTROL),
            HyperKey::RightShift => Some(Side::RIGHT_SHIFT),
            HyperKey::RightOption => Some(Side::RIGHT_OPTION),
            HyperKey::RightCommand => Some(Side::RIGHT_COMMAND),
        }
    }

    /// The key code the tap watches: F18 for Caps Lock (it is remapped there), else the key's own.
    pub fn tap_code(self) -> u16 {
        self.modifier().map_or(code::F18, |m| m.code)
    }
}

impl std::fmt::Display for HyperKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            HyperKey::CapsLock => "caps-lock",
            HyperKey::LeftControl => "left-control",
            HyperKey::LeftShift => "left-shift",
            HyperKey::LeftOption => "left-option",
            HyperKey::LeftCommand => "left-command",
            HyperKey::RightControl => "right-control",
            HyperKey::RightShift => "right-shift",
            HyperKey::RightOption => "right-option",
            HyperKey::RightCommand => "right-command",
        })
    }
}

impl std::str::FromStr for HyperKey {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, String> {
        HyperKey::ALL.into_iter().find(|k| k.to_string() == s).ok_or_else(|| format!("no key `{s}`: one of {}", HyperKey::ALL.map(|k| k.to_string()).join(", ")))
    }
}

impl QuickPress {
    pub const ALL: [QuickPress; 3] = [QuickPress::Nothing, QuickPress::Escape, QuickPress::CapsLock];

    pub fn title(self) -> &'static str {
        match self {
            QuickPress::Nothing => "Does Nothing",
            QuickPress::Escape => "Escape",
            QuickPress::CapsLock => "Caps Lock",
        }
    }
}

impl std::fmt::Display for QuickPress {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            QuickPress::Nothing => "nothing",
            QuickPress::Escape => "escape",
            QuickPress::CapsLock => "caps-lock",
        })
    }
}

impl std::str::FromStr for QuickPress {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, String> {
        QuickPress::ALL.into_iter().find(|q| q.to_string() == s).ok_or_else(|| format!("no quick press `{s}`: one of nothing, escape, caps-lock"))
    }
}

/// macOS virtual key codes (`kVK_*`).
pub mod code {
    pub const CAPS_LOCK: u16 = 57;
    pub const F18: u16 = 79;
    pub const ESCAPE: u16 = 53;
    pub const COMMAND: u16 = 55;
    pub const SHIFT: u16 = 56;
    pub const OPTION: u16 = 58;
    pub const CONTROL: u16 = 59;
    pub const RIGHT_COMMAND: u16 = 54;
    pub const RIGHT_SHIFT: u16 = 60;
    pub const RIGHT_OPTION: u16 = 61;
    pub const RIGHT_CONTROL: u16 = 62;
}

/// macOS event flags (`CGEventFlags`), generic and per-side ("device") bits.
pub mod flag {
    pub const CAPS_LOCK: u64 = 0x1_0000;
    pub const SHIFT: u64 = 0x2_0000;
    pub const CONTROL: u64 = 0x4_0000;
    pub const OPTION: u64 = 0x8_0000;
    pub const COMMAND: u64 = 0x10_0000;
    pub const FN: u64 = 0x80_0000;
    // Device bits (`NX_DEVICE*KEYMASK`) tell the two sides apart while the generic bit stays set.
    pub const LEFT_CONTROL: u64 = 0x0001;
    pub const LEFT_SHIFT: u64 = 0x0002;
    pub const RIGHT_SHIFT: u64 = 0x0004;
    pub const LEFT_COMMAND: u64 = 0x0008;
    pub const RIGHT_COMMAND: u64 = 0x0010;
    pub const LEFT_OPTION: u64 = 0x0020;
    pub const RIGHT_OPTION: u64 = 0x0040;
    pub const RIGHT_CONTROL: u64 = 0x2000;
}

/// One side of one modifier (Tinycast's `ModifierKey`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Side {
    pub code: u16,
    /// Its device bit: whether *this* key is down.
    pub device: u64,
    /// The generic bit it shares with its twin.
    pub generic: u64,
    /// The twin's device bit.
    pub twin: u64,
}

impl Side {
    const LEFT_CONTROL: Side = Side { code: code::CONTROL, device: flag::LEFT_CONTROL, generic: flag::CONTROL, twin: flag::RIGHT_CONTROL };
    const RIGHT_CONTROL: Side = Side { code: code::RIGHT_CONTROL, device: flag::RIGHT_CONTROL, generic: flag::CONTROL, twin: flag::LEFT_CONTROL };
    const LEFT_SHIFT: Side = Side { code: code::SHIFT, device: flag::LEFT_SHIFT, generic: flag::SHIFT, twin: flag::RIGHT_SHIFT };
    const RIGHT_SHIFT: Side = Side { code: code::RIGHT_SHIFT, device: flag::RIGHT_SHIFT, generic: flag::SHIFT, twin: flag::LEFT_SHIFT };
    const LEFT_OPTION: Side = Side { code: code::OPTION, device: flag::LEFT_OPTION, generic: flag::OPTION, twin: flag::RIGHT_OPTION };
    const RIGHT_OPTION: Side = Side { code: code::RIGHT_OPTION, device: flag::RIGHT_OPTION, generic: flag::OPTION, twin: flag::LEFT_OPTION };
    const LEFT_COMMAND: Side = Side { code: code::COMMAND, device: flag::LEFT_COMMAND, generic: flag::COMMAND, twin: flag::RIGHT_COMMAND };
    const RIGHT_COMMAND: Side = Side { code: code::RIGHT_COMMAND, device: flag::RIGHT_COMMAND, generic: flag::COMMAND, twin: flag::LEFT_COMMAND };

    pub fn held(self, flags: u64) -> bool {
        flags & self.device != 0
    }
}

/// A keyboard event, as the engine reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    KeyDown,
    KeyUp,
    /// A modifier went down or up (Caps Lock's latch too).
    FlagsChanged,
}

#[derive(Clone, Copy, Debug)]
pub struct KeyEvent {
    pub kind: Kind,
    pub code: u16,
    pub flags: u64,
    pub autorepeat: bool,
    /// Seconds on a monotonic clock.
    pub at: f64,
}

/// What happens to the event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Pass,
    /// Swallowed (F18's autorepeat, a stray release).
    Suppress,
    /// Sent on with these flags. `command_edge`: the Hyper key's own press or release, which goes
    /// on as a Left Command `flagsChanged`, so apps see the chord's modifiers move with the key.
    Rewrite { flags: u64, command_edge: bool },
}

/// Work the tap's owner does after the event goes on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Effect {
    /// The Hyper key was pressed and released alone; held this long (seconds).
    QuickPress { held_for: f64 },
    /// Caps Lock arrived raw: some keyboard lost the remap (one plugged in since), so the remap
    /// is applied again.
    RawCapsLock,
}

/// Whether the Hyper key is down.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Hold {
    #[default]
    Up,
    /// Down. `alone_since` is when it went down while it is still a candidate quick press; `None`
    /// once another key was used with it (or the press was cancelled).
    Down { alone_since: Option<f64> },
}

/// Decides each key event's fate while a Hyper key runs (Tinycast's `HyperKeyEngine`).
#[derive(Clone, Copy, Debug)]
pub struct Engine {
    pub config: HyperConfig,
    pub hold: Hold,
}

impl Engine {
    pub fn new(config: HyperConfig) -> Self {
        Engine { config, hold: Hold::Up }
    }

    /// The chord's flags: the generic bits plus the left-side device bits, so apps that read
    /// sides see real keys.
    fn hyper_flags(&self) -> u64 {
        let mut f = flag::CONTROL | flag::OPTION | flag::COMMAND | flag::LEFT_CONTROL | flag::LEFT_OPTION | flag::LEFT_COMMAND;
        if self.config.include_shift {
            f |= flag::SHIFT | flag::LEFT_SHIFT;
        }
        f
    }

    /// Whether the Hyper key is down as `flags` arrive. Its own presses and releases are tracked
    /// ([`Hold`]). A modifier's device bit also counts, but isn't required: on Ryan's Mac the
    /// keys typed while Left Control was held reached the tap without it (`rycast hyper` showed
    /// every Hyper press seen and no key rewritten), so the generic bit (⌃ for either Control)
    /// with a tracked hold is enough. Tinycast reads the device bit alone
    /// (`HyperKeyEngine.isHeld`).
    fn held(&self, flags: u64) -> bool {
        let down = matches!(self.hold, Hold::Down { .. });
        match self.config.key.modifier() {
            Some(side) => side.held(flags) || (down && flags & side.generic != 0),
            None => down,
        }
    }

    /// Removes the Hyper key's own residue from `flags`: Caps Lock's latch bit, or a modifier's
    /// device bit (and its generic bit, unless Hyper includes it or its twin is down too).
    fn without_source(&self, flags: u64) -> u64 {
        let Some(side) = self.config.key.modifier() else { return flags & !flag::CAPS_LOCK };
        let flags = flags & !side.device;
        if self.hyper_flags() & side.generic != 0 || flags & side.twin != 0 { flags } else { flags & !side.generic }
    }

    /// Drops any hold. True when a release must be posted: F18's hold ends with no event of its
    /// own (a modifier's real release still reaches the tap).
    pub fn reset(&mut self) -> bool {
        let release = matches!(self.hold, Hold::Down { .. }) && self.config.key.modifier().is_none();
        self.hold = Hold::Up;
        release
    }

    /// The one transition: what to do with `ev`, and any work to do after it.
    pub fn step(&mut self, ev: KeyEvent) -> (Decision, Option<Effect>) {
        let key = self.config.key;
        if key == HyperKey::CapsLock && ev.code == code::CAPS_LOCK && ev.kind == Kind::FlagsChanged {
            // A raw Caps Lock is never read as Hyper: its latch has no release.
            if let Hold::Down { alone_since } = &mut self.hold {
                *alone_since = None;
            }
            return (Decision::Pass, Some(Effect::RawCapsLock));
        }
        if ev.code != key.tap_code() {
            if !self.held(ev.flags) {
                // Nothing can stick: an event without the bit ends a hold whose release went unseen.
                if key.modifier().is_some() {
                    self.hold = Hold::Up;
                }
                return (Decision::Pass, None);
            }
            if matches!(ev.kind, Kind::KeyDown | Kind::FlagsChanged)
                && let Hold::Down { alone_since } = &mut self.hold
            {
                *alone_since = None;
            }
            return (Decision::Rewrite { flags: self.without_source(ev.flags) | self.hyper_flags(), command_edge: false }, None);
        }
        match key.modifier() {
            Some(side) => {
                if ev.kind != Kind::FlagsChanged {
                    return (Decision::Pass, None);
                }
                self.edge(side.held(ev.flags), self.without_source(ev.flags), ev.at)
            }
            None => {
                if !matches!(ev.kind, Kind::KeyDown | Kind::KeyUp) {
                    return (Decision::Pass, None);
                }
                if ev.autorepeat {
                    return (Decision::Suppress, None);
                }
                // Every function key reports fn; on a `flagsChanged` that reads as a real fn press.
                let flags = self.without_source(ev.flags) & !flag::FN;
                self.edge(ev.kind == Kind::KeyDown, flags, ev.at)
            }
        }
    }

    /// The Hyper key itself went down or up.
    fn edge(&mut self, down: bool, flags: u64, at: f64) -> (Decision, Option<Effect>) {
        if down {
            if self.hold == Hold::Up {
                self.hold = Hold::Down { alone_since: Some(at) };
            }
            return (Decision::Rewrite { flags: flags | self.hyper_flags(), command_edge: true }, None);
        }
        let Hold::Down { alone_since } = self.hold else {
            // A stray F18 release ends nothing; a modifier's release always clears the chord.
            if self.config.key.modifier().is_none() {
                return (Decision::Suppress, None);
            }
            return (Decision::Rewrite { flags, command_edge: true }, None);
        };
        self.hold = Hold::Up;
        let effect = alone_since.filter(|_| self.config.key.has_quick_press()).map(|since| Effect::QuickPress { held_for: at - since });
        (Decision::Rewrite { flags, command_edge: true }, effect)
    }
}

/// What a quick press does to Caps Lock (Tinycast's `HyperKeyQuickPress.effect`): like macOS, any
/// press turns it off, and only a deliberate one (75 ms) turns it on. `None`: leave it.
pub fn caps_lock_after(held_for: f64, on: bool) -> Option<bool> {
    if on {
        Some(false)
    } else if held_for >= 0.075 {
        Some(true)
    } else {
        None
    }
}
