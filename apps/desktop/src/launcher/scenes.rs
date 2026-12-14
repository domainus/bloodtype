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
    crate::plugin_host::render(s, crate::plugin_host::Ask::Render);
}

/// A plugin form with every kind of field: typed dates, tags, a file, a separator and a
/// description, an `info` hint, an `error` and a link beside the search bar.
pub fn form(s: &mut App) {
    let data: super::views::ViewData = serde_json::from_value(serde_json::json!({
        "kind": "form",
        "title": "New Issue",
        "link": { "title": "Tracker", "url": "https://github.com/ryanmiville/rycast/issues" },
        "fields": [
            { "id": "about", "type": "description", "text": "Files an issue in the tracker. Everything here comes from the plugin as data." },
            { "id": "title", "type": "text", "title": "Title", "value": "Date field ignores ⌥↑", "error": "Already filed as #12" },
            { "id": "due", "type": "date", "title": "Due", "value": "tomorrow", "info": "Type a date: 2026-12-24, dec 24, next fri. ↑ ↓ step a day." },
            { "id": "labels", "type": "tags", "title": "Labels", "options": ["bug", "forms", "macOS", "Linux", "docs"], "value": ["bug", "forms"] },
            { "id": "sep", "type": "separator" },
            { "id": "log", "type": "file", "title": "Attach", "value": ["/tmp/rycast.log"] },
            { "id": "urgent", "type": "checkbox", "title": "Urgent", "placeholder": "Page whoever is on call" },
        ],
        "actions": [{ "id": "file", "title": "File Issue" }],
    }))
    .unwrap_or_default();
    s.launcher.query.focused = false;
    let mut frame = Frame::plugin("scene", "form", "New Issue".into(), Json::Null, String::new(), 0);
    frame.land(data);
    s.launcher.stack.push(frame);
    // "tomorrow" read by the calculator, as typing it would be.
    super::form::set(s, "due", &Json::String("tomorrow".into())).ok();
    s.launcher.phase = Phase::Open { picked: 0 };
}

/// A detail view with metadata beside its markdown: labels with icons and colours, a link,
/// tags and a separator.
pub fn detail(s: &mut App) {
    let data: super::views::ViewData = serde_json::from_value(serde_json::json!({
        "kind": "detail",
        "title": "rycast",
        "markdown": "# rycast\n\nA fast keyboard launcher, written in Rust on Rune and extended with JavaScript plugins.\n\nPlugins hand the host data; the host ranks, draws and remembers.",
        "metadata": [
            { "title": "Status", "text": "Passing", "icon": "✅", "color": "green" },
            { "title": "Language", "text": "Rust", "icon": "🦀" },
            { "title": "Stars", "text": "1,204", "color": "yellow" },
            { "type": "separator" },
            { "type": "tags", "title": "Topics", "tags": [
                { "text": "launcher", "color": "blue" },
                { "text": "rust", "color": "orange" },
                { "text": "plugins", "color": "purple" },
                { "text": "macOS" },
            ] },
            { "type": "separator" },
            { "type": "link", "title": "Repository", "text": "ryanmiville/rycast", "url": "https://github.com/ryanmiville/rycast" },
        ],
    }))
    .unwrap_or_default();
    s.launcher.query.focused = false;
    let mut frame = Frame::plugin("scene", "detail", "rycast".into(), Json::Null, String::new(), 0);
    frame.land(data);
    s.launcher.stack.push(frame);
    s.launcher.phase = Phase::Open { picked: 0 };
}

/// Open Camera filming a moving test card (`rycast_os::camera::TestCard`): a cloud machine has
/// no camera, and the card runs the real feed, stills, Pictures and switching.
pub fn camera(s: &mut App) {
    s.kernel.slots.get_mut(&crate::shell::core::CORE).os.camera = std::sync::Arc::new(rycast_os::camera::TestCard);
    s.launcher.phase = Phase::Open { picked: 0 };
    s.launcher.query.focused = false;
    s.launcher.stack.push(Frame::camera(String::new(), 0));
    crate::surfaces::camera::follow(s);
}

