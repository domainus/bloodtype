//! The Hyper key on macOS (Tinycast's `Service/HyperKeyTap.swift` and `KeyboardRemapper.swift`):
//! a modifying Core Graphics event tap at the HID level, served by a thread of its own so a busy
//! UI thread never delays typing, and for Caps Lock a `UserKeyMapping` remap to F18 (through
//! `/usr/bin/hidutil`, the tool Apple documents for it in TN2450).
//!
//! Differences from Tinycast, on purpose: the remap is set once for every keyboard (hidutil's
//! system-wide property) instead of per keyboard through the private `IOHIDEventSystemClient`
//! SPI, and a keyboard plugged in later is caught the way Tinycast catches a lost remap (Caps Lock
//! arrives raw, so the remap is applied again). There's no recovery journal: a Caps Lock → F18
//! entry left by a crash is removed at the next start ([`HyperKeys::clear_leftovers`]), and one
//! from a clean quit never stays (an `atexit` hook undoes it).

use std::ffi::{c_char, c_void};
use std::ptr::NonNull;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex, Once, PoisonError};
use std::time::Instant;

use objc2_core_foundation::{CFMachPort, CFRetained, CFRunLoop, kCFRunLoopCommonModes};
use objc2_core_graphics::{CGEvent, CGEventField, CGEventFlags, CGEventMask, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement, CGEventTapProxy, CGEventType};

use crate::hyper::{Decision, Effect, Engine, Grant, Grants, HyperConfig, HyperHandle, HyperKey, HyperKeys, Kind, KeyEvent, QuickPress, Stats, caps_lock_after, code};
use crate::{OsError, OsResult};

pub struct Hyper;

/// Marker on the events this tap posts, so it never reacts to its own ("RYCT").
const SYNTHETIC: i64 = 0x5259_4354;

impl HyperKeys for Hyper {
    fn start(&self, config: HyperConfig) -> OsResult<Box<dyn HyperHandle>> {
        // Without Input Monitoring the tap is still made and still sees modifiers change, but
        // never a key press, so Hyper silently does nothing (Ryan's Mac, Dec 13: every Hyper
        // press seen, no key down at all). Tinycast says Accessibility is enough; it wasn't.
        if !self.grants().all() {
            return Err(OsError::Denied("the Hyper Key needs Rycast turned on under System Settings → Privacy & Security → Accessibility and Input Monitoring".into()));
        }
        let (tx, rx) = std::sync::mpsc::channel::<OsResult<(Loop, Port)>>();
        let stats = Arc::new(Stats::default());
        let counted = stats.clone();
        let thread = std::thread::Builder::new()
            .name("rycast-hyper-key".into())
            .spawn(move || serve(config, counted, &tx))
            .map_err(|e| OsError::Failed(e.to_string()))?;
        match rx.recv() {
            Ok(Ok((run_loop, port))) => Ok(Box::new(Running { run_loop, port, stats, thread: Some(thread) })),
            Ok(Err(e)) => {
                thread.join().ok();
                Err(e)
            }
            Err(_) => Err(OsError::Failed("the Hyper Key's thread stopped".into())),
        }
    }

    fn grants(&self) -> Grants {
        Grants { accessibility: objc2_core_graphics::CGPreflightPostEventAccess(), input_monitoring: objc2_core_graphics::CGPreflightListenEventAccess() }
    }

    /// Asks macOS (which adds Rycast to the list, but shows its prompt only once per grant),
    /// then opens that grant's pane of System Settings, so a second press always shows
    /// somewhere to turn it on (Hex's "Open Input Monitoring Settings" does the same,
    /// `Hex/Features/Settings/PermissionsSectionView.swift`).
    fn ask(&self, grant: Grant) {
        let pane = match grant {
            Grant::Accessibility => {
                objc2_core_graphics::CGRequestPostEventAccess();
                "Privacy_Accessibility"
            }
            Grant::InputMonitoring => {
                objc2_core_graphics::CGRequestListenEventAccess();
                "Privacy_ListenEvent"
            }
        };
        let url = format!("x-apple.systempreferences:com.apple.preference.security?{pane}");
        // Waited on off the caller's thread, so it never blocks and leaves no zombie.
        std::thread::spawn(move || {
            if let Err(e) = std::process::Command::new("/usr/bin/open").arg(url).status() {
                eprintln!("rycast: can't open System Settings: {e}");
            }
        });
    }

