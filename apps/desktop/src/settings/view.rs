//! Settings' view, shaped like macOS System Settings (and Tinycast's and Raycast's settings
//! windows, which follow it: `Tinycast/Features/Settings/`): a floating sidebar with a search
//! field and grouped tabs, a toolbar with back, forward and the page's title, and pages of
//! titled sections whose inset cards hold rows (title, grey subtitle, control at the right).

use rune::{Cx, El, ScrollSpec, TextEdit, Tx, col, el, row, spacer, text, text_input};
use rycast_ui::widgets::{ButtonStyle, button, keycap, keycap_highlighted};
use rycast_control::proto::PluginOrigin;
use rycast_plugin_runtime::PrefKind;
use rycast_ui::{Palette, type_};

use super::ui::{self, caption, group, note, plain, popup, push, section, section_with, setting};
use super::{Display, RecEvent, Recorder, Tab, state, state_mut};
use crate::App;
use crate::plugin_host::gate::Grant;
use crate::shell::core::{core, core_mut};
use crate::shell::keycaps;

pub fn view(s: &App, cx: &mut Cx<App>) -> El {
    let p = crate::theme::palette(s, cx.system_dark());
    let st = state(s);
    let mut page = col().w_full().max_w(ui::PAGE_MAX_W).min_w(0.0).px(24.0).pt(4.0).pb(28.0).gap(22.0);
    if let Some(n) = &st.notice {
        page = page.child(row().w_full().px(10.0).child(text(n.as_str()).font(type_::BODY).color(p.danger).wrap().w_full()));
    }
    page = match st.tab {
        Tab::General => general(s, &p, page),
        Tab::Hotkeys => hotkeys(s, &p, page),
        Tab::Extensions => extensions(s, &p, page),
        Tab::Aliases => aliases(s, &p, page),
    };
    // The page scrolls (Extensions and Hotkeys outgrow the window); keyed by tab, so each tab
    // opens at its top.
    let body = col()
        .key(format!("page-{}", st.tab.title()))
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(row().w_full().justify_center().child(page));
    let main = col().grow(1.0).min_w(0.0).h_full().child(toolbar(s, &p)).child(body);
    let mut root = row().w_full().h_full().fill(p.background).child(sidebar(s, &p)).child(main);
    if st.display == Display::InLauncher {
        root = root.radius(rycast_ui::metrics::PANEL_RADIUS).clip_rounded(rycast_ui::metrics::PANEL_RADIUS).border(1.0, p.border);
    }
    root
}

/// The floating sidebar: room for the traffic lights, the search field, then the tabs in
/// their groups (only those the search finds).
fn sidebar(s: &App, p: &Palette) -> El {
    let st = state(s);
    let search = row()
        .h(28.0)
        .px(8.0)
        .gap(6.0)
        .radius(8.0)
        .center_y()
        .fill(p.control)
        .child(rune::icon(&ui::SEARCH, 14.0).color(p.secondary_text))
        .child(
            text_input(&st.search, type_::BODY.lh(18.0))
                .key("settings-search")
                .label("Search settings")
                .single_line()
                .grow(1.0)
                .min_w(0.0)
                .color(p.text)
                .placeholder("Search", p.secondary_text)
                .on_edit(|s: &mut App| &mut state_mut(s).search)
                .on_submit(|s: &mut App, _tx: &mut Tx| {
                    let q = state(s).search.text.trim().to_lowercase();
                    if let Some(tab) = Tab::ALL.into_iter().find(|t| t.matches(&q)) {
                        super::go(s, tab);
                    }
                }),
        );
    let mut side = col()
        .w(ui::SIDEBAR_W)
        .h_full()
        .px(10.0)
        .pb(10.0)
        .gap(2.0)
        .radius(12.0)
        .fill(p.control.alpha(p.control.a * 0.45))
        .border(1.0, p.separator)
        .child(el().w_full().h(ui::TOP_H - ui::SIDEBAR_INSET).window_drag())
        .child(search);
    let q = st.search.text.trim().to_lowercase();
    let mut last_group = "";
    let mut any = false;
    for tab in Tab::ALL.into_iter().filter(|t| t.matches(&q)) {
        if tab.group() != last_group {
            last_group = tab.group();
            side = side.child(ui::side_heading(last_group, p));
        }
        any = true;
        side = side.child(ui::side_row(format!("tab-{}", tab.title()), tab.icon(), tab.tint(p), tab.title(), st.tab == tab, p).on_press(move |s: &mut App| super::go(s, tab)));
    }
    if !any {
        side = side.child(row().px(6.0).pt(10.0).child(text("No Results").font(type_::BODY).color(p.secondary_text)));
    }
    row().h_full().padding(ui::SIDEBAR_INSET).child(side)
}

