//! Desktop adapter for `rycast-feature-settings` (the Settings window): its kernel slot, command
//! and host impl, and opening the window.

use rune::{SharedWindowSpec, Tx};
use rycast_control::proto::PluginOrigin;
use rycast_feature_settings::{History, RecEvent, SettingsHost, SettingsState, go, record};
pub use rycast_feature_settings::{Display, Recorder, Tab, login, ui, view};
use rycast_catalog::Catalog;
use rycast_kernel::{CommandEntry, Feature, HotkeyError, HotkeyRegistry, KernelBuilder, Slot};
use rycast_platform::Paths;
use rycast_plugin_runtime::Snapshot;
use rycast_plugin_spec::Permission;
use rycast_ui::Palette;
use serde_json::Value as Json;

use crate::App;
use crate::plugin_host::gate::Grant;
use crate::shell::core::{Msg, core, core_mut};

pub static SETTINGS: Slot<SettingsState> = Slot::new();

pub fn state(s: &App) -> &SettingsState {
    s.kernel.slots.get(&SETTINGS)
}

pub fn state_mut(s: &mut App) -> &mut SettingsState {
    s.kernel.slots.get_mut(&SETTINGS)
}

pub struct SettingsFeature;

impl Feature<App> for SettingsFeature {
    fn id(&self) -> &'static str {
        "settings"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.register_slot(&SETTINGS);
        b.add_command(
            CommandEntry::new("settings.open", "Open Settings", |s: &mut App, tx| open(s, Tab::General, tx))
                .keywords(&["preferences", "hotkeys", "shortcuts", "extensions", "aliases"])
                .symbol("settings"),
        );
        // ⌘, opens an app's settings on macOS; the launcher's too, as in Raycast.
        b.add_window_key("cmd:settings.open", "mod+comma");
    }
}

impl SettingsHost for App {
    fn settings(&self) -> &SettingsState {
        self.kernel.slots.get(&SETTINGS)
    }

    fn settings_mut(&mut self) -> &mut SettingsState {
        self.kernel.slots.get_mut(&SETTINGS)
    }

    fn palette(&self, system_dark: bool) -> Palette {
        crate::theme::palette(self, system_dark)
    }

    fn appearance_card(&self, p: &Palette) -> rune::El {
        crate::theme::view::card_for(self, p)
    }

    fn theme_editing(&self) -> Option<rycast_feature_settings::appearance::Editing> {
        use rycast_feature_settings::appearance::{Editing, Status};
        let t = crate::theme::editing(self)?;
        let st = crate::theme::state(self);
        let status = if crate::theme::is_unsaved(self, &t.id) {
            Status::Unsaved
        } else if crate::theme::is_changed(st, &t.id) {
            Status::Changed
        } else {
            Status::Original
        };
        let shown = crate::theme::shown(st, t);
        Some(Editing { name: t.name.clone(), status, palette: shown.palette(), style: shown.style() })
    }

    fn set_theme_color(&mut self, token: rycast_ui::Token, color: rune::Color) -> Result<(), String> {
        crate::theme::set_color(self, token, color)
    }

    fn set_theme_style(&mut self, knob: rycast_ui::style::Knob, value: &rycast_ui::style::Value) -> Result<(), String> {
        crate::theme::set_style(self, knob, value)
    }

    fn set_theme_type(&mut self, token: rycast_ui::style::TypeToken, ty: rycast_ui::style::Type) -> Result<(), String> {
        crate::theme::set_type(self, token, ty)
    }

    fn save_theme(&mut self) {
        crate::theme::save_edits(self);
    }

    fn revert_theme(&mut self) {
        crate::theme::revert_edits(self);
    }

    fn reset_theme(&mut self) {
        crate::theme::reset(self, None);
    }

    fn paths(&self) -> &Paths {
        &core(self).paths
    }
    fn show_folder(&mut self, tx: &mut Tx, path: &std::path::Path) -> Result<(), String> {
        crate::shell::opens::path(tx, path).map_err(|e| e.to_string())
    }

    fn catalog(&self) -> &Catalog {
        &core(self).catalog
    }

    fn catalog_mut(&mut self) -> &mut Catalog {
        &mut core_mut(self).catalog
    }

