//! The Mac's own changes for background tasks ([`crate::events`]): NSWorkspace's wake, sleep
//! and app notifications plus the screen-lock distributed notifications, IOKit's power-source
//! notification, and Network.framework's path monitor. All are pushed by the OS; nothing polls.

use std::ffi::{c_int, c_void};
use std::ptr::NonNull;
use std::sync::Arc;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSRunningApplication, NSWorkspace, NSWorkspaceApplicationKey, NSWorkspaceDidActivateApplicationNotification, NSWorkspaceDidLaunchApplicationNotification,
    NSWorkspaceDidTerminateApplicationNotification, NSWorkspaceDidWakeNotification, NSWorkspaceWillSleepNotification,
};
use objc2_core_foundation::{CFRetained, CFRunLoop, CFRunLoopSource, kCFRunLoopCommonModes};
use objc2_foundation::{NSArray, NSDictionary, NSDistributedNotificationCenter, NSNotification, NSNotificationCenter, NSNumber, NSOperationQueue, NSString};

use super::calendar::Observers;
use crate::events::{AppEvent, Events, Handle, Interface, Network, Power, SystemEvent};
use crate::{OsError, OsResult};

pub struct MacEvents;

type SystemSink = Arc<Box<dyn Fn(SystemEvent) + Send + Sync>>;

/// The app a workspace notification is about.
fn app_of(note: &NSNotification) -> Option<(String, String)> {
    let info = note.userInfo()?;
    // SAFETY: a constant NSString AppKit exports.
    let key = unsafe { NSWorkspaceApplicationKey };
    let app = info.objectForKey(key.as_ref())?.downcast::<NSRunningApplication>().ok()?;
    let bundle = app.bundleIdentifier().map(|s| s.to_string()).unwrap_or_default();
    let name = app.localizedName().map(|s| s.to_string()).unwrap_or_else(|| bundle.clone());
    Some((bundle, name))
}

impl Events for MacEvents {
    fn system(&self, sink: Box<dyn Fn(SystemEvent) + Send + Sync>) -> OsResult<Handle> {
        let sink: SystemSink = Arc::new(sink);
        let plain = |ev: SystemEvent, sink: SystemSink| RcBlock::new(move |_: NonNull<NSNotification>| sink(ev.clone()));
        let app = |change: AppEvent, sink: SystemSink| {
            RcBlock::new(move |note: NonNull<NSNotification>| {
                // SAFETY: the notification center hands the block a live notification.
                if let Some((bundle_id, name)) = app_of(unsafe { note.as_ref() }) {
                    sink(SystemEvent::App { change, bundle_id, name });
                }
            })
        };
        let mut tokens = Vec::new();
        // SAFETY: observers on the main queue for system notifications; the tokens are removed
        // when the handle drops.
        unsafe {
            let main = NSOperationQueue::mainQueue();
            let workspace = NSWorkspace::sharedWorkspace().notificationCenter();
            for (name, ev) in [(NSWorkspaceDidWakeNotification, SystemEvent::Wake), (NSWorkspaceWillSleepNotification, SystemEvent::Sleep)] {
                let token = workspace.addObserverForName_object_queue_usingBlock(Some(name), None, Some(&main), &plain(ev, sink.clone()));
                tokens.push((workspace.clone(), token));
            }
            for (name, change) in [
                (NSWorkspaceDidLaunchApplicationNotification, AppEvent::Launched),
                (NSWorkspaceDidTerminateApplicationNotification, AppEvent::Quit),
                (NSWorkspaceDidActivateApplicationNotification, AppEvent::Activated),
            ] {
                let token = workspace.addObserverForName_object_queue_usingBlock(Some(name), None, Some(&main), &app(change, sink.clone()));
                tokens.push((workspace.clone(), token));
            }
            // The screen lock has no public notification but these distributed ones, which
            // every lock-aware Mac app listens to.
            let distributed: Retained<NSNotificationCenter> = Retained::into_super(NSDistributedNotificationCenter::defaultCenter());
            for (name, ev) in [("com.apple.screenIsLocked", SystemEvent::Lock), ("com.apple.screenIsUnlocked", SystemEvent::Unlock)] {
                let name = NSString::from_str(name);
                let token = distributed.addObserverForName_object_queue_usingBlock(Some(&name), None, Some(&main), &plain(ev, sink.clone()));
                tokens.push((distributed.clone(), token));
            }
        }
        Ok(Box::new(Observers(tokens)))
    }