    fn clear_leftovers(&self) {
        let ours = REMAP.lock().unwrap_or_else(PoisonError::into_inner).is_some();
        if !ours && let Ok(current) = remap::get() && remap::is_ours(&current) {
            remap::set(&remap::without_caps(&current)).ok();
        }
    }
}

/// The run loop the tap's thread runs; stopping it ends the thread.
struct Loop(CFRetained<CFRunLoop>);

// SAFETY: `CFRunLoopStop` may be called from any thread; nothing else touches the run loop.
unsafe impl Send for Loop {}

/// The tap, to ask whether it is still enabled.
struct Port(CFRetained<CFMachPort>);

// SAFETY: `CGEventTapIsEnabled` may be called from any thread; nothing else is done with it.
unsafe impl Send for Port {}

struct Running {
    run_loop: Loop,
    port: Port,
    stats: Arc<Stats>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl HyperHandle for Running {
    fn report(&self) -> String {
        let yes = |b: bool| if b { "yes" } else { "no" };
        format!(
            "tap enabled: {}; Accessibility (trusted): {}; post events: {}; Input Monitoring (listen): {}; {}",
            yes(CGEvent::tap_is_enabled(&self.port.0)),
            yes(crate::ax::Accessibility::trusted(&super::ax::Ax, false)),
            yes(objc2_core_graphics::CGPreflightPostEventAccess()),
            yes(objc2_core_graphics::CGPreflightListenEventAccess()),
            self.stats.describe()
        )
    }
}

impl Drop for Running {
    /// Stops the tap and waits for its thread to give Caps Lock back, so the next start (on the
    /// same caller's thread) never races the undo.
    fn drop(&mut self) {
        let Some(t) = self.thread.take() else { return };
        // A stop sent before the thread enters its run loop is lost, so it is sent until the
        // thread ends (Tinycast queues a block on the run loop for the same reason).
        while !t.is_finished() {
            self.run_loop.0.stop();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        t.join().ok();
    }
}

/// What the callback owns.
struct Context {
    engine: Engine,
    stats: Arc<Stats>,
    port: Option<CFRetained<CFMachPort>>,
    epoch: Instant,
}

const EVENTS: u64 = (1 << CGEventType::KeyDown.0) | (1 << CGEventType::KeyUp.0) | (1 << CGEventType::FlagsChanged.0);

/// The tap thread: installs the tap (then the remap), reports, runs until stopped, undoes both.
fn serve(config: HyperConfig, stats: Arc<Stats>, tx: &std::sync::mpsc::Sender<OsResult<(Loop, Port)>>) {
    let ctx = Box::into_raw(Box::new(Context { engine: Engine::new(config), stats, port: None, epoch: Instant::now() }));
    // SAFETY: `callback` matches `CGEventTapCallBack`; `ctx` stays alive until the run loop below
    // returns, after which no callback can run.
    let port = unsafe {
        CGEvent::tap_create(CGEventTapLocation::HIDEventTap, CGEventTapPlacement::HeadInsertEventTap, CGEventTapOptions::Default, CGEventMask::from(EVENTS), Some(callback), ctx.cast())
    };
    let Some(port) = port else {
        // SAFETY: never handed to a tap, so this is the only owner.
        drop(unsafe { Box::from_raw(ctx) });
        tx.send(Err(OsError::Denied("the Hyper Key needs Rycast enabled under System Settings → Privacy & Security → Accessibility".into()))).ok();
        return;
    };
    let caps = config.key == HyperKey::CapsLock;
    if caps {
        if let Err(e) = install_remap() {
            // SAFETY: the tap was never added to a run loop, so no callback holds `ctx`.
            drop(unsafe { Box::from_raw(ctx) });
            tx.send(Err(e)).ok();
            return;
        }
        // Remapped, Caps Lock can no longer turn its own latch off.
        caps_lock::set(false);
    }
    // SAFETY: no callback runs before the source is added to the run loop below.
    unsafe { (*ctx).port = Some(port.clone()) };
    let source = CFMachPort::new_run_loop_source(None, Some(&port), 0);
    let Some(run_loop) = CFRunLoop::current() else {
        tx.send(Err(OsError::Failed("no run loop on the Hyper Key's thread".into()))).ok();
        return;
    };
    // SAFETY: a static CoreFoundation constant.
    let mode = unsafe { kCFRunLoopCommonModes };
    run_loop.add_source(source.as_deref(), mode);
    CGEvent::tap_enable(&port, true);
    tx.send(Ok((Loop(run_loop), Port(port.clone())))).ok();
    CFRunLoop::run();
    CGEvent::tap_enable(&port, false);
    // SAFETY: the run loop has stopped, so no callback holds `ctx` any more.
    let ctx = unsafe { Box::from_raw(ctx) };
    if ctx.engine.hold != crate::hyper::Hold::Up {
        post_command_release();
    }
    if caps {
        restore_remap();
    }
}

unsafe extern "C-unwind" fn callback(_proxy: CGEventTapProxy, kind: CGEventType, event: NonNull<CGEvent>, info: *mut c_void) -> *mut CGEvent {
    // SAFETY: `info` is the `Context` the tap was created with, alive while the tap runs, and only
    // this thread's run loop calls back.
    let ctx = unsafe { &mut *info.cast::<Context>() };
    // SAFETY: Core Graphics passes a valid event for the duration of the callback.
    let ev = unsafe { event.as_ref() };
    let kind = match kind {
        CGEventType::TapDisabledByTimeout | CGEventType::TapDisabledByUserInput => {
            // Whatever was held went unseen while disabled, so the hold is stale.
            if let Some(port) = &ctx.port {
                CGEvent::tap_enable(port, true);
            }
            ctx.stats.reenabled.fetch_add(1, Relaxed);
            if ctx.engine.reset() {
                post_command_release();
            }
            return event.as_ptr();
        }
        CGEventType::KeyDown => Kind::KeyDown,
        CGEventType::KeyUp => Kind::KeyUp,
        CGEventType::FlagsChanged => Kind::FlagsChanged,
        _ => return event.as_ptr(),
    };
    if CGEvent::integer_value_field(Some(ev), CGEventField::EventSourceUserData) == SYNTHETIC {
        return event.as_ptr();
    }
    let key = KeyEvent {
        kind,
        code: u16::try_from(CGEvent::integer_value_field(Some(ev), CGEventField::KeyboardEventKeycode)).unwrap_or(u16::MAX),
        flags: CGEvent::flags(Some(ev)).0,
        autorepeat: CGEvent::integer_value_field(Some(ev), CGEventField::KeyboardEventAutorepeat) != 0,
        at: ctx.epoch.elapsed().as_secs_f64(),
    };
    ctx.stats.events.fetch_add(1, Relaxed);
    let (decision, effect) = ctx.engine.step(key);
    if let Some(effect) = effect {
        let quick = ctx.engine.config.quick_press;
        // Off the tap's thread: the event goes on first, and typing never waits on this.
        std::thread::spawn(move || perform(effect, quick));
    }
    if decision == Decision::Pass && key.kind == Kind::KeyDown {
        ctx.stats.passed.fetch_add(1, Relaxed);
        ctx.stats.passed_code.store(u64::from(key.code), Relaxed);
        ctx.stats.passed_flags.store(key.flags, Relaxed);
    }
    match decision {
        Decision::Pass => event.as_ptr(),
        Decision::Suppress => std::ptr::null_mut(),
        Decision::Rewrite { flags, command_edge } => {
            if command_edge {
                if ctx.engine.hold != crate::hyper::Hold::Up {
                    ctx.stats.presses.fetch_add(1, Relaxed);
                }
            } else if key.kind == Kind::KeyDown {
                ctx.stats.rewritten.fetch_add(1, Relaxed);
                ctx.stats.last_code.store(u64::from(key.code), Relaxed);
                ctx.stats.last_in.store(key.flags, Relaxed);
                ctx.stats.last_out.store(flags, Relaxed);
            }
            if command_edge {
                CGEvent::set_type(Some(ev), CGEventType::FlagsChanged);
                CGEvent::set_integer_value_field(Some(ev), CGEventField::KeyboardEventKeycode, i64::from(code::COMMAND));
            }
            CGEvent::set_flags(Some(ev), CGEventFlags(flags));
            event.as_ptr()
        }
    }
}

fn perform(effect: Effect, quick: QuickPress) {
    match (effect, quick) {
        (Effect::RawCapsLock, _) => {
            // A keyboard without the remap latched Caps Lock; once it has the remap, unlatch it.
            if !remap::get().is_ok_and(|m| remap::is_ours(&m)) && install_remap().is_ok() {
                caps_lock::set(false);
            }
        }
        (Effect::QuickPress { .. }, QuickPress::Nothing) => {}
        (Effect::QuickPress { .. }, QuickPress::Escape) => post_key(code::ESCAPE),
        (Effect::QuickPress { held_for }, QuickPress::CapsLock) => {
            if let Some(on) = caps_lock_after(held_for, caps_lock::get()) {
                caps_lock::set(on);
            }
        }
    }
}

/// Ends a chord whose release the tap never saw: a bare Left Command `flagsChanged` up.
fn post_command_release() {
    let Some(event) = CGEvent::new(None) else { return };
    CGEvent::set_type(Some(&event), CGEventType::FlagsChanged);
    CGEvent::set_flags(Some(&event), CGEventFlags(0));
    CGEvent::set_integer_value_field(Some(&event), CGEventField::KeyboardEventKeycode, i64::from(code::COMMAND));
    CGEvent::set_integer_value_field(Some(&event), CGEventField::EventSourceUserData, SYNTHETIC);
    CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
}

/// A bare key press (no modifiers: a modified Escape is eaten), tagged so the tap passes it.
fn post_key(key: u16) {
    for down in [true, false] {
        let Some(event) = CGEvent::new_keyboard_event(None, key, down) else { return };
        CGEvent::set_flags(Some(&event), CGEventFlags(0));
        CGEvent::set_integer_value_field(Some(&event), CGEventField::EventSourceUserData, SYNTHETIC);
        CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
    }
}

/// While Rycast's remap is in place: the Caps Lock entries it replaced, to put back.
static REMAP: Mutex<Option<Vec<remap::Mapping>>> = Mutex::new(None);

fn install_remap() -> OsResult<()> {
    let mut held = REMAP.lock().unwrap_or_else(PoisonError::into_inner);
    let current = remap::get()?;
    if remap::is_ours(&current) {
        held.get_or_insert_with(Vec::new);
        return Ok(());
    }
    let original: Vec<_> = current.iter().copied().filter(|m| m.0 == remap::CAPS_LOCK).collect();
    remap::set(&remap::with_ours(&current))?;
    if held.is_none() {
        *held = Some(original);
    }
    static AT_EXIT: Once = Once::new();
    // SAFETY: `undo_at_exit` is a plain `extern "C" fn()` that never unwinds.
    AT_EXIT.call_once(|| unsafe {
        libc::atexit(undo_at_exit);
    });
    Ok(())
}

/// Puts back what [`install_remap`] replaced, if the entry there is still Rycast's.
fn restore_remap() {
    let Some(original) = REMAP.lock().unwrap_or_else(PoisonError::into_inner).take() else { return };
    if let Ok(current) = remap::get()
        && remap::is_ours(&current)
    {
        let mut back = remap::without_caps(&current);
        back.extend(original);
        remap::set(&back).ok();
    }
}

/// A clean quit (⌘Q, `rycast quit`, logging out) never leaves Caps Lock as F18.
extern "C" fn undo_at_exit() {
    restore_remap();
}

/// The system-wide `UserKeyMapping`, through `hidutil`.
mod remap {
    use crate::{OsError, OsResult};

