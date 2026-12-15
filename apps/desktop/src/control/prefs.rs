//! Answers for what Settings edits: hotkeys, aliases, favorites, usage, plugins, their
//! preferences and permissions. Each saves exactly as the Settings window does.

use rune::{Shortcut, Tx};
use rycast_control::proto::{AliasInfo, GrantChoice, HotkeyInfo, PermissionInfo, PermissionState, PluginInfo, PluginOrigin, PrefInfo, PrefType};
use rycast_plugin_runtime::PrefKind;
use rycast_plugin_spec::Permission;
use rycast_control::{ErrorCode, Reply};
use rycast_kernel::HotkeyError;
use serde_json::Value as Json;

use crate::App;
use crate::plugin_host::gate::Grant;
use crate::shell::core::{core, core_mut};

fn title(s: &App, action: &str) -> String {
    if let Some(d) = s.kernel.hotkeys.defaults().iter().find(|d| d.action == action) {
        return d.title.to_owned();
    }
    core(s).catalog.get(action).map_or_else(|| action.to_owned(), |i| i.title.clone())
}

pub fn hotkeys(s: &App) -> Reply {
    let refused = &s.kernel.slots.get(&crate::shell::hotkeys::HOTKEYS).refused;
    let mut actions: Vec<String> = s.kernel.hotkeys.defaults().iter().map(|d| d.action.to_owned()).collect();
    for action in s.kernel.hotkeys.overrides().keys() {
        if !actions.contains(action) {
            actions.push(action.clone());
        }
    }
    let hotkeys = actions
        .into_iter()
        .map(|action| HotkeyInfo {
            title: title(s, &action),
            chord: s.kernel.hotkeys.chord(&action).map(str::to_owned),
            default: s.kernel.hotkeys.defaults().iter().find(|d| d.action == action).map(|d| d.chord.to_owned()),
            refused: refused.iter().find(|(a, _)| *a == action).map(|(_, r)| r.clone()),
            action,
        })
        .collect();
    Reply::Hotkeys { hotkeys }
}

fn known(s: &App, action: &str) -> Result<(), Reply> {
    let exists = action.parse::<crate::shell::actions::ActionId>().is_ok_and(|id| crate::shell::actions::exists(s, &id));
    if exists || s.kernel.hotkeys.defaults().iter().any(|d| d.action == action) {
        Ok(())
    } else {
        Err(Reply::error(ErrorCode::NotFound, format!("no action `{action}` (rycast actions lists them)")))
    }
}

pub fn bind(s: &mut App, action: &str, chord: &str) -> Reply {
    if let Err(r) = known(s, action) {
        return r;
    }
    let chord = rycast_kernel::normalize(chord);
    if let Err(e) = chord.parse::<Shortcut>() {
        return Reply::error(ErrorCode::Invalid, format!("`{chord}` isn't a chord: {e}"));
    }
    if s.kernel.hotkeys.chord(action).is_some_and(|c| rycast_kernel::normalize(c) == chord) {
        return Reply::unchanged(format!("{action} is already {chord}"));
    }
    match crate::shell::hotkeys::bind(s, action, Some(&chord)) {
        Ok(()) => Reply::done(format!("bound {chord} to {action}")),
        Err(e @ HotkeyError::Conflict { .. }) => Reply::error(ErrorCode::Conflict, e.to_string()),
    }
}

pub fn unbind(s: &mut App, action: &str) -> Reply {
    if s.kernel.hotkeys.chord(action).is_none() {
        return Reply::unchanged(format!("{action} has no hotkey"));
    }
    match crate::shell::hotkeys::bind(s, action, None) {
        Ok(()) => Reply::done(format!("cleared {action}'s hotkey")),
        Err(e) => Reply::error(ErrorCode::Failed, e.to_string()),
    }
}

pub fn reset(s: &mut App, action: &str) -> Reply {
    if !s.kernel.hotkeys.overrides().contains_key(action) {
        return Reply::unchanged(format!("{action} already has its default"));
    }
    crate::shell::hotkeys::reset(s, action);
    Reply::done(format!("{action} is back to its default"))
}

pub fn aliases(s: &App) -> Reply {
    let aliases = core(s).catalog.aliases().iter().map(|(action, alias)| AliasInfo { action: action.to_owned(), alias: alias.to_owned() }).collect();
    Reply::Aliases { aliases }
}

pub fn set_alias(s: &mut App, action: &str, alias: &str) -> Reply {
    if core(s).catalog.get(action).is_none() {
        return Reply::error(ErrorCode::NotFound, format!("no item `{action}` (rycast actions lists them)"));
    }
    let c = core_mut(s);
    if !c.catalog.set_alias(action, alias.trim()) {
        return Reply::unchanged("no change");
    }
    crate::shell::core::save_catalog(c);
    if alias.trim().is_empty() { Reply::done(format!("removed {action}'s alias")) } else { Reply::done(format!("{action} is now `{}`", alias.trim())) }
}