    fn power(&self, sink: Box<dyn Fn(Power) + Send + Sync>) -> OsResult<Handle> {
        let context = Box::into_raw(Box::new(sink));
        // SAFETY: the context outlives the source: the handle removes the source before freeing it.
        let source = unsafe { IOPSNotificationCreateRunLoopSource(power_changed, context.cast()) };
        let Some(source) = NonNull::new(source) else {
            // SAFETY: never handed to IOKit.
            drop(unsafe { Box::from_raw(context) });
            return Err(OsError::Failed("IOKit gave no power-source notification".into()));
        };
        // SAFETY: a +1 source from a Create function.
        let source = unsafe { CFRetained::from_raw(source) };
        let main = CFRunLoop::main().ok_or_else(|| OsError::Failed("no main run loop".into()))?;
        // SAFETY: reading a constant CoreFoundation exports.
        let modes = unsafe { kCFRunLoopCommonModes };
        main.add_source(Some(&source), modes);
        // SAFETY: the context is live; the first report gives the state as of now.
        unsafe { (*context)(read_power()) };
        Ok(Box::new(PowerWatch { source, context }))
    }

    fn network(&self, sink: Box<dyn Fn(Network) + Send + Sync>) -> OsResult<Handle> {
        // SAFETY: Network.framework's C API: a monitor with an update handler on the main queue,
        // cancelled and released when the handle drops. The block is copied by the monitor.
        unsafe {
            let monitor = nw_path_monitor_create();
            if monitor.is_null() {
                return Err(OsError::Failed("Network.framework gave no path monitor".into()));
            }
            let handler = RcBlock::new(move |path: *mut c_void| sink(read_network(path)));
            nw_path_monitor_set_update_handler(monitor, &handler);
            let queue: *const dispatch2::DispatchQueue = dispatch2::DispatchQueue::main();
            nw_path_monitor_set_queue(monitor, queue as *mut c_void);
            nw_path_monitor_start(monitor);
            Ok(Box::new(NetworkWatch(monitor)))
        }
    }
}

struct PowerWatch {
    source: CFRetained<CFRunLoopSource>,
    context: *mut Box<dyn Fn(Power) + Send + Sync>,
}

// SAFETY: the source is only removed from the main run loop, which CoreFoundation allows from
// any thread; the context is only freed after that.
unsafe impl Send for PowerWatch {}

impl Drop for PowerWatch {
    fn drop(&mut self) {
        if let Some(main) = CFRunLoop::main() {
            // SAFETY: reading a constant CoreFoundation exports.
            let modes = unsafe { kCFRunLoopCommonModes };
            main.remove_source(Some(&self.source), modes);
        }
        self.source.invalidate();
        // SAFETY: the source can no longer call back, so the context is ours again.
        drop(unsafe { Box::from_raw(self.context) });
    }
}

struct NetworkWatch(*mut c_void);

// SAFETY: nw objects are thread-safe; the pointer is only cancelled and released.
unsafe impl Send for NetworkWatch {}

impl Drop for NetworkWatch {
    fn drop(&mut self) {
        // SAFETY: the monitor this handle created.
        unsafe {
            nw_path_monitor_cancel(self.0);
            nw_release(self.0);
        }
    }
}

extern "C" fn power_changed(context: *mut c_void) {
    // SAFETY: the context PowerWatch keeps alive until the source is removed.
    let sink = unsafe { &*(context as *const Box<dyn Fn(Power) + Send + Sync>) };
    sink(read_power());
}