/// The toolbar: back and forward, and the page's title. Drags the window.
fn toolbar(s: &App, p: &Palette) -> El {
    let st = state(s);
    let (can_back, can_forward) = (!st.history.back.is_empty(), !st.history.forward.is_empty());
    let back = ui::nav_button("settings-back", &ui::BACK, can_back, p).on_press(|s: &mut App| super::travel(s, true));
    let forward = ui::nav_button("settings-forward", &ui::FORWARD, can_forward, p).on_press(|s: &mut App| super::travel(s, false));
    row()
        .w_full()
        .h(ui::TOP_H)
        .px(16.0)
        .gap(14.0)
        .center_y()
        .window_drag()
        .child(ui::nav_pill(back, forward, p))
        .child(text(st.tab.title()).font(ui::TOOLBAR_TITLE).color(p.text))
}

/// Quiet text at a row's right end.
fn value(label: &str, p: &Palette) -> El {
    text(label).font(type_::BODY).color(p.secondary_text)
}

fn general(s: &App, p: &Palette, page: El) -> El {
    let c = core(s);
    let summon = s.kernel.hotkeys.chord(crate::shell::actions::SUMMON).map_or_else(|| "Not set".to_owned(), keycaps);
    let record = push("summon-record", "Record…", p).on_press(|s: &mut App| {
        super::go(s, Tab::Hotkeys);
        super::record(s, RecEvent::Start(crate::shell::actions::SUMMON.to_owned()));
    });
    let startup = section(
        None,
        vec![
            setting("Open Rycast", Some("The hotkey that summons the launcher from any app."), row().gap(8.0).center_y().child(keycap(&summon, p)).child(record), p),
            login_row(s, p),
        ],
        p,
    );
    let search = section(
        Some("Search"),
        vec![
            setting(
                "Items indexed",
                Some("Apps, commands and plugin items root search finds."),
                row().gap(10.0).center_y().child(value(&c.catalog.len().to_string(), p)).child(push("rescan", "Rescan Apps", p).on_press(|s: &mut App| crate::catalog::apps::request(s))),
                p,
            ),
            setting(
                "Rankings",
                Some("What you pick often rises to the top of search."),
                push("reset-all", "Reset All Rankings", p).on_press(|s: &mut App| {
                    let c = core_mut(s);
                    c.catalog.reset_all_usage();
                    crate::shell::core::save_catalog(c);
                    state_mut(s).notice = Some("Every ranking was reset".into());
                }),
                p,
            ),
        ],
        p,
    );
    let data = c.paths.data.display().to_string();
    let plugins = c.paths.user_plugins().display().to_string();
    let folders = section(
        Some("Folders"),
        vec![
            setting("Data folder", Some(&data), el(), p),
            setting("Plugins folder", Some(&plugins), push("reload", "Reload Plugins", p).on_press(crate::plugin_host::reload), p),
        ],
        p,
    );
    page.child(startup).child(crate::theme::view::card_for(s, p)).child(search).child(folders)
}

/// The launch-at-login row: a switch showing what the OS says (a press flips it,
/// `settings::login`), and a short line under the subtitle while it's busy or can't be used.
fn login_row(s: &App, p: &Palette) -> El {
    use super::login::{Event, Login, dispatch};
    use rycast_control::proto::Switch;
    use rune::login_item::LoginItemStatus;
    let warn = p.orange;
    // (the line under the subtitle, whether the switch shows on, and what a press asks for)
    let (note, on, flip) = match &state(s).login {
        Login::Unknown | Login::Reading { .. } => (Some(("Checking…", p.secondary_text)), false, None),
        Login::Writing { want: Switch::On, .. } => (Some(("Turning on…", p.secondary_text)), true, None),
        Login::Writing { want: Switch::Off, .. } => (Some(("Turning off…", p.secondary_text)), false, None),
        Login::Known(LoginItemStatus::Enabled) => (None, true, Some(Switch::Off)),
        Login::Known(LoginItemStatus::RequiresApproval) => (Some(("Waiting for you to allow Rycast in System Settings → General → Login Items.", warn)), true, Some(Switch::Off)),
        Login::Known(LoginItemStatus::Disabled) => (None, false, Some(Switch::On)),
        Login::Known(LoginItemStatus::NotFound) => (Some(("Works only when Rycast runs from Rycast.app (build-app.sh --install).", warn)), false, None),
        Login::Known(_) => (Some(("Not supported on this system.", warn)), false, None),
    };
    let mut sw = ui::switch("login-toggle", on, flip.is_some(), p);
    if let Some(want) = flip {
        sw = sw.on_press(move |s: &mut App| dispatch(s, Event::Set { want, reply: None }));
    }
    ui::setting_noted("Launch at login", Some("Open Rycast in the menu bar when you log in."), note, sw, p)
}