/// Open Camera as the first step of a chain (`rycast run cmd:camera.open --then …`): ↵ runs
/// the next step, here My Schedule joining a meeting.
pub fn camera_then(s: &mut App) {
    camera(s);
    if let Some(f) = s.launcher.stack.last_mut() {
        f.then = Some(rycast_control::proto::Then {
            title: "Join Google Meet".into(),
            action: "plugin:my-schedule.join".into(),
            context: Some(serde_json::json!({ "link": { "provider": "googleMeet", "url": "https://meet.google.com/abc-defg-hij" } })),
        });
    }
}

/// My Schedule over a sample day (`rycast_os::calendar::SampleCalendar`): a cloud machine has
/// no calendars.
pub fn schedule(s: &mut App) {
    let now = rycast_platform::wall_ms() as f64;
    s.kernel.slots.get_mut(&crate::shell::core::CORE).os.calendar = std::sync::Arc::new(rycast_os::calendar::SampleCalendar { now });
    s.launcher.stack.push(Frame::plugin("my-schedule", "schedule", "My Schedule".into(), Json::Null, String::new(), 0));
    s.launcher.phase = Phase::Open { picked: 0 };
    crate::plugin_host::render(s, crate::plugin_host::Ask::Render);
}

/// Clipboard History's action panel on its first row: built-in Paste and Copy, a titled
/// section, and a destructive one (`RYCAST_HOME` seeded with entries shows real rows).
pub fn history_actions(s: &mut App) {
    s.launcher.stack.push(Frame::plugin("clipboard-history", "history", "Clipboard History".into(), Json::Null, String::new(), 0));
    s.launcher.phase = Phase::Actions { row: 0, picked: 0, menu: super::Menu::Top };
    crate::plugin_host::render(s, crate::plugin_host::Ask::Render);
}

/// Quick Look on the first file root search finds for `rycast` (this repository's README on a
/// development machine).
pub fn quick_look(s: &mut App) {
    s.launcher.query.insert("readme");
    rycast_feature_file_search::typed(s, "readme");
    s.launcher.phase = Phase::Peek { picked: 0 };
    super::peek::load(s);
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
pub fn settings(s: &mut App, tab: crate::surfaces::settings::Tab) {
    let st = crate::surfaces::settings::state_mut(s);
    st.display = crate::surfaces::settings::Display::InLauncher;
    st.tab = tab;
}

/// Settings → General, launching at login.
pub fn general(s: &mut App) {
    settings(s, crate::surfaces::settings::Tab::General);
    crate::surfaces::settings::state_mut(s).login = crate::surfaces::settings::login::Login::Known(rune::login_item::LoginItemStatus::Enabled);
}

/// Settings → Appearance: the preview, the themes and the colour editor.
pub fn appearance(s: &mut App) {
    settings(s, crate::surfaces::settings::Tab::Appearance);
}

/// Settings → Hotkeys searching for "term": apps and commands, each with Record.
pub fn hotkey_search(s: &mut App) {
    settings(s, crate::surfaces::settings::Tab::Hotkeys);
    crate::surfaces::settings::state_mut(s).filter.insert("term");
}

/// Settings → Hotkeys right after “Set Hotkey…” on an app: waiting for its chord.
pub fn hotkey_record(s: &mut App) {
    settings(s, crate::surfaces::settings::Tab::Hotkeys);
    let app = crate::shell::core::core(s).catalog.items().find(|i| i.kind == rycast_catalog::Kind::App).map(|i| i.key.clone());
    crate::surfaces::settings::state_mut(s).recorder = crate::surfaces::settings::Recorder::Recording { action: app.unwrap_or_else(|| crate::shell::actions::ActionId::Command("settings.open".into()).to_string()) };
}