    fn save_catalog(&mut self) {
        crate::shell::core::save_catalog(core(self));
    }

    fn rescan_apps(&mut self) {
        crate::catalog::apps::request(self);
    }

    fn hotkey_cards(&self, p: &Palette) -> Vec<rune::El> {
        vec![crate::surfaces::hyper_key::card(self, p)]
    }

    fn hotkeys(&self) -> &HotkeyRegistry {
        &self.kernel.hotkeys
    }

    fn refused_hotkeys(&self) -> &[(String, String)] {
        &self.kernel.slots.get(&crate::shell::hotkeys::HOTKEYS).refused
    }

    fn bind_hotkey(&mut self, action: &str, chord: Option<&str>) -> Result<(), HotkeyError> {
        crate::shell::hotkeys::bind(self, action, chord)
    }

    fn reset_hotkey(&mut self, action: &str) {
        crate::shell::hotkeys::reset(self, action);
    }

    fn summon_action(&self) -> &'static str {
        crate::shell::actions::SUMMON
    }

    fn plugin_command_action(&self, id: &str) -> String {
        crate::shell::actions::ActionId::plugin_command(id).to_string()
    }

    fn plugins(&self) -> &[Snapshot] {
        &crate::plugin_host::state(self).snapshots
    }

    fn plugin_errors(&self) -> Vec<String> {
        self.plugins.errors().iter().map(ToString::to_string).collect()
    }

    fn plugin_origin(&self, plugin: &str) -> PluginOrigin {
        crate::plugin_host::origin(self, plugin)
    }

    fn off_plugins(&self) -> Vec<(String, String, PluginOrigin)> {
        crate::plugin_host::state(self).off.iter().map(|o| (o.id.clone(), o.name.clone(), o.origin)).collect()
    }

    fn set_plugin_enabled(&mut self, id: &str, on: bool) -> String {
        reply_words(crate::plugin_host::install::set_enabled(self, id, on))
    }

    fn uninstall_plugin(&mut self, id: &str) -> String {
        reply_words(crate::plugin_host::install::uninstall(self, id))
    }

    fn background_services(&self) -> Vec<(String, rycast_feature_settings::Service)> {
        let st = crate::plugin_host::state(self);
        let mut all = st.tasks.sources.statuses();
        all.push(("Text expansion".to_owned(), st.engines.keys.status()));
        all.into_iter().filter_map(|(name, st)| st.map(|st| (name, st))).collect()
    }

    fn tasks(&self) -> Vec<rycast_control::proto::TaskInfo> {
        crate::plugin_host::tasks::rows(self)
    }

    fn run_task(&mut self, id: &str) {
        if let Err(e) = crate::plugin_host::tasks::run_now(self, id, None) {
            eprintln!("rycast: {e}");
        }
    }

    fn switch_task(&mut self, id: &str, on: bool) {
        if let Err(e) = crate::plugin_host::tasks::switch(self, id, on) {
            eprintln!("rycast: {e}");
        }
    }

    fn allow_grant(&mut self, plugin: &str, permission: &Permission) {
        let ps = crate::plugin_host::state_mut(self);
        ps.grants.set(plugin, permission, Some(Grant::Granted));
        let grants = ps.grants.clone();
        core(self).store.write(&crate::plugin_host::gate::GRANTS, &grants);
        crate::plugin_host::tasks::grants_changed(self);
    }

    fn grant(&self, plugin: &str, permission: &Permission) -> Option<bool> {
        crate::plugin_host::state(self).grants.get(plugin, permission).map(|g| g == Grant::Granted)
    }

    fn reset_grant(&mut self, plugin: &str, permission: &Permission) {
        let ps = crate::plugin_host::state_mut(self);
        ps.grants.set(plugin, permission, None);
        let grants = ps.grants.clone();
        core(self).store.write(&crate::plugin_host::gate::GRANTS, &grants);
        crate::plugin_host::tasks::grants_changed(self);
    }

    fn pref(&self, plugin: &str, id: &str) -> Option<Json> {
        crate::plugin_host::state(self).shared.as_ref().and_then(|sh| sh.borrow().pref(plugin, id))
    }

    fn set_pref(&mut self, plugin: &str, id: &str, value: Json) {
        if let Some(sh) = crate::plugin_host::state(self).shared.clone() {
            sh.borrow_mut().set_pref(plugin, id, value);
        }
    }

    fn reload_plugins(&mut self) {
        crate::plugin_host::reload(self);
    }

    fn post_login(&self) -> login::Post {
        let inbox = core(self).inbox.clone();
        std::sync::Arc::new(move |ev| inbox.send(Msg::Login(ev)))
    }
}