/// One editable hotkey row.
struct Entry {
    action: String,
    title: String,
    /// The quiet kind beside the title (Command, Application, the plugin's name).
    detail: String,
    chord: Option<String>,
    /// A chord the plugin suggests (never bound until accepted).
    suggested: Option<String>,
    has_default: bool,
}

/// How many search matches the Hotkeys tab lists.
const FOUND_LIMIT: usize = 30;

/// The Hotkeys tab's rows. With an empty search: the built-in bindings, everything the user
/// bound, and every command (so a command can be bound without knowing its name). With a
/// search: whatever root search would find for it, apps and plugin items included (Raycast's
/// Extensions settings likewise lists every command, each with its own hotkey).
fn entries(s: &App, query: &str) -> Vec<Entry> {
    let reg = &s.kernel.hotkeys;
    let catalog = &core(s).catalog;
    let mut suggested = std::collections::BTreeMap::new();
    for p in &crate::plugin_host::state(s).snapshots {
        for c in &p.commands {
            if let Some(h) = &c.hotkey {
                suggested.insert(crate::shell::actions::ActionId::plugin_command(&c.id).to_string(), h.clone());
            }
        }
    }
    let make = |action: &str, title: &str, detail: &str| Entry {
        action: action.to_owned(),
        title: title.to_owned(),
        detail: detail.to_owned(),
        chord: reg.chord(action).map(str::to_owned),
        suggested: suggested.get(action).cloned(),
        has_default: reg.defaults().iter().any(|d| d.action == action),
    };
    let of_key = |action: &str| match catalog.get(action) {
        Some(i) => make(action, &i.title, i.detail()),
        None => make(action, reg.defaults().iter().find(|d| d.action == action).map_or(action, |d| d.title), "Rycast"),
    };
    let mut out: Vec<Entry> = Vec::new();
    let push = |out: &mut Vec<Entry>, e: Entry| {
        if !out.iter().any(|o| o.action == e.action) {
            out.push(e);
        }
    };
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        for d in reg.defaults() {
            push(&mut out, of_key(d.action));
        }
        for action in reg.overrides().keys() {
            push(&mut out, of_key(action));
        }
        for action in suggested.keys() {
            push(&mut out, of_key(action));
        }
        let mut commands: Vec<_> = catalog
            .items()
            .filter(|i| matches!(i.kind, rycast_catalog::Kind::Command | rycast_catalog::Kind::PluginCommand))
            .collect();
        commands.sort_by_key(|i| i.title.to_lowercase());
        for i in commands {
            push(&mut out, make(&i.key, &i.title, i.detail()));
        }
    } else {
        // Built-in actions that aren't catalog items ("Open Rycast").
        for d in reg.defaults().iter().filter(|d| catalog.get(d.action).is_none() && d.title.to_lowercase().contains(&q)) {
            push(&mut out, of_key(d.action));
        }
        for i in catalog.rank(query, rycast_platform::wall_ms(), FOUND_LIMIT) {
            push(&mut out, make(&i.key, &i.title, i.detail()));
        }
    }
    out
}

/// The title of `action` for messages: its catalog title, its built-in title, or the id.
fn title_of(s: &App, action: &str) -> String {
    if let Some(i) = core(s).catalog.get(action) {
        return i.title.clone();
    }
    s.kernel.hotkeys.defaults().iter().find(|d| d.action == action).map_or_else(|| action.to_owned(), |d| d.title.to_owned())
}

