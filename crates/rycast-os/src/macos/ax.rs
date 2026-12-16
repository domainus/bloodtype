//! The Accessibility API (`AXUIElement`): windows, menus and the selected text of other apps.
//! Every call needs Rycast trusted under System Settings → Privacy & Security → Accessibility.

use std::collections::HashSet;
use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use objc2_app_kit::{NSScreen, NSWorkspace};
use objc2_application_services::{AXError, AXIsProcessTrustedWithOptions, AXUIElement, AXValue, AXValueType};
use objc2_core_foundation::{CFArray, CFBoolean, CFDictionary, CFNumber, CFRetained, CFString, CFType, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{CGDisplayBounds, CGGetActiveDisplayList};

use crate::ax::{Accessibility, MenuItem, MenuShortcut, Placement, Rect, Screen, WindowInfo, WindowRef};
use crate::{OsError, OsResult};

pub struct Ax;

// A menu walk's limits, after `Tinycast/Features/MenuSearch/Model/MenuSnapshotPolicy.swift` and
// `Service/AXMenuAccess.swift`. Safari's bar holds ~2,800 items, so the limit keeps big bars whole.
const MENU_LIMIT: usize = 4000;
/// Levels of elements (an item and its menu are two), so about ten nested submenus.
const MENU_DEPTH: usize = 20;
/// One History-like submenu can't fill the listing: each adds this many items at most.
const SUBMENU_LIMIT: usize = 200;
/// One budget for the whole walk: a huge or hung bar comes back cut short, not late.
const MENU_BUDGET: Duration = Duration::from_secs(1);
/// Per element, so one app that stops answering can't hold the walk for the default 6 s.
const MESSAGING_TIMEOUT: f32 = 0.2;

fn denied() -> OsError {
    OsError::Denied("Rycast needs Accessibility access: System Settings → Privacy & Security → Accessibility".into())
}

fn key(name: &str) -> CFRetained<CFString> {
    CFString::from_str(name)
}

/// The value of `attr` on `el`, retained.
fn attr(el: &AXUIElement, attr: &str) -> Option<CFRetained<CFType>> {
    let mut out: *const CFType = std::ptr::null();
    // SAFETY: `out` is a valid out-pointer; on success it holds a +1 reference we adopt.
    let err = unsafe { el.copy_attribute_value(&key(attr), NonNull::from(&mut out)) };
    if err != AXError::Success {
        return None;
    }
    // SAFETY: a copied (+1) CF object, as the Copy rule says.
    NonNull::new(out.cast_mut()).map(|p| unsafe { CFRetained::from_raw(p) })
}

fn string(el: &AXUIElement, name: &str) -> Option<String> {
    attr(el, name)?.downcast_ref::<CFString>().map(|s| s.to_string())
}

fn boolean(el: &AXUIElement, name: &str) -> Option<bool> {
    attr(el, name)?.downcast_ref::<CFBoolean>().map(CFBoolean::as_bool)
}

fn number(el: &AXUIElement, name: &str) -> Option<i64> {
    attr(el, name)?.downcast_ref::<CFNumber>()?.as_i64()
}

/// The actions `el` takes (`AXPress`, `AXCancel`).
fn actions(el: &AXUIElement) -> Vec<String> {
    let mut out: *const CFArray = std::ptr::null();
    // SAFETY: `out` is a valid out-pointer; on success it holds a +1 array we adopt.
    if unsafe { el.copy_action_names(NonNull::from(&mut out)) } != AXError::Success {
        return Vec::new();
    }
    // SAFETY: a copied (+1) CF array, as the Copy rule says.
    let Some(array) = NonNull::new(out.cast_mut()).map(|p| unsafe { CFRetained::from_raw(p) }) else { return Vec::new() };
    (0..array.count())
        .filter_map(|i| {
            // SAFETY: `i` is in bounds; the array holds CFStrings, read before it goes away.
            let ptr = unsafe { array.value_at_index(i) };
            let ptr = NonNull::new(ptr.cast_mut())?.cast::<CFType>();
            // SAFETY: a live element of the array.
            let item: CFRetained<CFType> = unsafe { CFRetained::retain(ptr) };
            item.downcast_ref::<CFString>().map(|s| s.to_string())
        })
        .collect()
}

fn with_timeout(el: &AXUIElement) {
    // SAFETY: a valid element; a failure only leaves the default timeout.
    let _ = unsafe { el.set_messaging_timeout(MESSAGING_TIMEOUT) };
}

/// The title of a menu element, if it has one worth showing.
fn title(el: &AXUIElement) -> Option<String> {
    string(el, "AXTitle").map(|t| t.trim().to_owned()).filter(|t| !t.is_empty())
}

/// The elements in an array-valued attribute (`AXWindows`, `AXChildren`).
fn elements(el: &AXUIElement, name: &str) -> Vec<CFRetained<AXUIElement>> {
    let Some(value) = attr(el, name) else { return Vec::new() };
    let Some(array) = value.downcast_ref::<CFArray>() else { return Vec::new() };
    (0..array.count())
        .filter_map(|i| {
            // SAFETY: `i` is in bounds; the array holds CF objects, retained below before the
            // array can go away.
            let ptr = unsafe { array.value_at_index(i) };
            let ptr = NonNull::new(ptr.cast_mut())?.cast::<CFType>();
            // SAFETY: a live element of the array.
            let item: CFRetained<CFType> = unsafe { CFRetained::retain(ptr) };
            item.downcast::<AXUIElement>().ok()
        })
        .collect()
}

fn ax_value<T: Default>(el: &AXUIElement, name: &str, kind: AXValueType) -> Option<T> {
    let value = attr(el, name)?;
    let value = value.downcast_ref::<AXValue>()?;
    let mut out = T::default();
    // SAFETY: `out` matches `kind` (CGPoint for AXPosition, CGSize for AXSize).
    let ok = unsafe { value.value(kind, NonNull::from(&mut out).cast::<c_void>()) };
    ok.then_some(out)
}

fn set_value<T>(el: &AXUIElement, name: &str, kind: AXValueType, mut v: T) -> OsResult<()> {
    // SAFETY: `v` matches `kind`, and AXValueCreate copies it.
    let value = unsafe { AXValue::new(kind, NonNull::from(&mut v).cast::<c_void>()) }.ok_or_else(|| OsError::Failed("AXValueCreate failed".into()))?;
    let value: &CFType = &value;
    // SAFETY: a valid element, attribute name and value.
    check(unsafe { el.set_attribute_value(&key(name), value) })
}

fn check(err: AXError) -> OsResult<()> {
    match err {
        AXError::Success => Ok(()),
        AXError::APIDisabled => Err(denied()),
        e => Err(OsError::Failed(format!("accessibility error {}", e.0))),
    }
}

fn press(el: &AXUIElement, action: &str) -> OsResult<()> {
    // SAFETY: a valid element and action name.
    check(unsafe { el.perform_action(&key(action)) })
}

fn application(pid: i32) -> CFRetained<AXUIElement> {
    // SAFETY: any pid is accepted; an unknown one yields an element whose calls fail.
    unsafe { AXUIElement::new_application(pid) }
}

/// The window `target` names: by its window-server number while that still finds it (a list
/// reorders as windows come forward), else by its place in the app's list.
fn window(target: WindowRef) -> OsResult<CFRetained<AXUIElement>> {
    let windows = elements(&application(target.pid), "AXWindows");
    let by_id = target.id.and_then(|id| windows.iter().position(|w| window_id(w) == Some(id)));
    let index = by_id.unwrap_or(target.index);
    windows.into_iter().nth(index).ok_or_else(|| OsError::Failed(format!("window {} of process {} is gone", target.index, target.pid)))
}

/// Per element: the app's and each window's own, as AX never inherits it.
const WINDOW_TIMEOUT: f32 = 1.0;
/// Slack when checking whether an app took the frame asked for.
const CLAMP_TOLERANCE: f64 = 2.0;

fn set_timeout(el: &AXUIElement, seconds: f32) {
    // SAFETY: a valid element; a failure only leaves the default timeout.
    let _ = unsafe { el.set_messaging_timeout(seconds) };
}

fn info(pid: i32, index: usize, app: &str, w: &AXUIElement) -> WindowInfo {
    WindowInfo {
        pid,
        index,
        id: window_id(w),
        app: app.to_owned(),
        title: string(w, "AXTitle").unwrap_or_default(),
        frame: frame(w).unwrap_or_default(),
        minimized: boolean(w, "AXMinimized").unwrap_or(false),
        fullscreen: fullscreen(w).unwrap_or(false),
    }
}

fn frame(w: &AXUIElement) -> Option<Rect> {
    let origin: CGPoint = ax_value(w, "AXPosition", AXValueType::CGPoint)?;
    let size: CGSize = ax_value(w, "AXSize", AXValueType::CGSize)?;
    Some(Rect { x: origin.x, y: origin.y, w: size.width, h: size.height })
}

/// `None` when the window doesn't answer, as a busy app mid-transition often doesn't.
fn fullscreen(w: &AXUIElement) -> Option<bool> {
    boolean(w, "AXFullScreen")
}

/// A real window: not a sheet or popover, not minimized, and it reports where it is
/// (Tinycast's `AXWindowAccess.isEligible`).
fn eligible(w: &AXUIElement) -> bool {
    string(w, "AXRole").as_deref() == Some("AXWindow") && boolean(w, "AXMinimized") != Some(true) && frame(w).is_some()
}

fn settable(el: &AXUIElement, name: &str) -> bool {
    let mut out: u8 = 0;
    // SAFETY: a valid element and attribute; `out` is a valid out-pointer.
    let err = unsafe { el.is_attribute_settable(&key(name), NonNull::from(&mut out)) };
    err == AXError::Success && out != 0
}

fn set_position(w: &AXUIElement, r: Rect) -> OsResult<()> {
    set_value(w, "AXPosition", AXValueType::CGPoint, CGPoint { x: r.x, y: r.y })
}

fn set_size(w: &AXUIElement, r: Rect) -> OsResult<()> {
    set_value(w, "AXSize", AXValueType::CGSize, CGSize { width: r.w, height: r.h })
}

/// Size, position, size: whichever single order is picked is wrong one way (growing first fails
/// when the source display is smaller than the size, shrinking first leaves a cross-display move
/// shrunk); one of the two size writes is always a no-op. Then one read-back, and at most one
/// correction: never a loop, which only makes a window that fights back jitter.
fn write(w: &AXUIElement, p: Placement, current: Rect, fits: impl Fn(Rect) -> Rect) -> OsResult<Rect> {
    let target = p.frame;
    set_size(w, target).ok();
    if let Err(e) = set_position(w, target) {
        // Roll the shrink back: nothing visibly moved.
        set_size(w, current).ok();
        return Err(e);
    }
    set_size(w, target).ok();
    let Some(mut actual) = frame(w) else { return Ok(target) };
    // The second resize can shift the origin: some apps keep a different corner still.
    if (actual.x - target.x).abs() > CLAMP_TOLERANCE || (actual.y - target.y).abs() > CLAMP_TOLERANCE {
        set_position(w, target).ok();
        actual = frame(w).unwrap_or(actual);
    }
    // A minimum size the app keeps (AX has no attribute for it): re-seat once per the anchor.
    if actual.w > target.w + CLAMP_TOLERANCE || actual.h > target.h + CLAMP_TOLERANCE {
        set_position(w, fits(p.anchor.place(actual.w, actual.h, target))).ok();
        actual = frame(w).unwrap_or(actual);
    }
    Ok(actual)
}

/// Some apps animate or reinterpret frame writes while `AXEnhancedUserInterface` is on, so it is
/// off for the writes and back on after; never while VoiceOver runs, which needs it. Tinycast
/// calls this inherited and unverified on macOS 26 (its window-management.md): drop it if a
/// stock Electron app tiles right without it.
fn suppress_enhanced_ui(app: &AXUIElement) -> impl FnOnce() + '_ {
    let on = !NSWorkspace::sharedWorkspace().isVoiceOverEnabled() && boolean(app, "AXEnhancedUserInterface") == Some(true);
    let set = move |value: bool| {
        let value: &CFType = CFBoolean::new(value);
        // SAFETY: a valid element, attribute and CFBoolean.
        let _ = unsafe { app.set_attribute_value(&key("AXEnhancedUserInterface"), value) };
    };
    if on {
        set(false);
    }
    move || {
        if on {
            set(true);
        }
    }
}