/// The favorites, top first. A favorite whose item is gone (an uninstalled app) is left out, as
/// the launcher leaves it out, and comes back with its item.
pub fn favorites(s: &App) -> Reply {
    let c = core(s);
    let favorites = c.catalog.favorites().iter().filter_map(|key| c.catalog.get(key)).map(|item| super::launcher::info(s, item)).collect();
    Reply::Favorites { favorites }
}

/// Pins `action` to the end of Favorites (the ⌘K action does the same).
pub fn add_favorite(s: &mut App, action: &str) -> Reply {
    let Some(title) = core(s).catalog.get(action).map(|i| i.title.clone()) else {
        return Reply::error(ErrorCode::NotFound, format!("no item `{action}` (rycast actions lists them)"));
    };
    let c = core_mut(s);
    if !c.catalog.favorites_mut().add(action) {
        return Reply::unchanged(format!("{title} is already a favorite"));
    }
    crate::shell::core::save_catalog(c);
    Reply::done(format!("Added {title} to Favorites"))
}

pub fn remove_favorite(s: &mut App, action: &str) -> Reply {
    let title = title(s, action);
    let c = core_mut(s);
    if !c.catalog.favorites_mut().remove(action) {
        return Reply::unchanged(format!("{title} isn't a favorite"));
    }
    crate::shell::core::save_catalog(c);
    Reply::done(format!("Removed {title} from Favorites"))
}

/// Moves favorite `action` to `position` (1 is the top; past the end means the end). The ⌘K
/// panel's Move Up and Move Down call this with the next place over.
pub fn move_favorite(s: &mut App, action: &str, position: usize) -> Reply {
    let title = title(s, action);
    let c = core_mut(s);
    let Some(from) = c.catalog.favorites().position(action) else {
        return Reply::error(ErrorCode::NotFound, format!("{title} isn't a favorite"));
    };
    let to = position.max(1) - 1;
    if !c.catalog.favorites_mut().move_to(action, to) {
        return Reply::unchanged(format!("{title} is already there"));
    }
    crate::shell::core::save_catalog(c);
    let now = c.catalog.favorites().position(action).unwrap_or(from) + 1;
    Reply::done(format!("Moved {title} to place {now} in Favorites"))
}

pub fn reset_usage(s: &mut App, action: Option<&str>) -> Reply {
    let c = core_mut(s);
    match action {
        Some(a) if c.catalog.get(a).is_none() => return Reply::error(ErrorCode::NotFound, format!("no item `{a}`")),
        Some(a) => c.catalog.reset_usage(a),
        None => c.catalog.reset_all_usage(),
    }
    crate::shell::core::save_catalog(c);
    Reply::done(action.map_or_else(|| "forgot all usage".to_owned(), |a| format!("forgot {a}'s usage")))
}

pub fn plugins(s: &App) -> Reply {
    let st = crate::plugin_host::state(s);
    let on = st.snapshots.iter().map(|p| PluginInfo {
        id: p.plugin.clone(),
        name: p.name.clone(),
        origin: crate::plugin_host::origin(s, &p.plugin),
        enabled: true,
        commands: p.commands.iter().map(|c| crate::shell::actions::ActionId::plugin_command(&c.id).to_string()).collect(),
        permissions: p.permissions.iter().map(ToString::to_string).collect(),
    });
    let off = st.off.iter().map(|o| PluginInfo { id: o.id.clone(), name: o.name.clone(), origin: o.origin, enabled: false, commands: Vec::new(), permissions: Vec::new() });
    let plugins = on.chain(off).collect();
    Reply::Plugins { plugins }
}

pub fn prefs(s: &App) -> Reply {
    let shared = crate::plugin_host::state(s).shared.clone();
    let prefs = crate::plugin_host::prefs(s)
        .into_iter()
        .map(|(plugin, _, p)| {
            let value = match (&shared, &p.kind) {
                (_, PrefKind::Secret) | (None, _) => None,
                (Some(sh), _) => sh.borrow().pref(&plugin, &p.id),
            };
            let kind = match p.kind {
                PrefKind::Text => PrefType::Text,
                PrefKind::Secret => PrefType::Secret,
                PrefKind::Checkbox => PrefType::Checkbox,
                PrefKind::Dropdown { .. } => PrefType::Dropdown,
            };
            PrefInfo { plugin, id: p.id, title: p.title, kind, value }
        })
        .collect();
    Reply::Prefs { prefs }
}

