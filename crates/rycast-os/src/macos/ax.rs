//! The Accessibility API (`AXUIElement`): windows, menus and the selected text of other apps.
//! Every call needs Rycast trusted under System Settings → Privacy & Security → Accessibility.

use std::collections::HashSet;
use std::ffi::c_void;
use std::ptr::NonNull;
use std::time::{Duration, Instant};

use objc2_application_services::{AXError, AXIsProcessTrustedWithOptions, AXUIElement, AXValue, AXValueType};
use objc2_core_foundation::{CFArray, CFBoolean, CFDictionary, CFNumber, CFRetained, CFString, CFType, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{CGDisplayBounds, CGGetActiveDisplayList};

use crate::ax::{Accessibility, MenuItem, MenuShortcut, Rect, WindowInfo};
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

fn window(pid: i32, index: usize) -> OsResult<CFRetained<AXUIElement>> {
    elements(&application(pid), "AXWindows").into_iter().nth(index).ok_or_else(|| OsError::Failed(format!("window {index} of process {pid} is gone")))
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
                let origin: CGPoint = ax_value(&w, "AXPosition", AXValueType::CGPoint).unwrap_or_default();
                let size: CGSize = ax_value(&w, "AXSize", AXValueType::CGSize).unwrap_or_default();
                out.push(WindowInfo {
                    pid,
                    index,
                    app: name.clone(),
                    title: string(&w, "AXTitle").unwrap_or_default(),
                    frame: Rect { x: origin.x, y: origin.y, w: size.width, h: size.height },
                    minimized: boolean(&w, "AXMinimized").unwrap_or(false),
                });
            }
        }
        Ok(out)
    }

    fn focus(&self, pid: i32, index: usize) -> OsResult<()> {
        self.require()?;
        let w = window(pid, index)?;
        if boolean(&w, "AXMinimized") == Some(true) {
            let no: &CFType = CFBoolean::new(false);
            // SAFETY: a valid element, attribute and CFBoolean.
            check(unsafe { w.set_attribute_value(&key("AXMinimized"), no) })?;
        }
        press(&w, "AXRaise")?;
        crate::input::Input::activate(&super::Synth, pid)
    }

    fn set_frame(&self, pid: i32, index: usize, frame: Rect) -> OsResult<()> {
        self.require()?;
        let w = window(pid, index)?;
        let origin = CGPoint { x: frame.x, y: frame.y };
        // Position, size, position: a window clamped by the screen edge at its old position
        // lands where it was asked once it has its new size.
        set_value(&w, "AXPosition", AXValueType::CGPoint, origin)?;
        set_value(&w, "AXSize", AXValueType::CGSize, CGSize { width: frame.w, height: frame.h })?;
        set_value(&w, "AXPosition", AXValueType::CGPoint, origin)
    }

    fn screens(&self) -> OsResult<Vec<Rect>> {
        let mut ids = [0u32; 16];
        let mut count = 0u32;
        // SAFETY: `ids` holds 16 entries and `count` is a valid out-pointer.
        let err = unsafe { CGGetActiveDisplayList(16, ids.as_mut_ptr(), &mut count) };
        if err.0 != 0 {
            return Err(OsError::Failed(format!("CGGetActiveDisplayList error {}", err.0)));
        }
        Ok(ids[..count as usize]
            .iter()
            .map(|&id| {
                let b: CGRect = CGDisplayBounds(id);
                Rect { x: b.origin.x, y: b.origin.y, w: b.size.width, h: b.size.height }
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