fn hotkeys(s: &App, p: &Palette, mut page: El) -> El {
    let st = state(s);
    let refused = &s.kernel.slots.get(&crate::shell::hotkeys::HOTKEYS).refused;
    page = page.child(caption("Hotkeys work from any app. Search for any app, command or item and press Record, or use “Set Hotkey…” (⌘K) in the launcher.", p));
    // What's being recorded leads the page, so “Set Hotkey…” on any item has something to show
    // even when that item isn't in the list below.
    match &st.recorder {
        Recorder::Idle => {}
        Recorder::Recording { action } => {
            let cancel = push("recording-cancel", "Cancel", p).on_press(|s: &mut App| super::record(s, RecEvent::Cancel));
            page = page.child(
                group(
                    vec![setting(
                        &format!("Press a shortcut for {}", title_of(s, action)),
                        Some("Use at least one modifier (⌘ ⌥ ⌃ ⇧), or a function key. Esc cancels."),
                        row().gap(8.0).center_y().child(keycap_highlighted("Listening…", p)).child(cancel),
                        p,
                    )],
                    p,
                )
                .key("recording"),
            );
        }
        Recorder::Conflict { chord, owner, .. } => {
            let keep = push("conflict-cancel", "Keep It There", p).on_press(|s: &mut App| super::record(s, RecEvent::Cancel));
            let take = button("conflict-replace", "Move It Here", ButtonStyle::Primary, p).h(26.0).on_press(|s: &mut App| super::record(s, RecEvent::Replace));
            page = page.child(
                group(
                    vec![setting(&format!("{} is already used by {}", keycaps(chord), title_of(s, owner)), Some("Move it here, and it stops working there."), row().gap(8.0).center_y().child(keep).child(take), p)],
                    p,
                )
                .key("conflict"),
            );
        }
    }
    let search = row()
        .w_full()
        .h(30.0)
        .px(10.0)
        .gap(6.0)
        .radius(8.0)
        .center_y()
        .fill(p.control)
        .child(rune::icon(&ui::SEARCH, 14.0).color(p.secondary_text))
        .child(
            text_input(&st.filter, type_::BODY.lh(18.0))
                .key("hotkey-search")
                .label("Search apps, commands and items")
                .single_line()
                .grow(1.0)
                .min_w(0.0)
                .color(p.text)
                .placeholder("Search apps, commands and items to bind…", p.secondary_text)
                .on_edit(|s: &mut App| &mut state_mut(s).filter),
        );
    let found = entries(s, &st.filter.text);
    let mut rows = Vec::new();
    if found.is_empty() {
        rows.push(note("Nothing matches", p));
    }
    for (i, e) in found.into_iter().enumerate() {
        let recording = matches!(&st.recorder, Recorder::Recording { action } if *action == e.action);
        let chip = if recording {
            keycap_highlighted("Press a shortcut…", p)
        } else {
            keycap(&e.chord.as_deref().map_or_else(|| "Not set".to_owned(), keycaps), p)
        };
        let action = e.action.clone();
        let mut r = row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(
                row()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(8.0)
                    .center_y()
                    .child(text(e.title.as_str()).font(type_::BODY).color(p.text).truncate())
                    .child(text(e.detail.as_str()).font(ui::CAPTION).color(p.secondary_text).truncate().min_w(0.0)),
            )
            .child(chip);
        let rec = if recording { button(format!("record-{i}"), "Record", ButtonStyle::Primary, p).h(26.0) } else { push(format!("record-{i}"), "Record", p) };
        r = r.child(rec.on_press(move |s: &mut App| super::record(s, RecEvent::Start(action.clone()))));
        if let Some(sug) = e.suggested.clone().filter(|_| e.chord.is_none()) {
            let action = e.action.clone();
            r = r.child(push(format!("suggest-{i}"), &format!("Use {}", keycaps(&sug)), p).on_press(move |s: &mut App| {
                let owner = s.kernel.hotkeys.owner(&sug, &action);
                super::record(s, RecEvent::Start(action.clone()));
                super::record(s, RecEvent::Pressed { chord: sug.clone(), owner });
            }));
        }
        if e.chord.is_some() {
            let action = e.action.clone();
            r = r.child(push(format!("clear-{i}"), "Clear", p).on_press(move |s: &mut App| {
                state_mut(s).notice = crate::shell::hotkeys::bind(s, &action, None).err().map(|e| e.to_string());
            }));
        }
        if e.has_default && s.kernel.hotkeys.overrides().contains_key(&e.action) {
            let action = e.action.clone();
            r = r.child(push(format!("reset-{i}"), "Reset", p).on_press(move |s: &mut App| crate::shell::hotkeys::reset(s, &action)));
        }
        let mut cell = col().w_full().gap(4.0).child(r);
        if let Some((_, why)) = refused.iter().find(|(a, _)| *a == e.action) {
            cell = cell.child(text(format!("The system refused it: {why}")).font(ui::CAPTION).color(p.danger));
        }
        rows.push(plain(cell).key(format!("hotkey-{}", e.action)));
    }
    page.child(search).child(group(rows, p))
}