pub fn set_pref(s: &mut App, plugin: &str, id: &str, value: Json) -> Reply {
    let Some((_, _, info)) = crate::plugin_host::prefs(s).into_iter().find(|(p, _, i)| p == plugin && i.id == id) else {
        return Reply::error(ErrorCode::NotFound, format!("no preference `{plugin}.{id}` (rycast prefs lists them)"));
    };
    let value = match (&info.kind, value) {
        (PrefKind::Secret, _) => return Reply::error(ErrorCode::Invalid, "secrets go to the system keychain from Settings, never through the command line"),
        (PrefKind::Checkbox, Json::Bool(b)) => Json::Bool(b),
        (PrefKind::Checkbox, v) => return Reply::error(ErrorCode::Invalid, format!("{plugin}.{id} is a checkbox: true or false, not {v}")),
        (PrefKind::Dropdown { options }, v) => {
            // The CLI reads `50` as a number; options are text.
            let v = v.as_str().map_or_else(|| v.to_string(), str::to_owned);
            if !options.contains(&v) {
                return Reply::error(ErrorCode::Invalid, format!("{plugin}.{id} is one of {}, not {v}", options.join(", ")));
            }
            Json::String(v)
        }
        (_, Json::String(v)) => Json::String(v),
        (_, v) => Json::String(v.to_string()),
    };
    let Some(shared) = crate::plugin_host::state(s).shared.clone() else {
        return Reply::error(ErrorCode::Failed, "plugins aren't loaded");
    };
    if shared.borrow().pref(plugin, id).as_ref() == Some(&value) {
        return Reply::unchanged(format!("{plugin}.{id} is already {value}"));
    }
    shared.borrow_mut().set_pref(plugin, id, value.clone());
    Reply::done(format!("{plugin}.{id} = {value}"))
}

pub fn permissions(s: &App) -> Reply {
    let st = crate::plugin_host::state(s);
    let permissions = st
        .snapshots
        .iter()
        .flat_map(|p| {
            p.permissions.iter().map(|perm| PermissionInfo {
                plugin: p.plugin.clone(),
                permission: perm.to_string(),
                state: match st.grants.get(&p.plugin, perm) {
                    _ if !perm.prompt() => PermissionState::NoPrompt,
                    Some(Grant::Granted) => PermissionState::Allowed,
                    Some(Grant::Denied) => PermissionState::Denied,
                    None if crate::plugin_host::origin(s, &p.plugin) == PluginOrigin::BuiltIn => PermissionState::BuiltIn,
                    None => PermissionState::Ask,
                },
            })
        })
        .collect();
    Reply::Permissions { permissions }
}

pub fn set_permission(s: &mut App, plugin: &str, permission: &str, choice: GrantChoice, tx: &mut Tx) -> Reply {
    let permission = match permission.parse::<Permission>() {
        Ok(p) => p,
        Err(e) => return Reply::error(ErrorCode::Invalid, e),
    };
    let permission = &permission;
    let declared = crate::plugin_host::state(s).snapshots.iter().any(|p| p.plugin == plugin && p.permissions.contains(permission));
    if !declared {
        return Reply::error(ErrorCode::NotFound, format!("`{plugin}` doesn't declare `{permission}` (rycast permissions lists them)"));
    }
    let grant = match choice {
        GrantChoice::Allow => Some(Grant::Granted),
        GrantChoice::Deny => Some(Grant::Denied),
        GrantChoice::Reset => None,
    };
    let st = crate::plugin_host::state_mut(s);
    if st.grants.get(plugin, permission) == grant {
        return Reply::unchanged("no change");
    }
    st.grants.set(plugin, permission, grant);
    let grants = st.grants.clone();
    core(s).store.write(&crate::plugin_host::gate::GRANTS, &grants);
    crate::plugin_host::tasks::grants_changed(s);
    if let Some(grant) = grant {
        crate::plugin_host::engines::settled(s, plugin, permission.clone(), grant, tx);
    }
    Reply::done(format!("{plugin} {permission}: {}", match choice {
        GrantChoice::Allow => "allowed",
        GrantChoice::Deny => "denied",
        GrantChoice::Reset => "will ask again",
    }))
}

pub fn open_settings(s: &mut App, tab: Option<&str>, tx: &mut Tx) -> Reply {
    use crate::surfaces::settings::Tab;
    let tab = match tab {
        None => Tab::General,
        Some(word) => match Tab::ALL.into_iter().find(|t| t.title().eq_ignore_ascii_case(word.trim())) {
            Some(tab) => tab,
            None => {
                let tabs: Vec<_> = Tab::ALL.iter().map(|t| t.title().to_lowercase()).collect();
                return Reply::error(ErrorCode::Invalid, format!("no Settings tab `{word}` ({})", tabs.join(", ")));
            }
        },
    };
    crate::surfaces::settings::open(s, tab, tx);
    Reply::done(format!("opened Settings → {}", tab.title()))
}
