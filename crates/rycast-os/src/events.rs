//! The computer's own changes, as the OS reports them (never polled): waking and sleeping, the
//! screen locking, apps launching, quitting and coming to the front, power, and the network.
//! Background tasks run on them (`AddBackgroundTask`'s `on`). Each watch runs until its handle
//! drops, and the caller starts one only while some task needs it.

use crate::OsResult;

/// A running watch; dropping it stops it.
pub type Handle = Box<dyn Send>;

/// The workspace's changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SystemEvent {
    Wake,
    Sleep,
    /// The screen locked.
    Lock,
    Unlock,
    App { change: AppEvent, bundle_id: String, name: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppEvent {
    Launched,
    Quit,
    /// It came to the front.
    Activated,
}

/// Where the power comes from, as of a change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Power {
    pub on_battery: bool,
    /// The battery's charge in percent; `None` without a battery.
    pub level: Option<u8>,
    pub charging: bool,
}

/// The network, as of a change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Network {
    pub online: bool,
    /// How it is connected, when online.
    pub interface: Option<Interface>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interface {
    Wifi,
    Ethernet,
    Cellular,
    Other,
}

impl Interface {
    pub fn name(self) -> &'static str {
        match self {
            Interface::Wifi => "wifi",
            Interface::Ethernet => "ethernet",
            Interface::Cellular => "cellular",
            Interface::Other => "other",
        }
    }
}

/// A platform's change reports. Each sink is called on an OS thread (or the main thread's run
/// loop), so it only forwards to the UI thread.
pub trait Events: Send + Sync {
    /// Waking, sleeping, the screen locking, and apps launching, quitting and activating.
    fn system(&self, sink: Box<dyn Fn(SystemEvent) + Send + Sync>) -> OsResult<Handle>;
    /// Power changes: called once at the start with the current state, then on each change.
    fn power(&self, sink: Box<dyn Fn(Power) + Send + Sync>) -> OsResult<Handle>;
    /// Network changes: called once at the start with the current state, then on each change.
    fn network(&self, sink: Box<dyn Fn(Network) + Send + Sync>) -> OsResult<Handle>;
}

/// A platform with no change reports yet.
pub struct NoEvents(pub &'static str);

impl Events for NoEvents {
    fn system(&self, _: Box<dyn Fn(SystemEvent) + Send + Sync>) -> OsResult<Handle> {
        Err(crate::OsError::Unsupported(format!("wake, sleep, lock and app changes on {}", self.0)))
    }

    fn power(&self, _: Box<dyn Fn(Power) + Send + Sync>) -> OsResult<Handle> {
        Err(crate::OsError::Unsupported(format!("power changes on {}", self.0)))
    }

    fn network(&self, _: Box<dyn Fn(Network) + Send + Sync>) -> OsResult<Handle> {
        Err(crate::OsError::Unsupported(format!("network changes on {}", self.0)))
    }
}
