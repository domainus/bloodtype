//! Core Graphics events: synthetic key chords, and the listen-only event tap behind text
//! expansion.

use std::ffi::c_void;
use std::ptr::NonNull;

use objc2_core_foundation::{CFMachPort, CFRetained, CFRunLoop, kCFRunLoopCommonModes};
use objc2_core_graphics::{
    CGEvent, CGEventField, CGEventFlags, CGEventMask, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement,
    CGEventTapProxy, CGEventType,
};

use crate::keys::{KeyMonitor, MonitorHandle, Stroke};
use crate::{OsError, OsResult};

/// US-layout virtual key codes (`kVK_ANSI_V`, `kVK_Delete`). ⌘V is matched by key code, not
/// character, by every app, whatever the keyboard layout.
pub const KEY_V: u16 = 9;
pub const KEY_DELETE: u16 = 51;
pub const KEY_LEFT: u16 = 123;
pub const COMMAND: u64 = CGEventFlags::MaskCommand.0;

/// Presses and releases `key` with `flags` held, through the HID event tap.
pub fn chord(key: u16, flags: u64) -> OsResult<()> {
    for down in [true, false] {
        let event = CGEvent::new_keyboard_event(None, key, down).ok_or_else(|| OsError::Failed("can't create a key event".into()))?;
        CGEvent::set_flags(Some(&event), CGEventFlags(flags));
        CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
    }
    Ok(())
}

pub struct Tap;

/// The run loop the tap's thread runs; stopping it ends the thread.
struct Running(CFRetained<CFRunLoop>);

// SAFETY: `CFRunLoopStop` may be called from any thread; nothing else touches the run loop.
unsafe impl Send for Running {}

impl MonitorHandle for Running {}

impl Drop for Running {
    fn drop(&mut self) {
        self.0.stop();
    }
}

/// What the callback owns: the sink and the tap (to re-enable it after a timeout).
struct Context {
    sink: Box<dyn FnMut(Stroke) + Send>,
    port: Option<CFRetained<CFMachPort>>,
}

const KEY_DOWN: u64 = 1 << CGEventType::KeyDown.0;
const MOUSE_DOWN: u64 = (1 << CGEventType::LeftMouseDown.0) | (1 << CGEventType::RightMouseDown.0);

/// Key codes that move the caret or leave the field: Return, Tab, Escape, arrows, Home/End,
/// Page Up/Down, forward delete.
const BREAKS: [i64; 13] = [36, 48, 53, 123, 124, 125, 126, 115, 119, 116, 121, 117, 76];

impl KeyMonitor for Tap {
    fn start(&self, sink: Box<dyn FnMut(Stroke) + Send>) -> OsResult<Box<dyn MonitorHandle>> {
        let (tx, rx) = std::sync::mpsc::channel::<OsResult<Running>>();
        std::thread::Builder::new()
            .name("rycast-key-monitor".into())
            .spawn(move || {
                let ctx = Box::into_raw(Box::new(Context { sink, port: None }));
                // SAFETY: `callback` matches `CGEventTapCallBack`; `ctx` stays alive until the run
                // loop below returns, after which no callback can run.
                let port = unsafe {
                    CGEvent::tap_create(
                        CGEventTapLocation::HIDEventTap,
                        CGEventTapPlacement::HeadInsertEventTap,
                        CGEventTapOptions::ListenOnly,
                        CGEventMask::from(KEY_DOWN | MOUSE_DOWN),
                        Some(callback),
                        ctx.cast(),
                    )
                };
                let Some(port) = port else {
                    // SAFETY: never handed to a tap, so this is the only owner.
                    drop(unsafe { Box::from_raw(ctx) });
                    tx.send(Err(OsError::Denied(
                        "text expansion needs Rycast enabled under System Settings → Privacy & Security → Accessibility".into(),
                    )))
                    .ok();
                    return;
                };
                // SAFETY: no callback runs before the source is added to the run loop below.
                unsafe { (*ctx).port = Some(port.clone()) };
                let source = CFMachPort::new_run_loop_source(None, Some(&port), 0);
                let Some(run_loop) = CFRunLoop::current() else {
                    tx.send(Err(OsError::Failed("no run loop on the key monitor thread".into()))).ok();
                    return;
                };
                // SAFETY: a static CoreFoundation constant.
                let mode = unsafe { kCFRunLoopCommonModes };
                run_loop.add_source(source.as_deref(), mode);
                CGEvent::tap_enable(&port, true);
                tx.send(Ok(Running(run_loop))).ok();
                CFRunLoop::run();
                CGEvent::tap_enable(&port, false);
                // SAFETY: the run loop has stopped, so no callback holds `ctx` any more.
                drop(unsafe { Box::from_raw(ctx) });
            })
            .map_err(|e| OsError::Failed(e.to_string()))?;
        let running = rx.recv().map_err(|_| OsError::Failed("the key monitor thread stopped".into()))??;
        Ok(Box::new(running))
    }
}

unsafe extern "C-unwind" fn callback(_proxy: CGEventTapProxy, kind: CGEventType, event: NonNull<CGEvent>, info: *mut c_void) -> *mut CGEvent {
    // SAFETY: `info` is the `Context` the tap was created with, alive while the tap runs, and
    // only this thread's run loop calls back.
    let ctx = unsafe { &mut *info.cast::<Context>() };
    // SAFETY: Core Graphics passes a valid event for the duration of the callback.
    let ev = unsafe { event.as_ref() };
    match kind {
        CGEventType::TapDisabledByTimeout | CGEventType::TapDisabledByUserInput => {
            if let Some(port) = &ctx.port {
                CGEvent::tap_enable(port, true);
            }
        }
        CGEventType::KeyDown => {
            let flags = CGEvent::flags(Some(ev));
            let code = CGEvent::integer_value_field(Some(ev), CGEventField::KeyboardEventKeycode);
            let stroke = if flags.contains(CGEventFlags::MaskCommand) || flags.contains(CGEventFlags::MaskControl) {
                Stroke::Break
            } else if code == i64::from(KEY_DELETE) {
                Stroke::Backspace
            } else if BREAKS.contains(&code) {
                Stroke::Break
            } else {
                let mut buf = [0u16; 4];
                let mut len: std::os::raw::c_ulong = 0;
                // SAFETY: `buf` holds 4 UTF-16 units and `len` is a valid out-pointer.
                unsafe { CGEvent::keyboard_get_unicode_string(Some(ev), 4, &mut len, buf.as_mut_ptr()) };
                let text = String::from_utf16_lossy(&buf[..(len as usize).min(4)]);
                match text.chars().next() {
                    Some(c) if !c.is_control() => Stroke::Char(c),
                    _ => Stroke::Break,
                }
            };
            (ctx.sink)(stroke);
        }
        _ => (ctx.sink)(Stroke::Break),
    }
    event.as_ptr()
}
