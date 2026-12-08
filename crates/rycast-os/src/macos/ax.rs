//! The Accessibility API (`AXUIElement`): windows, menus and the selected text of other apps.
//! Every call needs Rycast trusted under System Settings → Privacy & Security → Accessibility.

use std::ffi::c_void;
use std::ptr::NonNull;

use objc2_application_services::{AXError, AXIsProcessTrustedWithOptions, AXUIElement, AXValue, AXValueType};
use objc2_core_foundation::{CFArray, CFBoolean, CFDictionary, CFRetained, CFString, CFType, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{CGDisplayBounds, CGGetActiveDisplayList};

use crate::ax::{Accessibility, MenuItem, Rect, WindowInfo};
use crate::{OsError, OsResult};

pub struct Ax;

/// The most menu items one listing walks, so a pathological app can't stall the worker.
const MENU_LIMIT: usize = 3000;
const MENU_DEPTH: usize = 5;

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
        let bar = attr(&application(pid), "AXMenuBar").and_then(|b| b.downcast::<AXUIElement>().ok()).ok_or_else(|| OsError::Failed("that app has no menu bar".into()))?;
        let mut out = Vec::new();
        // Skip the Apple menu: it is the same in every app.
        for top in elements(&bar, "AXChildren").into_iter().skip(1) {
            let title = string(&top, "AXTitle").unwrap_or_default();
            for menu in elements(&top, "AXChildren") {
                walk(&menu, vec![title.clone()], 1, &mut out);
            }
        }
        Ok(out)
    }

    fn press_menu(&self, pid: i32, path: &[String]) -> OsResult<()> {
        self.require()?;
        let mut level = attr(&application(pid), "AXMenuBar").and_then(|b| b.downcast::<AXUIElement>().ok()).ok_or_else(|| OsError::Failed("that app has no menu bar".into()))?;
        for (i, title) in path.iter().enumerate() {
            let candidates: Vec<_> = if i == 0 { elements(&level, "AXChildren") } else { elements(&level, "AXChildren").into_iter().flat_map(|m| elements(&m, "AXChildren")).collect() };
            level = candidates.into_iter().find(|c| string(c, "AXTitle").as_deref() == Some(title)).ok_or_else(|| OsError::Failed(format!("no menu item `{}`", path[..=i].join(" → "))))?;
        }
        press(&level, "AXPress")
    }

    fn selected_text(&self) -> OsResult<String> {
        self.require()?;
        // SAFETY: always valid.
        let system = unsafe { AXUIElement::new_system_wide() };
        let focused = attr(&system, "AXFocusedUIElement").and_then(|f| f.downcast::<AXUIElement>().ok()).ok_or_else(|| OsError::Failed("nothing is focused".into()))?;
        Ok(string(&focused, "AXSelectedText").unwrap_or_default())
    }
}

/// Collects the items of one open menu (`menu` is an `AXMenu`), recursing into submenus.
fn walk(menu: &AXUIElement, path: Vec<String>, depth: usize, out: &mut Vec<MenuItem>) {
    if depth > MENU_DEPTH {
        return;
    }
    for item in elements(menu, "AXChildren") {
        if out.len() >= MENU_LIMIT {
            return;
        }
        let Some(title) = string(&item, "AXTitle").filter(|t| !t.is_empty()) else { continue };
        let mut here = path.clone();
        here.push(title);
        let submenus = elements(&item, "AXChildren");
        if submenus.is_empty() {
            let shortcut = string(&item, "AXMenuItemCmdChar").filter(|c| !c.trim().is_empty()).map(|c| format!("⌘{c}"));
            out.push(MenuItem { path: here, enabled: boolean(&item, "AXEnabled").unwrap_or(true), shortcut });
        } else {
            for sub in submenus {
                walk(&sub, here.clone(), depth + 1, out);
            }
        }
    }
}
