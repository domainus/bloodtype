//! Settings' view: a sidebar of tabs and the tab's page.

use rune::{Color, Cx, El, ScrollSpec, TextEdit, Tx, col, el, row, spacer, text, text_input};
use rycast_ui::widgets::{ButtonStyle, button, card, heading, keycap, keycap_highlighted};
use rycast_control::proto::PluginOrigin;
use rycast_plugin_runtime::PrefKind;
use rycast_ui::{Appearance, Palette, type_};

use super::{Display, RecEvent, Recorder, Tab, state, state_mut};
use crate::App;
use crate::plugin_host::gate::Grant;
use crate::shell::core::{core, core_mut};
use crate::shell::keycaps;

pub fn view(s: &App, _: &mut Cx<App>) -> El {
    let p = Palette::new(Appearance::Dark);
    let st = state(s);
    let mut side = col().w(170.0).h_full().padding(10.0).gap(2.0).fill(p.tile.alpha(0.4));
    side = side.child(row().h(40.0).px(8.0).center_y().child(text("Rycast").font(type_::TITLE).color(p.text_strong)));
    for tab in Tab::ALL {
        let selected = st.tab == tab;
        let (fill, ink) = if selected { (p.row_selected, p.text_on_selected) } else { (Color::TRANSPARENT, p.text_strong) };
        side = side.child(
            row()
                .key(format!("tab-{}", tab.title()))
                .h(32.0)
                .px(10.0)
                .radius(7.0)
                .center_y()
                .fill(fill)
                .child(text(tab.title()).font(type_::BODY).color(ink))
                .on_press(move |s: &mut App| {
                    state_mut(s).tab = tab;
                    state_mut(s).notice = None;
                }),
        );
    }
    let mut page = col().w_full().min_w(0.0).padding(22.0).gap(14.0).child(text(st.tab.title()).font(type_::TITLE).color(p.text_strong));
    if let Some(n) = &st.notice {
        page = page.child(text(n.as_str()).font(type_::LABEL).color(p.danger));
    }
    page = match st.tab {
        Tab::General => general(s, &p, page),
        Tab::Hotkeys => hotkeys(s, &p, page),
        Tab::Extensions => extensions(s, &p, page),
        Tab::Aliases => aliases(s, &p, page),
    };
    // The page scrolls (Extensions and Hotkeys outgrow the window); keyed by tab, so each tab
    // opens at its top.
    let page = col().key(format!("page-{}", st.tab.title())).grow(1.0).min_w(0.0).h_full().scroll(ScrollSpec::default()).child(page);
    let mut root = row().w_full().h_full().fill(p.panel).child(side).child(page);
    if st.display == Display::InLauncher {
        root = root.radius(rycast_ui::metrics::PANEL_RADIUS).clip_rounded(rycast_ui::metrics::PANEL_RADIUS).border(1.0, p.panel_border);
    }
    root
}

fn line(label: &str, value: El, p: &Palette) -> El {
    row().w_full().gap(12.0).center_y().child(text(label).font(type_::LABEL).color(p.text_weak).w(150.0)).child(value)
}

fn general(s: &App, p: &Palette, page: El) -> El {
    let c = core(s);
    let summon = s.kernel.hotkeys.chord(crate::shell::actions::SUMMON).map_or_else(|| "Not set".to_owned(), keycaps);
    page.child(
        card(p)
            .child(line("Open Rycast", keycap(&summon, p), p))
            .child(line("Launch at login", login_toggle(s, p), p))
            .child(line("Items indexed", text(c.catalog.len().to_string()).font(type_::BODY).color(p.text_strong), p))
            .child(line("Data folder", text(c.paths.data.display().to_string()).font(type_::LABEL).color(p.text_strong), p))
            .child(line("Plugins folder", text(c.paths.user_plugins().display().to_string()).font(type_::LABEL).color(p.text_strong), p)),
    )
    .child(
        row()
            .gap(8.0)
            .child(button("rescan", "Rescan Apps", ButtonStyle::Plain, p).on_press(|s: &mut App| crate::catalog::apps::request(s)))
            .child(button("reload", "Reload Plugins", ButtonStyle::Plain, p).on_press(crate::plugin_host::reload))
            .child(button("reset-all", "Reset All Rankings", ButtonStyle::Plain, p).on_press(|s: &mut App| {
                let c = core_mut(s);
                c.catalog.reset_all_usage();
                crate::shell::core::save_catalog(c);
                state_mut(s).notice = Some("Every ranking was reset".into());
            })),
    )
}