/// The text editor for preference `key`, or scratch if it vanished mid-edit.
fn pref_edit<'a>(s: &'a mut App, key: &(String, String)) -> &'a mut TextEdit {
    let st = state_mut(s);
    if st.edits.contains_key(key) {
        return st.edits.get_mut(key).unwrap_or_else(|| unreachable!());
    }
    &mut st.scratch
}

fn extensions(s: &App, p: &Palette, mut page: El) -> El {
    let ps = crate::plugin_host::state(s);
    if ps.snapshots.is_empty() {
        return page.child(group(vec![note("No plugins are loaded", p)], p));
    }
    let engines: Vec<El> = [("Clipboard watcher", ps.engines.clipboard.status()), ("Text expansion", ps.engines.keys.status())]
        .into_iter()
        .filter_map(|(name, status)| status.map(|st| setting(name, None, value(st, p), p)))
        .collect();
    if !engines.is_empty() {
        page = page.child(section(Some("Background Services"), engines, p));
    }
    for err in s.plugins.errors() {
        page = page.child(row().w_full().px(10.0).child(text(err.to_string()).font(type_::BODY).color(p.danger).wrap().w_full()));
    }
    for (n, snap) in ps.snapshots.iter().enumerate() {
        let origin = crate::plugin_host::origin(s, &snap.plugin);
        let head = row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(text(snap.name.as_str()).font(ui::SECTION).color(p.text))
            .child(keycap(origin.name(), p))
            .child(spacer())
            .child(text(format!("{} commands", snap.commands.len() + snap.views.len())).font(ui::CAPTION).color(p.secondary_text));
        let mut rows = Vec::new();
        for (k, perm) in snap.permissions.iter().enumerate() {
            let state = if origin == PluginOrigin::BuiltIn {
                "Allowed (built-in)"
            } else if !perm.prompt() {
                "Allowed"
            } else {
                match ps.grants.get(&snap.plugin, perm) {
                    Some(Grant::Granted) => "Allowed",
                    Some(Grant::Denied) => "Denied",
                    None => "Asks first",
                }
            };
            let mut control = row().gap(10.0).center_y().child(value(state, p));
            if ps.grants.get(&snap.plugin, perm).is_some() {
                let (plugin, perm) = (snap.plugin.clone(), perm.clone());
                control = control.child(push(format!("grant-{n}-{k}"), "Reset", p).on_press(move |s: &mut App| {
                    let ps = crate::plugin_host::state_mut(s);
                    ps.grants.set(&plugin, &perm, None);
                    let grants = ps.grants.clone();
                    core(s).store.write(&crate::plugin_host::gate::GRANTS, &grants);
                }));
            }
            rows.push(setting(&perm.to_string(), Some("Permission"), control, p));
        }
        for (k, pref) in snap.prefs.iter().enumerate() {
            let key = (snap.plugin.clone(), pref.id.clone());
            let control = match &pref.kind {
                PrefKind::Checkbox | PrefKind::Dropdown { .. } => {
                    let current = ps.shared.as_ref().and_then(|sh| sh.borrow().pref(&snap.plugin, &pref.id)).unwrap_or(serde_json::Value::Null);
                    let (plugin, id, kind) = (snap.plugin.clone(), pref.id.clone(), pref.kind.clone());
                    let control = match (&current, &pref.kind) {
                        (serde_json::Value::String(v), PrefKind::Dropdown { .. }) => popup(format!("pref-{n}-{k}"), v, p),
                        (_, PrefKind::Dropdown { .. }) => popup(format!("pref-{n}-{k}"), "Choose", p),
                        (v, _) => ui::switch(format!("pref-{n}-{k}"), v.as_bool().unwrap_or(false), true, p),
                    };
                    // A press steps a pop-up to its next choice, or flips a switch.
                    control.on_press(move |s: &mut App| {
                        let Some(sh) = crate::plugin_host::state(s).shared.clone() else { return };
                        let mut sh = sh.borrow_mut();
                        let now = sh.pref(&plugin, &id);
                        let next = match &kind {
                            PrefKind::Dropdown { options } => {
                                let i = now.and_then(|v| v.as_str().and_then(|v| options.iter().position(|o| o == v))).map_or(0, |i| (i + 1) % options.len().max(1));
                                serde_json::Value::String(options.get(i).cloned().unwrap_or_default())
                            }
                            _ => serde_json::Value::Bool(!now.and_then(|v| v.as_bool()).unwrap_or(false)),
                        };
                        sh.set_pref(&plugin, &id, next);
                    })
                }
                kind @ (PrefKind::Text | PrefKind::Secret) => {
                    let edit = state(s).edits.get(&key).cloned().unwrap_or_default();
                    let secret = *kind == PrefKind::Secret;
                    let k2 = key.clone();
                    let mut input = text_input(&edit, type_::BODY.lh(18.0))
                        .key(format!("pref-{n}-{k}"))
                        .label(pref.title.as_str())
                        .single_line()
                        .w(260.0)
                        .px(8.0)
                        .py(4.0)
                        .radius(6.0)
                        .fill(p.control)
                        .color(p.text)
                        .placeholder(if secret { "Stored in the system keychain" } else { "" }, p.secondary_text)
                        .on_edit(move |s: &mut App| pref_edit(s, &k2));
                    let k3 = key.clone();
                    input = if secret {
                        input.secure().on_submit(move |s: &mut App, _tx: &mut Tx| save_secret(s, &k3))
                    } else {
                        input.on_input_change(move |s: &mut App, _tx: &mut Tx| {
                            let value = state(s).edits.get(&k3).map(|e| e.text.clone()).unwrap_or_default();
                            if let Some(sh) = crate::plugin_host::state(s).shared.clone() {
                                sh.borrow_mut().set_pref(&k3.0, &k3.1, serde_json::Value::String(value));
                            }
                        })
                    };
                    input
                }
            };
            rows.push(setting(&pref.title, pref.description.as_deref(), control, p));
        }
        if rows.is_empty() {
            rows.push(note("No permissions or preferences", p));
        }
        page = page.child(section_with(head, rows, p));
    }
    page
}

