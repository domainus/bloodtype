//! Who hears how a service call ended: the plugin's own Promise, or, for a built-in action the
//! host ran on the plugin's behalf (a `Copy` action, say), the toast at the launcher's foot. Both
//! take the same route through the permission gate and `exec`, so a built-in action can do no
//! more than the plugin's own permissions allow.

use rycast_plugin_runtime::{Completer, Data};

use super::engines::EngineEvent;
use crate::shell::core::{Inbox, Msg};

pub enum Done {
    /// A plugin's own service call: settles its Promise.
    Js(Completer),
    /// A built-in action: a failure shows as a toast; success does what `After` says.
    Action { inbox: Inbox, after: After },
}

/// What follows a built-in action that worked.
#[derive(Clone, Debug, Default)]
pub struct After {
    /// Shown at the launcher's foot ("Copied to Clipboard").
    pub toast: Option<String>,
    /// Render the plugin's view again (a trashed file leaves its list).
    pub reload: bool,
}

impl Done {
    pub fn complete(self, value: impl Into<Data>) {
        match self {
            Done::Js(c) => c.complete(value),
            Done::Action { inbox, after } => inbox.send(Msg::Engine(EngineEvent::ActionDone(after))),
        }
    }

    pub fn reject(self, message: impl Into<String>) {
        match self {
            Done::Js(c) => c.reject(message),
            Done::Action { inbox, .. } => inbox.send(Msg::Engine(EngineEvent::Toast(message.into()))),
        }
    }
}