/// The launch-at-login switch: what the OS says, and a button to flip it (`settings::login`).
fn login_toggle(s: &App, p: &Palette) -> El {
    use super::login::{Event, Login, describe, dispatch};
    use rycast_control::proto::Switch;
    use rune::login_item::LoginItemStatus;
    let (label, flip) = match &state(s).login {
        Login::Unknown | Login::Reading { .. } => ("Checking…".to_owned(), None),
        Login::Writing { want: Switch::On, .. } => ("Turning on…".to_owned(), None),
        Login::Writing { want: Switch::Off, .. } => ("Turning off…".to_owned(), None),
        Login::Known(LoginItemStatus::Enabled) => ("On".to_owned(), Some(Switch::Off)),
        Login::Known(st @ LoginItemStatus::RequiresApproval) => (describe(*st).to_owned(), Some(Switch::Off)),
        Login::Known(LoginItemStatus::Disabled) => ("Off".to_owned(), Some(Switch::On)),
        Login::Known(st) => (describe(*st).to_owned(), None),
    };
    let mut r = row().gap(10.0).center_y().min_w(0.0).child(text(label).font(type_::BODY).color(p.text_strong));
    if let Some(want) = flip {
        let caption = match want {
            Switch::On => "Turn On",
            Switch::Off => "Turn Off",
        };
        r = r.child(button("login-toggle", caption, ButtonStyle::Plain, p).on_press(move |s: &mut App| dispatch(s, Event::Set { want, reply: None })));
    }
    r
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
    page = page.child(
        text("Work from any app. Search for any app, command or item and press Record, or use “Set Hotkey…” (⌘K) in the launcher.")
            .font(type_::LABEL)
            .color(p.text_weak)
            .wrap()
            .w_full(),
    );
    // What's being recorded leads the page, so “Set Hotkey…” on any item has something to show
    // even when that item isn't in the list below.
    match &st.recorder {
        Recorder::Idle => {}
        Recorder::Recording { action } => {
            page = page.child(
                card(p)
                    .key("recording")
                    .child(
                        row()
                            .w_full()
                            .gap(8.0)
                            .center_y()
                            .child(text(format!("Press a shortcut for {}", title_of(s, action))).font(type_::BODY).color(p.text_strong))
                            .child(spacer())
                            .child(keycap_highlighted("Listening…", p))
                            .child(button("recording-cancel", "Cancel", ButtonStyle::Plain, p).on_press(|s: &mut App| super::record(s, RecEvent::Cancel))),
                    )
                    .child(text("Use at least one modifier (⌘ ⌥ ⌃ ⇧), or a function key. Esc cancels.").font(type_::LABEL).color(p.text_weak).wrap().w_full()),
            );
        }
        Recorder::Conflict { chord, owner, .. } => {
            page = page.child(
                card(p)
                    .key("conflict")
                    .child(text(format!("{} is already used by {}.", keycaps(chord), title_of(s, owner))).font(type_::BODY).color(p.text_strong))
                    .child(
                        row()
                            .gap(8.0)
                            .child(spacer())
                            .child(button("conflict-cancel", "Keep It There", ButtonStyle::Plain, p).on_press(|s: &mut App| super::record(s, RecEvent::Cancel)))
                            .child(button("conflict-replace", "Move It Here", ButtonStyle::Primary, p).on_press(|s: &mut App| super::record(s, RecEvent::Replace))),
                    ),
            );
        }
    }
    page = page.child(
        text_input(&st.filter, type_::BODY.lh(22.0))
            .key("hotkey-search")
            .label("Search apps, commands and items")
            .single_line()
            .w_full()
            .px(10.0)
            .py(6.0)
            .radius(7.0)
            .fill(p.tile)
            .color(p.text_strong)
            .placeholder("Search apps, commands and items to bind…", p.text_weak)
            .on_edit(|s: &mut App| &mut state_mut(s).filter),
    );
    let found = entries(s, &st.filter.text);
    let mut list = card(p);
    if found.is_empty() {
        list = list.child(heading("Nothing matches", p));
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
            .key(format!("hotkey-{}", e.action))
            .w_full()
            .h(34.0)
            .gap(8.0)
            .center_y()
            .child(text(e.title.as_str()).font(type_::BODY).color(p.text_strong))
            .child(text(e.detail.as_str()).font(type_::LABEL).color(p.text_weak))
            .child(spacer())
            .child(chip)
            .child(button(format!("record-{i}"), "Record", if recording { ButtonStyle::Primary } else { ButtonStyle::Plain }, p).on_press(move |s: &mut App| super::record(s, RecEvent::Start(action.clone()))));
        if let Some(sug) = e.suggested.clone().filter(|_| e.chord.is_none()) {
            let action = e.action.clone();
            r = r.child(button(format!("suggest-{i}"), &format!("Use {}", keycaps(&sug)), ButtonStyle::Plain, p).on_press(move |s: &mut App| {
                let owner = s.kernel.hotkeys.owner(&sug, &action);
                super::record(s, RecEvent::Start(action.clone()));
                super::record(s, RecEvent::Pressed { chord: sug.clone(), owner });
            }));
        }
        if e.chord.is_some() {
            let action = e.action.clone();
            r = r.child(button(format!("clear-{i}"), "Clear", ButtonStyle::Plain, p).on_press(move |s: &mut App| {
                state_mut(s).notice = crate::shell::hotkeys::bind(s, &action, None).err().map(|e| e.to_string());
            }));
        }
        if e.has_default && s.kernel.hotkeys.overrides().contains_key(&e.action) {
            let action = e.action.clone();
            r = r.child(button(format!("reset-{i}"), "Reset", ButtonStyle::Plain, p).on_press(move |s: &mut App| crate::shell::hotkeys::reset(s, &action)));
        }
        list = list.child(r);
        if let Some((_, why)) = refused.iter().find(|(a, _)| *a == e.action) {
            list = list.child(text(format!("The system refused it: {why}")).font(type_::LABEL).color(p.danger));
        }
    }
    page.child(list)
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
        return page.child(heading("No plugins are loaded", p));
    }
    let engines = [("Clipboard watcher", ps.engines.clipboard.status()), ("Text expansion", ps.engines.keys.status())];
    for (name, status) in engines {
        if let Some(st) = status {
            page = page.child(line(name, text(st).font(type_::LABEL).color(p.text_strong), p));
        }
    }
    for err in s.plugins.errors() {
        page = page.child(text(err.to_string()).font(type_::LABEL).color(p.danger).w_full());
    }
    for (n, snap) in ps.snapshots.iter().enumerate() {
        let origin = crate::plugin_host::origin(s, &snap.plugin);
        let mut c = card(p).child(
            row()
                .gap(8.0)
                .center_y()
                .child(text(snap.name.as_str()).font(type_::BODY).color(p.text_strong))
                .child(keycap(origin.name(), p))
                .child(spacer())
                .child(text(format!("{} commands", snap.commands.len() + snap.views.len())).font(type_::LABEL).color(p.text_weak)),
        );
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
            let mut r = line(&perm.to_string(), text(state).font(type_::LABEL).color(p.text_strong), p);
            if ps.grants.get(&snap.plugin, perm).is_some() {
                let (plugin, perm) = (snap.plugin.clone(), perm.clone());
                r = r.child(spacer()).child(button(format!("grant-{n}-{k}"), "Reset", ButtonStyle::Plain, p).on_press(move |s: &mut App| {
                    let ps = crate::plugin_host::state_mut(s);
                    ps.grants.set(&plugin, &perm, None);
                    let grants = ps.grants.clone();
                    core(s).store.write(&crate::plugin_host::gate::GRANTS, &grants);
                }));
            }
            c = c.child(r);
        }
        for (k, pref) in snap.prefs.iter().enumerate() {
            let key = (snap.plugin.clone(), pref.id.clone());
            let control = match &pref.kind {
                PrefKind::Checkbox | PrefKind::Dropdown { .. } => {
                    let current = ps.shared.as_ref().and_then(|sh| sh.borrow().pref(&snap.plugin, &pref.id)).unwrap_or(serde_json::Value::Null);
                    let label = match (&current, &pref.kind) {
                        (serde_json::Value::Bool(b), _) => (if *b { "☑ On" } else { "☐ Off" }).to_owned(),
                        (serde_json::Value::String(v), _) => format!("{v} ▾"),
                        (_, PrefKind::Checkbox) => "☐ Off".into(),
                        _ => "Choose ▾".into(),
                    };
                    let (plugin, id, kind) = (snap.plugin.clone(), pref.id.clone(), pref.kind.clone());
                    button(format!("pref-{n}-{k}"), &label, ButtonStyle::Plain, p).on_press(move |s: &mut App| {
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
                    let mut input = text_input(&edit, type_::BODY.lh(22.0))
                        .key(format!("pref-{n}-{k}"))
                        .label(pref.title.as_str())
                        .single_line()
                        .grow(1.0)
                        .px(10.0)
                        .py(5.0)
                        .radius(7.0)
                        .fill(p.tile)
                        .color(p.text_strong)
                        .placeholder(if secret { "Stored in the system keychain" } else { "" }, p.text_weak)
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
            c = c.child(line(&pref.title, control, p));
            if let Some(d) = &pref.description {
                c = c.child(row().w_full().child(el().w(162.0)).child(text(d.as_str()).font(type_::LABEL).color(p.text_weak).wrap().grow(1.0).min_w(0.0)));
            }
        }
        page = page.child(c);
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
    page = page.child(text("Typing an alias puts its item first. Add one with “Set Alias…” (⌘K).").font(type_::LABEL).color(p.text_weak).wrap().w_full());
    let mut list = card(p);
    let mut any = false;
    for (i, (key, alias)) in c.catalog.aliases().iter().enumerate() {
        any = true;
        let title = c.catalog.get(key).map_or_else(|| key.to_owned(), |it| it.title.clone());
        let key = key.to_owned();
        list = list.child(
            row()
                .key(format!("alias-{i}"))
                .w_full()
                .h(32.0)
                .gap(10.0)
                .center_y()
                .child(keycap(alias, p))
                .child(text(title).font(type_::BODY).color(p.text_strong))
                .child(spacer())
                .child(button(format!("alias-remove-{i}"), "Remove", ButtonStyle::Plain, p).on_press(move |s: &mut App| {
                    let c = core_mut(s);
                    if c.catalog.set_alias(&key, "") {
                        crate::shell::core::save_catalog(c);
                    }
                })),
        );
    }
    if !any {
        list = list.child(heading("No aliases yet", p));
    }
    page.child(list)
}