/// Writes a secret preference to the keychain (off the UI thread) and empties the field.
fn save_secret(s: &mut App, key: &(String, String)) {
    let value = state_mut(s).edits.get_mut(key).map(|e| std::mem::take(&mut e.text)).unwrap_or_default();
    if let Some(e) = state_mut(s).edits.get_mut(key) {
        e.clear();
    }
    let service = format!("rycast/{}/pref/{}", key.0, key.1);
    let account = key.1.clone();
    rune::task::spawn("rycast-secret", move || {
        if let Err(e) = rune::credentials::Credentials::system().write(&service, &account, value.as_bytes()) {
            eprintln!("rycast: can't save the secret: {e}");
        }
    })
    .ok();
    state_mut(s).notice = Some("Saved to the keychain".into());
}

fn aliases(s: &App, p: &Palette, mut page: El) -> El {
    let c = core(s);
    page = page.child(caption("Typing an alias puts its item first. Add one with “Set Alias…” (⌘K) in the launcher.", p));
    let mut rows = Vec::new();
    for (i, (key, alias)) in c.catalog.aliases().iter().enumerate() {
        let title = c.catalog.get(key).map_or_else(|| key.to_owned(), |it| it.title.clone());
        let key = key.to_owned();
        rows.push(
            plain(
                row()
                    .w_full()
                    .gap(10.0)
                    .center_y()
                    .child(text(title).font(type_::BODY).color(p.text))
                    .child(spacer())
                    .child(keycap(alias, p))
                    .child(push(format!("alias-remove-{i}"), "Remove", p).on_press(move |s: &mut App| {
                        let c = core_mut(s);
                        if c.catalog.set_alias(&key, "") {
                            crate::shell::core::save_catalog(c);
                        }
                    })),
            )
            .key(format!("alias-{i}")),
        );
    }
    if rows.is_empty() {
        rows.push(note("No aliases yet", p));
    }
    page.child(group(rows, p))
}