/// The power sources as of now: whether the Mac runs on battery, and the internal battery.
fn read_power() -> Power {
    let mut power = Power { on_battery: false, level: None, charging: false };
    // SAFETY: IOKit's power-source API; Copy results are released below, Get results borrowed.
    unsafe {
        let blob = IOPSCopyPowerSourcesInfo();
        if blob.is_null() {
            return power;
        }
        let providing = IOPSGetProvidingPowerSourceType(blob);
        if let Some(kind) = (providing as *const NSString).as_ref() {
            power.on_battery = kind.to_string() == "Battery Power";
        }
        let list = IOPSCopyPowerSourcesList(blob);
        if let Some(sources) = (list as *const NSArray).as_ref() {
            for ps in sources.iter() {
                let desc = IOPSGetPowerSourceDescription(blob, Retained::as_ptr(&ps).cast());
                let Some(desc) = (desc as *const NSDictionary).as_ref() else { continue };
                let get = |key: &str| desc.objectForKey(NSString::from_str(key).as_ref());
                let is_battery = get("Type").and_then(|t| t.downcast::<NSString>().ok()).is_some_and(|t| t.to_string() == "InternalBattery");
                if !is_battery {
                    continue;
                }
                let number = |key: &str| get(key).and_then(|n| n.downcast::<NSNumber>().ok()).map(|n| n.intValue());
                if let (Some(now), Some(max)) = (number("Current Capacity"), number("Max Capacity")) {
                    if max > 0 {
                        power.level = Some((now * 100 / max).clamp(0, 100) as u8);
                    }
                }
                power.charging = number("Is Charging").is_some_and(|c| c != 0);
            }
            CFRelease(list);
        }
        CFRelease(blob);
    }
    power
}

const NW_PATH_STATUS_SATISFIED: c_int = 1;
const NW_INTERFACE_WIFI: c_int = 1;
const NW_INTERFACE_CELLULAR: c_int = 2;
const NW_INTERFACE_WIRED: c_int = 3;

fn read_network(path: *mut c_void) -> Network {
    // SAFETY: the path the monitor handed its update handler, valid during the call.
    unsafe {
        let online = nw_path_get_status(path) == NW_PATH_STATUS_SATISFIED;
        let interface = online.then(|| {
            if nw_path_uses_interface_type(path, NW_INTERFACE_WIFI) {
                Interface::Wifi
            } else if nw_path_uses_interface_type(path, NW_INTERFACE_WIRED) {
                Interface::Ethernet
            } else if nw_path_uses_interface_type(path, NW_INTERFACE_CELLULAR) {
                Interface::Cellular
            } else {
                Interface::Other
            }
        });
        Network { online, interface }
    }
}

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOPSNotificationCreateRunLoopSource(callback: extern "C" fn(*mut c_void), context: *mut c_void) -> *mut CFRunLoopSource;
    fn IOPSCopyPowerSourcesInfo() -> *const c_void;
    fn IOPSCopyPowerSourcesList(blob: *const c_void) -> *const c_void;
    fn IOPSGetPowerSourceDescription(blob: *const c_void, ps: *const c_void) -> *const c_void;
    fn IOPSGetProvidingPowerSourceType(blob: *const c_void) -> *const c_void;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(cf: *const c_void);
}

#[link(name = "Network", kind = "framework")]
unsafe extern "C" {
    fn nw_path_monitor_create() -> *mut c_void;
    fn nw_path_monitor_set_update_handler(monitor: *mut c_void, handler: &block2::Block<dyn Fn(*mut c_void)>);
    fn nw_path_monitor_set_queue(monitor: *mut c_void, queue: *mut c_void);
    fn nw_path_monitor_start(monitor: *mut c_void);
    fn nw_path_monitor_cancel(monitor: *mut c_void);
    fn nw_path_get_status(path: *mut c_void) -> c_int;
    fn nw_path_uses_interface_type(path: *mut c_void, interface: c_int) -> bool;
    fn nw_release(object: *mut c_void);
}