/// Whether the launcher window should draw Settings instead (headless preview only).
pub fn previewing(s: &App) -> bool {
    state(s).display == Display::InLauncher
}

/// Opens (or focuses) the Settings window on `tab`.
pub fn open(s: &mut App, tab: Tab, tx: &mut Tx) {
    rycast_feature_settings::load_edits(s);
    // Ask the OS each time: the person may have changed it in System Settings meanwhile.
    login::dispatch(s, login::Event::Query(None));
    match state(s).display {
        Display::InLauncher => go(s, tab),
        Display::Window => {
            go(s, tab);
            tx.focus_window("settings");
        }
        Display::Closed => {
            dock_icon(s, true);
            let st = state_mut(s);
            st.tab = tab;
            st.notice = None;
            st.history = History::default();
            st.search.clear();
            st.display = Display::Window;
            let spec = SharedWindowSpec::new("settings", "Rycast Settings", rycast_ui::metrics::SETTINGS, view::view::<App>)
                .min_size((700.0, 460.0))
                .centered()
                // System Settings' shape: the content runs under a transparent titlebar, the
                // traffic lights sit inside the floating sidebar, and only the toolbar and the
                // sidebar's top band drag the window (so the arrows under them stay clickable).
                .chrome(rune::Chrome { full_size_content: true, traffic_lights: Some(ui::TRAFFIC_LIGHTS), drag_regions: true })
                .on_key_capture(|s: &mut App, ev: &rune::KeyEvent, tx: &mut Tx| rycast_feature_settings::on_key(s, ev, tx.physical_key()) || rycast_feature_settings::on_find(s, ev, tx))
                .on_close(|s: &mut App, _tx: &mut Tx| {
                    let st = state_mut(s);
                    st.display = Display::Closed;
                    st.recorder = Recorder::Idle;
                    dock_icon(s, false);
                })
                // Rycast runs as a menu-bar (accessory) app whose launcher is a non-activating
                // panel, so a new window opens on top of whatever app was frontmost without
                // the app ever becoming active: on macOS it stayed blank and deaf to keys and
                // the scroll wheel until clicked. Focusing it once it exists activates the app
                // (winit's `focus_window` calls `activateIgnoringOtherApps`), so it paints and
                // takes the keyboard at once, as Raycast's and Tinycast's settings windows do.
                .on_created(|handle| handle.focus());
            tx.open_shared_window(spec);
        }
    }
}

/// While the Settings window is open Rycast is a regular app: it gets a Dock icon (and the app
/// menu), shows in ⌘⇥, and the window stays put when another app takes focus, as Raycast's
/// Settings does. Closing the window makes Rycast a menu-bar (accessory) app again. macOS only;
/// Rune does nothing elsewhere.
fn dock_icon(s: &App, visible: bool) {
    if let Some(me) = &s.me {
        me.set_dock_icon(visible);
    }
}

/// Opens Settings → Hotkeys, recording a chord for `action` (the launcher's "Set Hotkey…").
pub fn open_hotkey(s: &mut App, action: &str, tx: &mut Tx) {
    crate::launcher::view::dispatch(s, crate::launcher::Event::Dismiss, tx);
    open(s, Tab::Hotkeys, tx);
    state_mut(s).filter.clear();
    record(s, RecEvent::Start(action.to_owned()));
}


/// A control reply's words, for Settings' notice line.
fn reply_words(reply: rycast_control::Reply) -> String {
    match reply {
        rycast_control::Reply::Done { message } | rycast_control::Reply::Unchanged { message } | rycast_control::Reply::Error { message, .. } => message,
        _ => String::new(),
    }
}