    /// One entry: HID usages packed as `page << 32 | usage`.
    pub type Mapping = (u64, u64);

    pub const CAPS_LOCK: u64 = 0x7_0000_0039;
    pub const F18: u64 = 0x7_0000_006D;

    const HIDUTIL: &str = "/usr/bin/hidutil";

    pub fn is_ours(m: &[Mapping]) -> bool {
        m.iter().filter(|e| e.0 == CAPS_LOCK).eq([(CAPS_LOCK, F18)].iter())
    }

    pub fn without_caps(m: &[Mapping]) -> Vec<Mapping> {
        m.iter().copied().filter(|e| e.0 != CAPS_LOCK).collect()
    }

    pub fn with_ours(m: &[Mapping]) -> Vec<Mapping> {
        let mut out = without_caps(m);
        out.push((CAPS_LOCK, F18));
        out
    }

    pub fn get() -> OsResult<Vec<Mapping>> {
        let out = std::process::Command::new(HIDUTIL).args(["property", "--get", "UserKeyMapping"]).output()?;
        if !out.status.success() {
            return Err(OsError::Failed(format!("hidutil: {}", String::from_utf8_lossy(&out.stderr).trim())));
        }
        Ok(parse(&String::from_utf8_lossy(&out.stdout)))
    }

    pub fn set(m: &[Mapping]) -> OsResult<()> {
        let entries: Vec<String> = m.iter().map(|(s, d)| format!(r#"{{"HIDKeyboardModifierMappingSrc":{s:#x},"HIDKeyboardModifierMappingDst":{d:#x}}}"#)).collect();
        let json = format!(r#"{{"UserKeyMapping":[{}]}}"#, entries.join(","));
        let out = std::process::Command::new(HIDUTIL).args(["property", "--set", &json]).output()?;
        if out.status.success() { Ok(()) } else { Err(OsError::Failed(format!("can't remap Caps Lock: hidutil: {}", String::from_utf8_lossy(&out.stderr).trim()))) }
    }

    /// Reads `hidutil property --get` output: `(null)`, or a property list of
    /// `{ HIDKeyboardModifierMappingDst = 30064771181; HIDKeyboardModifierMappingSrc = 30064771129; }`.
    fn parse(text: &str) -> Vec<Mapping> {
        text.split('{').skip(1).filter_map(|block| {
            let block = block.split('}').next()?;
            Some((number(block, "HIDKeyboardModifierMappingSrc")?, number(block, "HIDKeyboardModifierMappingDst")?))
        })
        .collect()
    }

    fn number(block: &str, name: &str) -> Option<u64> {
        let rest = block[block.find(name)? + name.len()..].trim_start().strip_prefix('=')?.trim_start();
        let end = rest.find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(rest.len());
        let n = &rest[..end];
        match n.strip_prefix("0x") {
            Some(hex) => u64::from_str_radix(hex, 16).ok(),
            None => n.parse().ok(),
        }
    }
}

/// Caps Lock's latch, through the classic `IOHIDSystem` connection (Tinycast's
/// `HyperKeyTap.capsLockState` / `setCapsLockState`).
mod caps_lock {
    use super::c_char;

    type Port = u32;

    #[link(name = "IOKit", kind = "framework")]
    unsafe extern "C" {
        fn IOServiceMatching(name: *const c_char) -> *mut std::ffi::c_void;
        fn IOServiceGetMatchingService(main_port: Port, matching: *mut std::ffi::c_void) -> Port;
        fn IOServiceOpen(service: Port, owning_task: Port, kind: u32, connect: *mut Port) -> i32;
        fn IOServiceClose(connect: Port) -> i32;
        fn IOObjectRelease(object: Port) -> i32;
        fn IOHIDGetModifierLockState(handle: Port, selector: i32, state: *mut bool) -> i32;
        fn IOHIDSetModifierLockState(handle: Port, selector: i32, state: bool) -> i32;
    }

    unsafe extern "C" {
        static mach_task_self_: Port;
    }

    const IO_HID_PARAM_CONNECT_TYPE: u32 = 1;
    const IO_HID_CAPS_LOCK_STATE: i32 = 1;

    /// Runs `f` with an open connection, closed after.
    fn with<T>(f: impl FnOnce(Port) -> T) -> Option<T> {
        // SAFETY: a NUL-terminated class name; `IOServiceGetMatchingService` consumes the
        // dictionary; every port opened here is released before returning.
        unsafe {
            let service = IOServiceGetMatchingService(0, IOServiceMatching(c"IOHIDSystem".as_ptr()));
            if service == 0 {
                return None;
            }
            let mut connect: Port = 0;
            let opened = IOServiceOpen(service, mach_task_self_, IO_HID_PARAM_CONNECT_TYPE, &mut connect);
            IOObjectRelease(service);
            if opened != 0 || connect == 0 {
                return None;
            }
            let out = f(connect);
            IOServiceClose(connect);
            Some(out)
        }
    }

    pub fn get() -> bool {
        with(|c| {
            let mut on = false;
            // SAFETY: `c` is an open IOHIDSystem connection and `on` a valid out-pointer.
            unsafe { IOHIDGetModifierLockState(c, IO_HID_CAPS_LOCK_STATE, &mut on) };
            on
        })
        .unwrap_or(false)
    }

    pub fn set(on: bool) {
        // SAFETY: `c` is an open IOHIDSystem connection.
        with(|c| unsafe { IOHIDSetModifierLockState(c, IO_HID_CAPS_LOCK_STATE, on) });
    }
}