/// Waits for a window to say it reached `on` after a write that reported failure: every 100 ms
/// for 2 s, each read allowed 0.5 s (an app mid-animation answers slowly). An unanswered read
/// counts as not yet.
fn confirm_fullscreen(w: &AXUIElement, on: bool) -> OsResult<()> {
    set_timeout(w, 0.5);
    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline {
        if fullscreen(w) == Some(on) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err(OsError::Failed(format!("the window didn't {} fullscreen", if on { "enter" } else { "leave" })))
}

/// The window server's number for a window, through the private `_AXUIElementGetWindow`,
/// looked up at run time so a macOS without it gets `None`, never a crash (as Tinycast's
/// `AXWindowAccess.windowID`).
fn window_id(w: &AXUIElement) -> Option<u32> {
    type GetWindow = unsafe extern "C" fn(*const AXUIElement, *mut u32) -> AXError;
    static SYMBOL: OnceLock<usize> = OnceLock::new();
    // SAFETY: dlsym on the process's own image with a NUL-terminated name.
    let addr = *SYMBOL.get_or_init(|| unsafe { libc::dlsym(libc::RTLD_DEFAULT, c"_AXUIElementGetWindow".as_ptr()) } as usize);
    if addr == 0 {
        return None;
    }
    // SAFETY: the symbol has this signature on every macOS that exports it.
    let get: GetWindow = unsafe { std::mem::transmute::<usize, GetWindow>(addr) };
    let mut id = 0u32;
    // SAFETY: a valid element and out-pointer.
    let err = unsafe { get(w, &mut id) };
    (err == AXError::Success && id != 0).then_some(id)
}

/// Each screen's whole and usable frames from AppKit, flipped into AX space: Cocoa measures up
/// from the bottom of the main display, so the flip is anchored on that display's height, never
/// the screen's own (Tinycast's `AXScreens.AXGeometry`: getting that wrong is invisible on one
/// monitor and wrong on every mixed-size setup). `NSScreen` is main-thread only.
fn visible_frames() -> Vec<(Rect, Rect)> {
    dispatch2::run_on_main(|mtm| {
        let screens = NSScreen::screens(mtm);
        let Some(main_height) = screens.iter().next().map(|s| s.frame().size.height) else { return Vec::new() };
        let flip = |r: CGRect| Rect { x: r.origin.x, y: main_height - (r.origin.y + r.size.height), w: r.size.width, h: r.size.height };
        screens.iter().map(|s| (flip(s.frame()), flip(s.visibleFrame()))).collect()
    })
}

impl Ax {
    fn require(&self) -> OsResult<()> {
        if self.trusted(false) { Ok(()) } else { Err(denied()) }
    }
}

impl Accessibility for Ax {
    fn trusted(&self, prompt: bool) -> bool {
        if !prompt {
            // SAFETY: a null options dictionary is allowed.
            return unsafe { AXIsProcessTrustedWithOptions(None) };
        }
        let k = key("AXTrustedCheckOptionPrompt");
        let dict = CFDictionary::<CFString, CFBoolean>::from_slices(&[&*k], &[CFBoolean::new(true)]);
        // SAFETY: a dictionary with the documented key and a CFBoolean value.
        unsafe { AXIsProcessTrustedWithOptions(Some(dict.as_opaque())) }
    }

    #[allow(clippy::disallowed_methods)] // Below the app's door (shell/opens.rs): only the Accessibility notice's own button reaches it.
    fn open_settings(&self) -> OsResult<()> {
        // macOS lists an app under Accessibility only once it has asked with the prompt option;
        // the system's own prompt shows the first time only.
        self.trusted(true);
        crate::process::open("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")
    }

    fn windows(&self, pid: Option<i32>) -> OsResult<Vec<WindowInfo>> {
        self.require()?;
        let input = super::Synth;
        let apps: Vec<(i32, String)> = match pid {
            Some(pid) => vec![(pid, String::new())],
            None => crate::input::Input::running(&input).into_iter().map(|(p, n, _)| (p, n)).collect(),
        };
        let mut out = Vec::new();
        for (pid, name) in apps {
            let app = application(pid);
            let name = if name.is_empty() { string(&app, "AXTitle").unwrap_or_default() } else { name };
            for (index, w) in elements(&app, "AXWindows").into_iter().enumerate() {
                out.push(info(pid, index, &name, &w));
            }
        }
        Ok(out)
    }

    fn focused_window(&self, pid: i32) -> OsResult<Option<WindowInfo>> {
        self.require()?;
        let app = application(pid);
        // A hung app must not hold the caller for AX's default 6 s (Tinycast's
        // `AXWindowAccess.messagingTimeout`).
        set_timeout(&app, WINDOW_TIMEOUT);
        let windows = elements(&app, "AXWindows");
        // `Tinycast/Features/WindowManagement/Service/AXWindowAccess.swift` `targetWindow`.
        let target = ["AXFocusedWindow", "AXMainWindow"]
            .into_iter()
            .filter_map(|name| attr(&app, name).and_then(|w| w.downcast::<AXUIElement>().ok()))
            .find(|w| eligible(w))
            .or_else(|| windows.iter().find(|w| eligible(w)).cloned());
        let Some(target) = target else { return Ok(None) };
        let same = |w: &CFRetained<AXUIElement>| -> bool {
            let (a, b): (&CFType, &CFType) = (w, &target);
            a == b
        };
        let Some(index) = windows.iter().position(same) else { return Ok(None) };
        let name = string(&app, "AXTitle").unwrap_or_default();
        Ok(Some(info(pid, index, &name, &target)))
    }

    fn focus(&self, target: WindowRef) -> OsResult<()> {
        self.require()?;
        let (pid, w) = (target.pid, window(target)?);
        if boolean(&w, "AXMinimized") == Some(true) {
            let no: &CFType = CFBoolean::new(false);
            // SAFETY: a valid element, attribute and CFBoolean.
            check(unsafe { w.set_attribute_value(&key("AXMinimized"), no) })?;
        }
        press(&w, "AXRaise")?;
        crate::input::Input::activate(&super::Synth, pid)
    }

    /// Tinycast's one write sequence (`Tinycast/Features/WindowManagement/Service/AXWindowAccess.swift`
    /// `write`, documented in its `docs/features/window-management.md#applying-a-placement`).
    fn place(&self, target: WindowRef, p: Placement) -> OsResult<Rect> {
        self.require()?;
        let app = application(target.pid);
        set_timeout(&app, WINDOW_TIMEOUT);
        let w = window(target)?;
        // Per element, never inherited from the app's.
        set_timeout(&w, WINDOW_TIMEOUT);
        let current = frame(&w).ok_or_else(|| OsError::Failed("that window has no position or size".into()))?;
        // Checked before any write, so a window that can't move is left untouched.
        if !settable(&w, "AXPosition") {
            return Err(OsError::Failed("that window can't be moved".into()));
        }
        let fits = |r: Rect| p.within.map_or(r, |b| r.clamped(b)).rounded();
        if !p.resize || !settable(&w, "AXSize") {
            // Move only: its own size, placed in the slot per the anchor.
            let slot = fits(p.anchor.place(current.w, current.h, p.frame));
            set_position(&w, slot)?;
            return Ok(frame(&w).unwrap_or(slot));
        }
        let restore = suppress_enhanced_ui(&app);
        let landed = write(&w, p, current, fits);
        restore();
        landed
    }

    fn set_fullscreen(&self, target: WindowRef, on: bool) -> OsResult<()> {
        self.require()?;
        let w = window(target)?;
        set_timeout(&w, WINDOW_TIMEOUT);
        if fullscreen(&w) == Some(on) {
            return Ok(());
        }
        // `AXFullScreen` (undocumented), else the green button (Tinycast's `requestFullScreen`).
        if settable(&w, "AXFullScreen") {
            let value: &CFType = CFBoolean::new(on);
            // SAFETY: a valid element, attribute and CFBoolean.
            let sent = unsafe { w.set_attribute_value(&key("AXFullScreen"), value) };
            if sent == AXError::Success {
                return Ok(());
            }
            // A failed write may still flip the window, so it is confirmed, and never followed
            // by a button press that would flip it back.
            return confirm_fullscreen(&w, on);
        }
        let button = attr(&w, "AXFullScreenButton").and_then(|b| b.downcast::<AXUIElement>().ok()).ok_or_else(|| OsError::Failed("that window can't go fullscreen".into()))?;
        press(&button, "AXPress")
    }

    fn screens(&self) -> OsResult<Vec<Screen>> {
        let mut ids = [0u32; 16];
        let mut count = 0u32;
        // SAFETY: `ids` holds 16 entries and `count` is a valid out-pointer.
        let err = unsafe { CGGetActiveDisplayList(16, ids.as_mut_ptr(), &mut count) };
        if err.0 != 0 {
            return Err(OsError::Failed(format!("CGGetActiveDisplayList error {}", err.0)));
        }
        let visible = visible_frames();
        Ok(ids[..count as usize]
            .iter()
            .map(|&id| {
                // Core Graphics already measures from the main display's top-left, +y down: the
                // space AX gives window frames in.
                let b: CGRect = CGDisplayBounds(id);
                let frame = Rect { x: b.origin.x, y: b.origin.y, w: b.size.width, h: b.size.height };
                // AppKit has the usable area; its screen with the same frame is this display.
                let usable = visible.iter().find(|(f, _)| f.near(frame, 1.0)).map_or(frame, |(_, v)| *v);
                Screen { id, frame, visible: usable }
            })
            .collect())
    }

    fn menus(&self, pid: i32) -> OsResult<Vec<MenuItem>> {
        self.require()?;
        let app = application(pid);
        with_timeout(&app);
        let bar = menu_bar(&app)?;
        let mut walk = Walk { deadline: Instant::now() + MENU_BUDGET, seen: HashSet::new(), out: Vec::new() };
        // The Apple menu is always the bar's first item (its title is localised), the same in
        // every app.
        walk.nodes(elements(&bar, "AXChildren").into_iter().skip(1).collect(), &[], 0);
        Ok(walk.out)
    }

    fn press_menu(&self, pid: i32, path: &[String]) -> OsResult<()> {
        self.require()?;
        let app = application(pid);
        with_timeout(&app);
        let bar = menu_bar(&app)?;
        let missing = || OsError::Failed(format!("no menu item `{}`: the menu changed, search again", path.join(" → ")));
        let (leaf, trail) = path.split_last().ok_or_else(missing)?;
        let item = resolve(elements(&bar, "AXChildren"), &[], trail, leaf).ok_or_else(missing)?;
        if boolean(&item, "AXEnabled") == Some(false) {
            return Err(OsError::Failed(format!("`{}` is disabled right now", path.join(" → "))));
        }
        // The press acts on the app's key window, so the app comes forward first, as
        // Tinycast's `MenuSearchCoordinator.activate` does; an app that won't still gets the press.
        crate::input::Input::activate(&super::Synth, pid).ok();
        press(&item, "AXPress")
    }

    fn selected_text(&self) -> OsResult<String> {
        self.require()?;
        // SAFETY: always valid.
        let system = unsafe { AXUIElement::new_system_wide() };
        let focused = attr(&system, "AXFocusedUIElement").and_then(|f| f.downcast::<AXUIElement>().ok()).ok_or_else(|| OsError::Failed("nothing is focused".into()))?;
        Ok(string(&focused, "AXSelectedText").unwrap_or_default())
    }
}

fn menu_bar(app: &AXUIElement) -> OsResult<CFRetained<AXUIElement>> {
    attr(app, "AXMenuBar").and_then(|b| b.downcast::<AXUIElement>().ok()).ok_or_else(|| OsError::Failed("that app has no menu bar".into()))
}

/// A walk of a menu bar, element by element: a menu-bar item holds an untitled `AXMenu`, which
/// holds items, any of which may hold a menu of its own. A titled element with children adds its
/// title to the path; one without children is an item.
struct Walk {
    deadline: Instant,
    /// Real menus repeat an exact path; each path is listed once.
    seen: HashSet<Vec<String>>,
    out: Vec<MenuItem>,
}

impl Walk {
    fn nodes(&mut self, nodes: Vec<CFRetained<AXUIElement>>, trail: &[String], depth: usize) {
        if depth >= MENU_DEPTH {
            return;
        }
        let mut leaves = 0;
        for node in nodes {
            if self.out.len() >= MENU_LIMIT || Instant::now() >= self.deadline {
                return;
            }
            with_timeout(&node);
            let children = elements(&node, "AXChildren");
            if !children.is_empty() {
                let mut sub = trail.to_vec();
                sub.extend(title(&node));
                self.nodes(children, &sub, depth + 1);
                continue;
            }
            // The cap counts a menu's own items, never what its submenus hold; the bar itself
            // is no submenu.
            if depth > 0 && leaves >= SUBMENU_LIMIT {
                continue;
            }
            // Separators have no title; hidden items and ones that can't be pressed (a
            // collapsed submenu, a label) aren't listed.
            let Some(name) = title(&node) else { continue };
            if boolean(&node, "AXHidden") == Some(true) || !actions(&node).iter().any(|a| a == "AXPress") {
                continue;
            }
            let mut path = trail.to_vec();
            path.push(name);
            if !self.seen.insert(path.clone()) {
                continue;
            }
            leaves += 1;
            let modifiers = number(&node, "AXMenuItemCmdModifiers").unwrap_or(0);
            let shortcut = match string(&node, "AXMenuItemCmdChar") {
                Some(c) if !c.trim().is_empty() => MenuShortcut::from_char(&c, modifiers),
                _ => number(&node, "AXMenuItemCmdGlyph").and_then(|g| MenuShortcut::from_glyph(g, modifiers)),
            };
            self.out.push(MenuItem { path, enabled: boolean(&node, "AXEnabled").unwrap_or(true), shortcut });
        }
    }
}

/// The item at `trail` → `leaf`, found the way [`Walk`] lists it, so a listed row always
/// resolves while the menu is unchanged (after Tinycast's `AXMenuAccess.resolveLeaf`).
fn resolve(nodes: Vec<CFRetained<AXUIElement>>, trail: &[String], path: &[String], leaf: &str) -> Option<CFRetained<AXUIElement>> {
    for node in nodes {
        with_timeout(&node);
        let name = title(&node);
        let children = elements(&node, "AXChildren");
        if children.is_empty() {
            if trail == path && name.as_deref() == Some(leaf) {
                return Some(node);
            }
            continue;
        }
        let mut sub = trail.to_vec();
        sub.extend(name);
        if !path.starts_with(&sub) {
            continue;
        }
        if let Some(found) = resolve(children, &sub, path, leaf) {
            return Some(found);
        }
    }
    None
}
