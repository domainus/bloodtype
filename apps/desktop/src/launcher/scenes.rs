//! Scene setups for headless looks at the launcher (`--snap out.png --scene <name>`). They put
//! the app into a state a user would reach by hand; they assert nothing.

use serde_json::Value as Json;

use super::Phase;
use super::views::Frame;
use crate::App;
use crate::plugin_host::gate::{Ask, Prompt};
use crate::shell::core::core;

/// The alias form for the first app in the catalog.
pub fn alias(s: &mut App) {
    let first = core(s).catalog.items().find(|i| i.kind == rycast_catalog::Kind::App).map(|i| (i.key.clone(), i.title.clone()));
    if let Some((key, title)) = first {
        s.launcher.query.focused = false;
        s.launcher.stack.push(Frame::alias(&key, &title, Some("term"), String::new(), 0));
    }
    s.launcher.phase = Phase::Open { picked: 0 };
}

/// The quicklinks plugin's list view, rendered by the plugin.
pub fn plugin_view(s: &mut App) {
    s.launcher.stack.push(Frame::plugin("quicklinks", "search", "Quicklinks".into(), Json::Null, String::new(), 0));
    s.launcher.phase = Phase::Open { picked: 0 };
    crate::plugin_host::render(s, None);
}

/// Open Camera filming a moving test card (`rycast_os::camera::TestCard`): a cloud machine has
/// no camera, and the card runs the real feed, stills, Pictures and switching.
pub fn camera(s: &mut App) {
    s.kernel.slots.get_mut(&crate::shell::core::CORE).os.camera = std::sync::Arc::new(rycast_os::camera::TestCard);
    s.launcher.phase = Phase::Open { picked: 0 };
    s.launcher.query.focused = false;
    s.launcher.stack.push(Frame::camera(String::new(), 0));
    crate::camera::follow(s);
}

/// A user plugin asking for the clipboard.
pub fn permission(s: &mut App) {
    crate::plugin_host::state_mut(s).prompt = Prompt::Asking {
        current: Ask { plugin: "clipboard-tools".into(), name: "Clipboard Tools".into(), permission: rycast_plugin_spec::Permission::ClipboardRead, waiting: Vec::new() },
        queued: Default::default(),
    };
    s.launcher.phase = Phase::Asking { picked: 0 };
}

/// Settings on `tab`, drawn in the launcher's window.
pub fn settings(s: &mut App, tab: crate::settings::Tab) {
    let st = crate::settings::state_mut(s);
    st.display = crate::settings::Display::InLauncher;
    st.tab = tab;
}

/// Settings → General, launching at login.
pub fn general(s: &mut App) {
    settings(s, crate::settings::Tab::General);
    crate::settings::state_mut(s).login = crate::settings::login::Login::Known(rune::login_item::LoginItemStatus::Enabled);
}

/// Settings → Hotkeys searching for "term": apps and commands, each with Record.
pub fn hotkey_search(s: &mut App) {
    settings(s, crate::settings::Tab::Hotkeys);
    crate::settings::state_mut(s).filter.insert("term");
}

/// Settings → Hotkeys right after “Set Hotkey…” on an app: waiting for its chord.
pub fn hotkey_record(s: &mut App) {
    settings(s, crate::settings::Tab::Hotkeys);
    let app = crate::shell::core::core(s).catalog.items().find(|i| i.kind == rycast_catalog::Kind::App).map(|i| i.key.clone());
    crate::settings::state_mut(s).recorder = crate::settings::Recorder::Recording { action: app.unwrap_or_else(|| crate::shell::actions::ActionId::Command("settings.open".into()).to_string()) };
}
