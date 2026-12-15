//! Settings' view, shaped like macOS System Settings (and Tinycast's and Raycast's settings
//! windows, which follow it: `Tinycast/Features/Settings/`): a floating sidebar with a search
//! field and grouped tabs, a toolbar with back, forward and the page's title, and pages of
//! titled sections whose inset cards hold rows (title, grey subtitle, control at the right).

use rune::{Cx, El, ScrollSpec, TextEdit, Tx, col, el, row, spacer, text, text_input};
use rycast_ui::widgets::{ButtonStyle, button, chord_text, keycap, keycap_highlighted};
use rycast_control::proto::PluginOrigin;
use rycast_plugin_runtime::PrefKind;
use rycast_ui::{Palette, type_};

use rycast_ui::keycaps;

use crate::ui::{self, caption, group, note, plain, popup, push, section, section_with, setting};
use crate::{Display, RecEvent, Recorder, SettingsHost, Tab};

pub fn view<H: SettingsHost + 'static>(s: &H, cx: &mut Cx<H>) -> El {
    let p = s.palette(cx.system_dark());
    let st = s.settings();
    let mut page = col().w_full().max_w(ui::PAGE_MAX_W).min_w(0.0).px(24.0).pt(4.0).pb(28.0).gap(22.0);
    if let Some(n) = &st.notice {
        page = page.child(row().w_full().px(10.0).child(text(n.as_str()).font(type_::body()).color(p.danger).wrap().w_full()));
    }
    page = match st.tab {
        Tab::General => general(s, &p, page),
        Tab::Appearance => crate::appearance::page(s, &p, page),
        Tab::Hotkeys => hotkeys(s, &p, page),
        Tab::Extensions => extensions(s, &p, page),
        Tab::Aliases => aliases(s, &p, page),
    };
    // The page scrolls (Extensions and Hotkeys outgrow the window); keyed by tab, so each tab
    // opens at its top.
    // The page a tab opens fades in while the one it replaces is gone at once, as the launcher's
    // views do: crossfaded, two pages of rows read over each other.
    let body = rycast_ui::motion::fade(col().key(format!("page-{}", st.tab.title())))
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        // Rows fade out under the toolbar (or Appearance's pinned preview) instead of being
        // cut by its edge; only while something is hidden there.
        .scroll_edge_fade(20.0)
        .child(row().w_full().justify_center().child(page));
    let mut main = col().grow(1.0).min_w(0.0).h_full().child(toolbar(s, &p));
    // Appearance keeps its preview in view while the colours under it scroll.
    if st.tab == Tab::Appearance {
        main = main.child(rycast_ui::motion::fade(row().key("preview-slot").w_full().justify_center().child(col().w_full().max_w(ui::PAGE_MAX_W).min_w(0.0).px(24.0).pb(10.0).child(crate::appearance::preview(&p)))));
    }
    let main = main.child(body);
    let root = row().w_full().h_full().fill(p.background);
    let root = if p.background_end != p.background { root.gradient(p.background, p.background_end) } else { root };
    let root = root.child(sidebar(s, &p)).child(main);
    if st.display == Display::InLauncher {
        return rycast_ui::widgets::panel_backing(rycast_ui::widgets::panel_surface(root.grow(1.0).min_h(0.0), &p), &p, rycast_ui::looks::Surface::Settings);
    }
    root
}

/// The floating sidebar: room for the traffic lights, the search field, then the tabs in
/// their groups (only those the search finds).
fn sidebar<H: SettingsHost + 'static>(s: &H, p: &Palette) -> El {
    let st = s.settings();
    let search = row()
        .h(28.0)
        .px(8.0)
        .gap(6.0)
        .radius(rycast_ui::widgets::rounder(28.0, 3.0))
        .center_y()
        .fill(p.control)
        .child(rune::icon(&ui::SEARCH, 14.0).color(p.secondary_text))
        .child(
            text_input(&st.search, type_::body().lh(18.0))
                .key("settings-search")
                .label("Search settings")
                .single_line()
                .grow(1.0)
                .min_w(0.0)
                .color(p.text)
                .placeholder("Search", p.secondary_text)
                .on_edit(|s: &mut H| &mut s.settings_mut().search)
                .on_submit(|s: &mut H, _tx: &mut Tx| {
                    let q = s.settings().search.text.trim().to_lowercase();
                    if let Some(tab) = Tab::ALL.into_iter().find(|t| t.matches(&q)) {
                        crate::go(s, tab);
                    }
                }),
        );
    let mut side = col()
        .w(ui::SIDEBAR_W)
        .h_full()
        .px(10.0)
        .pb(10.0)
        .gap(2.0)
        .radius(rycast_ui::style::with(|s| s.card_radius + 2.0))
        .fill(p.control.alpha(p.control.a * 0.45))
        .border(rycast_ui::style::with(|s| s.card_border), p.separator)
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
        side = side.child(ui::side_row(format!("tab-{}", tab.title()), tab.icon(), tab.tint(p), tab.title(), st.tab == tab, p).on_press(move |s: &mut H| crate::go(s, tab)));
    }
    if !any {
        side = side.child(row().px(6.0).pt(10.0).child(text("No Results").font(type_::body()).color(p.secondary_text)));
    }
    row().h_full().padding(ui::SIDEBAR_INSET).child(side)
}

/// The toolbar: back and forward, and the page's title. Drags the window.
fn toolbar<H: SettingsHost + 'static>(s: &H, p: &Palette) -> El {
    let st = s.settings();
    let (can_back, can_forward) = (!st.history.back.is_empty(), !st.history.forward.is_empty());
    let back = ui::nav_button("settings-back", &ui::BACK, can_back, p).on_press(|s: &mut H| crate::travel(s, true));
    let forward = ui::nav_button("settings-forward", &ui::FORWARD, can_forward, p).on_press(|s: &mut H| crate::travel(s, false));
    row()
        .w_full()
        .h(ui::TOP_H)
        .px(16.0)
        .gap(14.0)
        .center_y()
        .window_drag()
        .child(ui::nav_pill(back, forward, p))
        .child(text(st.tab.title()).font(type_::page_title()).color(p.text))
        .child(spacer())
        .child(if st.tab == Tab::Appearance { crate::appearance::toolbar_buttons(s, p) } else { el() })
}

/// Quiet text at a row's right end.
/// A state in words after a coloured dot (a permission's answer, a service running).
fn status(label: &str, dot: rune::Color, p: &Palette) -> El {
    row().gap(6.0).center_y().child(el().size(7.0, 7.0).radius(3.5).fill(dot)).child(value(label, p))
}

fn value(label: &str, p: &Palette) -> El {
    text(label).font(type_::body()).color(p.secondary_text)
}

fn general<H: SettingsHost + 'static>(s: &H, p: &Palette, page: El) -> El {
    let summon_action = s.summon_action();
    let record = ui::shortcut_field("summon-record", s.hotkeys().chord(summon_action), false, p).on_press(move |s: &mut H| {
        crate::go(s, Tab::Hotkeys);
        crate::record(s, RecEvent::Start(summon_action.to_owned()));
    });
    let startup = section(
        None,
        vec![
            setting("Open Rycast", Some("The hotkey that summons the launcher from any app."), record, p),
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
                row().gap(10.0).center_y().child(value(&s.catalog().len().to_string(), p)).child(push("rescan", "Rescan Apps", p).on_press(|s: &mut H| s.rescan_apps())),
                p,
            ),
            setting(
                "Rankings",
                Some("What you pick often rises to the top of search."),
                push("reset-all", "Reset All Rankings", p).on_press(|s: &mut H| {
                    s.catalog_mut().reset_all_usage();
                    s.save_catalog();
                    s.settings_mut().notice = Some("Every ranking was reset".into());
                }),
                p,
            ),
        ],
        p,
    );
    let data_dir = s.paths().data.clone();
    let plugins_dir = s.paths().user_plugins();
    let (data, plugins) = (data_dir.display().to_string(), plugins_dir.display().to_string());
    let folders = section(
        Some("Folders"),
        vec![
            setting("Data folder", Some(&data), open_folder::<H>("open-data", data_dir, p), p),
            setting(
                "Plugins folder",
                Some(&plugins),
                row().gap(8.0).center_y().child(open_folder::<H>("open-plugins", plugins_dir, p)).child(push("reload", "Reload Plugins", p).on_press(|s: &mut H| s.reload_plugins())),
                p,
            ),
        ],
        p,
    );
    page.child(startup).child(search).child(folders)
}

/// "Open" for a folder row: opens it in the file manager, making it first if it isn't there
/// yet (a fresh install has no plugins folder).
fn open_folder<H: SettingsHost + 'static>(key: &str, dir: std::path::PathBuf, p: &Palette) -> El {
    push(key, "Open", p).on_press_tx(move |s: &mut H, tx: &mut Tx| {
        let opened = std::fs::create_dir_all(&dir).map_err(|e| e.to_string()).and_then(|()| tx.open_path(&dir).map_err(|e| e.to_string()));
        if let Err(e) = opened {
            s.settings_mut().notice = Some(format!("Couldn't open {}: {e}", dir.display()));
        }
    })
}

/// The launch-at-login row: a switch showing what the OS says (a press flips it,
/// [`crate::login`]), and a short line under the subtitle while it's busy or can't be used.
fn login_row<H: SettingsHost + 'static>(s: &H, p: &Palette) -> El {
    use crate::login::{Event, Login, dispatch};
    use rycast_control::proto::Switch;
    use rune::login_item::LoginItemStatus;
    let warn = p.orange;
    // (the line under the subtitle, whether the switch shows on, and what a press asks for)
    let (note, on, flip) = match &s.settings().login {
        Login::Unknown | Login::Reading { .. } => (Some(("Checking…", p.secondary_text)), false, None),
        Login::Writing { want: Switch::On, .. } => (Some(("Turning on…", p.secondary_text)), true, None),
        Login::Writing { want: Switch::Off, .. } => (Some(("Turning off…", p.secondary_text)), false, None),
        Login::Known(LoginItemStatus::Enabled) => (None, true, Some(Switch::Off)),
        Login::Known(LoginItemStatus::RequiresApproval) => (Some(("Waiting for you to allow Rycast in System Settings → General → Login Items.", warn)), true, Some(Switch::Off)),
        Login::Known(LoginItemStatus::Disabled) => (None, false, Some(Switch::On)),
        Login::Known(LoginItemStatus::NotFound) => (Some(("Works only when you open Rycast.app, not the rycast command on its own.", warn)), false, None),
        Login::Known(_) => (Some(("Not supported on this system.", warn)), false, None),
    };
    let mut sw = ui::switch("login-toggle", on, flip.is_some(), p);
    if let Some(want) = flip {
        sw = sw.on_press(move |s: &mut H| dispatch(s, Event::Set { want, reply: None }));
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
fn entries<H: SettingsHost + 'static>(s: &H, query: &str) -> Vec<Entry> {
    let reg = s.hotkeys();
    let catalog = s.catalog();
    let mut suggested = std::collections::BTreeMap::new();
    for p in s.plugins() {
        for c in &p.commands {
            if let Some(h) = &c.hotkey {
                suggested.insert(s.plugin_command_action(&c.id), h.clone());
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
fn title_of<H: SettingsHost + 'static>(s: &H, action: &str) -> String {
    if let Some(i) = s.catalog().get(action) {
        return i.title.clone();
    }
    s.hotkeys().defaults().iter().find(|d| d.action == action).map_or_else(|| action.to_owned(), |d| d.title.to_owned())
}

fn hotkeys<H: SettingsHost + 'static>(s: &H, p: &Palette, mut page: El) -> El {
    let st = s.settings();
    let refused = s.refused_hotkeys();
    page = page.child(caption(&format!("Hotkeys work from any app. Find any app, command or item and click its shortcut field to record one, or use “Set Hotkey…” ({}) in the launcher.", chord_text("⌘K")), p));
    for card in s.hotkey_cards(p) {
        page = page.child(card);
    }
    // What's being recorded leads the page, so “Set Hotkey…” on any item has something to show
    // even when that item isn't in the list below.
    match &st.recorder {
        Recorder::Idle => {}
        Recorder::Recording { action } => {
            let cancel = push("recording-cancel", "Cancel", p).on_press(|s: &mut H| crate::record(s, RecEvent::Cancel));
            page = page.child(
                group(
                    vec![setting(
                        &format!("Press a shortcut for {}", title_of(s, action)),
                        Some(if cfg!(target_os = "macos") {
                            "Use at least one modifier (⌘ ⌥ ⌃ ⇧), or a function key. Esc cancels."
                        } else {
                            "Use at least one modifier (Ctrl, Alt, Shift or Super), or a function key. Esc cancels."
                        }),
                        row().gap(8.0).center_y().child(keycap_highlighted("Listening…", p)).child(cancel),
                        p,
                    )],
                    p,
                )
                .key("recording"),
            );
        }
        Recorder::Conflict { chord, owner, .. } => {
            let keep = push("conflict-cancel", "Keep It There", p).on_press(|s: &mut H| crate::record(s, RecEvent::Cancel));
            let take = button("conflict-replace", "Move It Here", ButtonStyle::Primary, p).h(26.0).on_press(|s: &mut H| crate::record(s, RecEvent::Replace));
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
        .radius(rycast_ui::widgets::rounder(28.0, 3.0))
        .center_y()
        .fill(p.control)
        .child(rune::icon(&ui::SEARCH, 14.0).color(p.secondary_text))
        .child(
            text_input(&st.filter, type_::body().lh(18.0))
                .key("hotkey-search")
                .label("Search apps, commands and items")
                .single_line()
                .grow(1.0)
                .min_w(0.0)
                .color(p.text)
                .placeholder("Search apps, commands and items to bind…", p.secondary_text)
                .on_edit(|s: &mut H| &mut s.settings_mut().filter),
        );
    let found = entries(s, &st.filter.text);
    let mut rows = Vec::new();
    if found.is_empty() {
        rows.push(note("Nothing matches", p));
    }
    for (i, e) in found.into_iter().enumerate() {
        let recording = matches!(&st.recorder, Recorder::Recording { action } if *action == e.action);
        let action = e.action.clone();
        let field = ui::shortcut_field(format!("record-{i}"), e.chord.as_deref(), recording, p).on_press(move |s: &mut H| crate::record(s, RecEvent::Start(action.clone())));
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
                    .child(text(e.title.as_str()).font(type_::body()).color(p.text).truncate())
                    .child(text(e.detail.as_str()).font(type_::caption()).color(p.secondary_text).truncate().min_w(0.0)),
            );
        if let Some(sug) = e.suggested.clone().filter(|_| e.chord.is_none() && !recording) {
            let action = e.action.clone();
            r = r.child(ui::push(format!("suggest-{i}"), "Use", p).pr(6.0).gap(6.0).child(rycast_ui::widgets::keys(&keycaps(&sug), p)).help("The shortcut this command suggests").hover_fill(p.control.alpha(p.control.a * 1.6)).on_press(move |s: &mut H| {
                let owner = s.hotkeys().owner(&sug, &action);
                crate::record(s, RecEvent::Start(action.clone()));
                crate::record(s, RecEvent::Pressed { chord: sug.clone(), owner });
            }));
        }
        r = r.child(field);
        // The clear button keeps its place when there's nothing to clear, so fields line up.
        if e.chord.is_some() && !recording {
            let action = e.action.clone();
            r = r.child(ui::clear_button(format!("clear-{i}"), p).on_press(move |s: &mut H| {
                let notice = s.bind_hotkey(&action, None).err().map(|e| e.to_string());
                s.settings_mut().notice = notice;
            }));
        } else {
            r = r.child(el().w(20.0));
        }
        if e.has_default && s.hotkeys().overrides().contains_key(&e.action) {
            let action = e.action.clone();
            r = r.child(push(format!("reset-{i}"), "Reset", p).on_press(move |s: &mut H| s.reset_hotkey(&action)));
        }
        let mut cell = col().w_full().gap(4.0).child(r);
        if let Some((_, why)) = refused.iter().find(|(a, _)| *a == e.action) {
            cell = cell.child(text(format!("The system refused it: {why}")).font(type_::caption()).color(p.danger));
        }
        rows.push(plain(cell).key(format!("hotkey-{}", e.action)));
    }
    // Keyed, so the recording card appearing above them moves the field and the list instead
    // of remounting every row.
    page.child(search.key("hotkey-filter")).child(group(rows, p).key("hotkey-list"))
}

/// The text editor for preference `key`, or scratch if it vanished mid-edit.
fn pref_edit<'a, H: SettingsHost>(s: &'a mut H, key: &(String, String)) -> &'a mut TextEdit {
    let st = s.settings_mut();
    if st.edits.contains_key(key) {
        return st.edits.get_mut(key).unwrap_or_else(|| unreachable!());
    }
    &mut st.scratch
}

/// A plugin's on/off switch, and for the user's own plugins "Uninstall…" (which asks again in
/// place: [`crate::Uninstall`]).
fn manage<H: SettingsHost + 'static>(s: &H, id: &str, origin: PluginOrigin, on: bool, p: &Palette) -> El {
    let mut controls = row().gap(10.0).center_y();
    if origin == PluginOrigin::User {
        let confirming = s.settings().uninstall == crate::Uninstall::Confirming(id.to_owned());
        if confirming {
            let yes = id.to_owned();
            controls = controls
                .child(push(format!("uninstall-no-{id}"), "Cancel", p).on_press(|s: &mut H| s.settings_mut().uninstall = crate::Uninstall::Idle))
                .child(ui::push_destructive(format!("uninstall-yes-{id}"), "Uninstall", p).on_press(move |s: &mut H| {
                    let words = s.uninstall_plugin(&yes);
                    let st = s.settings_mut();
                    st.uninstall = crate::Uninstall::Idle;
                    st.notice = Some(words);
                }));
        } else {
            let ask = id.to_owned();
            controls = controls.child(push(format!("uninstall-{id}"), "Uninstall…", p).on_press(move |s: &mut H| s.settings_mut().uninstall = crate::Uninstall::Confirming(ask.clone())));
        }
    }
    let flip = id.to_owned();
    controls.child(ui::switch(format!("plugin-on-{id}"), on, true, p).help(if on { "Turn this plugin off" } else { "Turn this plugin on" }).on_press(move |s: &mut H| {
        let words = s.set_plugin_enabled(&flip, !on);
        s.settings_mut().notice = Some(words);
    }))
}

fn extensions<H: SettingsHost + 'static>(s: &H, p: &Palette, mut page: El) -> El {
    let off = s.off_plugins();
    if s.plugins().is_empty() && off.is_empty() {
        return page.child(group(vec![note("No plugins are installed", p)], p));
    }
    let engines: Vec<El> = s
        .background_services()
        .into_iter()
        .map(|(name, st)| match st {
            crate::Service::Running => setting(&name, None, status("Running", p.green, p), p),
            crate::Service::Failed(why) => setting(&name, Some(&why), status("Off", p.danger, p), p),
        })
        .collect();
    if !engines.is_empty() {
        page = page.child(section(Some("Background Services"), engines, p));
    }
    for err in s.plugin_errors() {
        page = page.child(row().w_full().px(10.0).child(text(err).font(type_::body()).color(p.danger).wrap().w_full()));
    }
    let tasks = s.tasks();
    for (n, snap) in s.plugins().iter().enumerate() {
        let origin = s.plugin_origin(&snap.plugin);
        let head = row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(text(snap.name.as_str()).font(type_::section()).color(p.text))
            .child(keycap(origin.name(), p))
            .child(spacer())
            .child(text(match snap.commands.len() + snap.views.len() {
                0 => String::new(),
                1 => "1 command".into(),
                n => format!("{n} commands"),
            }).font(type_::caption()).color(p.secondary_text))
            .child(manage::<H>(s, &snap.plugin, origin, true, p));
        let mut rows = Vec::new();
        for (k, perm) in snap.permissions.iter().enumerate() {
            // Built-in plugins are trusted (the header says "built-in"), so they read plainly Allowed.
            let (state, dot) = if origin == PluginOrigin::BuiltIn || !perm.prompt() {
                ("Allowed", p.green)
            } else {
                match s.grant(&snap.plugin, perm) {
                    Some(true) => ("Allowed", p.green),
                    Some(false) => ("Denied", p.danger),
                    None => ("Asks first", p.tertiary_text),
                }
            };
            let mut control = row().gap(10.0).center_y().child(status(state, dot, p));
            if origin != PluginOrigin::BuiltIn && perm.prompt() && s.grant(&snap.plugin, perm).is_none() {
                let (plugin, perm) = (snap.plugin.clone(), perm.clone());
                control = control.child(push(format!("allow-{n}-{k}"), "Allow", p).on_press(move |s: &mut H| {
                    s.allow_grant(&plugin, &perm);
                }));
            }
            if s.grant(&snap.plugin, perm).is_some() {
                let (plugin, perm) = (snap.plugin.clone(), perm.clone());
                control = control.child(push(format!("grant-{n}-{k}"), "Reset", p).on_press(move |s: &mut H| {
                    s.reset_grant(&plugin, &perm);
                }));
            }
            // What it allows, in words, over its name in plugin.toml.
            let name = perm.to_string();
            let what = match (name.strip_prefix("net:"), name.strip_prefix("files.watch:")) {
                (Some(host), _) => format!("Send HTTP requests to {host}"),
                (_, Some(folder)) => format!("See which files change in {folder}"),
                _ => perm.doc().trim_end_matches('.').to_owned(),
            };
            rows.push(setting(&what, Some(&name), control, p));
        }
        for (k, pref) in snap.prefs.iter().enumerate() {
            let key = (snap.plugin.clone(), pref.id.clone());
            let control = match &pref.kind {
                PrefKind::Checkbox | PrefKind::Dropdown { .. } => {
                    let current = s.pref(&snap.plugin, &pref.id).unwrap_or(serde_json::Value::Null);
                    let (plugin, id, kind) = (snap.plugin.clone(), pref.id.clone(), pref.kind.clone());
                    let control = match (&current, &pref.kind) {
                        (serde_json::Value::String(v), PrefKind::Dropdown { .. }) => popup(format!("pref-{n}-{k}"), v, p),
                        (_, PrefKind::Dropdown { .. }) => popup(format!("pref-{n}-{k}"), "Choose", p),
                        (v, _) => ui::switch(format!("pref-{n}-{k}"), v.as_bool().unwrap_or(false), true, p),
                    };
                    // A press steps a pop-up to its next choice, or flips a switch.
                    control.on_press(move |s: &mut H| {
                        let now = s.pref(&plugin, &id);
                        let next = match &kind {
                            PrefKind::Dropdown { options } => {
                                let i = now.and_then(|v| v.as_str().and_then(|v| options.iter().position(|o| o == v))).map_or(0, |i| (i + 1) % options.len().max(1));
                                serde_json::Value::String(options.get(i).cloned().unwrap_or_default())
                            }
                            _ => serde_json::Value::Bool(!now.and_then(|v| v.as_bool()).unwrap_or(false)),
                        };
                        s.set_pref(&plugin, &id, next);
                    })
                }
                kind @ (PrefKind::Text | PrefKind::Secret) => {
                    let edit = s.settings().edits.get(&key).cloned().unwrap_or_default();
                    let secret = *kind == PrefKind::Secret;
                    let k2 = key.clone();
                    let mut input = text_input(&edit, type_::body().lh(18.0))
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
                        .on_edit(move |s: &mut H| pref_edit(s, &k2));
                    let k3 = key.clone();
                    input = if secret {
                        input.secure().on_submit(move |s: &mut H, _tx: &mut Tx| save_secret(s, &k3))
                    } else {
                        input.on_input_change(move |s: &mut H, _tx: &mut Tx| {
                            let value = s.settings().edits.get(&k3).map(|e| e.text.clone()).unwrap_or_default();
                            s.set_pref(&k3.0, &k3.1, serde_json::Value::String(value));
                        })
                    };
                    input
                }
            };
            rows.push(setting(&pref.title, pref.description.as_deref(), control, p));
        }
        let prefix = format!("{}.", snap.plugin);
        for (k, task) in tasks.iter().filter(|t| t.id.starts_with(&prefix)).enumerate() {
            let name = task.id.strip_prefix(&prefix).unwrap_or(&task.id);
            let mut about = format!("Runs {}.", task.triggers.join("; "));
            let times: Vec<String> = [task.last_run.as_ref().map(|r| format!("Last ran {r}")), task.next_run.as_ref().map(|r| format!("next {r}"))].into_iter().flatten().collect();
            if !times.is_empty() {
                about.push_str(&format!(" {}.", upper_first(&times.join(", "))));
            }
            if !task.on || task.status.starts_with("failed") {
                about.push_str(&format!(" {}.", upper_first(&task.status)));
            }
            // The first line: a thrown error's stack is in `rycast plugins log`.
            if let Some(e) = task.last_error.as_deref().and_then(|e| e.lines().next()) {
                about.push_str(&format!(" Last error: {}", e.strip_prefix("Error: ").unwrap_or(e)));
            }
            let (run, flip) = (task.id.clone(), task.id.clone());
            let on = task.on;
            let control = row()
                .gap(10.0)
                .center_y()
                .child(push(format!("task-run-{n}-{k}"), "Run Now", p).on_press(move |s: &mut H| s.run_task(&run)))
                .child(ui::switch(format!("task-on-{n}-{k}"), on, true, p).on_press(move |s: &mut H| s.switch_task(&flip, !on)));
            rows.push(setting(&format!("Background task: {name}"), Some(&about), control, p));
        }
        if rows.is_empty() {
            rows.push(note("No permissions or preferences", p));
        }
        page = page.child(section_with(head, rows, p));
    }
    // Off plugins aren't loaded, so all that is known of them is their name.
    let rows: Vec<El> = off.iter().map(|(id, name, origin)| setting(name, Some(origin.name()), manage::<H>(s, id, *origin, false, p), p)).collect();
    if !rows.is_empty() {
        page = page.child(section(Some("Disabled"), rows, p));
    }
    page
}

/// Writes a secret preference to the keychain (off the UI thread) and empties the field.
fn save_secret<H: SettingsHost + 'static>(s: &mut H, key: &(String, String)) {
    let value = s.settings_mut().edits.get_mut(key).map(|e| std::mem::take(&mut e.text)).unwrap_or_default();
    if let Some(e) = s.settings_mut().edits.get_mut(key) {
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
    s.settings_mut().notice = Some("Saved to the keychain".into());
}

fn aliases<H: SettingsHost + 'static>(s: &H, p: &Palette, mut page: El) -> El {
    page = page.child(caption(&format!("Typing an alias puts its item first. Add one with “Set Alias…” ({}) in the launcher.", chord_text("⌘K")), p));
    let mut rows = Vec::new();
    for (i, (key, alias)) in s.catalog().aliases().iter().enumerate() {
        // As the Hotkeys rows: the item and where it comes from; an alias whose item went
        // (an app removed) says so, so it can be cleared.
        let (title, detail, ink) = match s.catalog().get(key) {
            Some(it) => (it.title.clone(), it.detail().to_owned(), p.text),
            None => (key.to_owned(), "Not found".to_owned(), p.secondary_text),
        };
        let key = key.to_owned();
        rows.push(
            plain(
                row()
                    .w_full()
                    .gap(8.0)
                    .center_y()
                    .child(text(title).font(type_::body()).color(ink).truncate())
                    .child(text(detail).font(type_::caption()).color(p.secondary_text).truncate().min_w(0.0))
                    .child(spacer())
                    .child(rycast_ui::widgets::chip(alias, p).mr(4.0))
                    .child(push(format!("alias-remove-{i}"), "Remove", p).on_press(move |s: &mut H| {
                        if s.catalog_mut().set_alias(&key, "") {
                            s.save_catalog();
                        }
                    })),
            )
            .key(format!("alias-{i}")),
        );
    }
    if rows.is_empty() {
        // An empty page says how to start, after the launcher's empty states.
        let icon = row().size(52.0, 52.0).radius(14.0).center().fill(p.green).child(rune::icon(&ui::ALIAS, 28.0).color(rune::Color::WHITE));
        return page.child(rycast_ui::widgets::empty_state(Some(icon), "No Aliases Yet", Some("Pick any app or command in the launcher, press ⌘K and choose “Set Alias…”. Then a few letters open it."), p).min_h(320.0));
    }
    page.child(group(rows, p))
}

/// `failed; trying again 14:05` → `Failed; trying again 14:05`.
fn upper_first(text: &str) -> String {
    let mut cs = text.chars();
    cs.next().map(|c| c.to_uppercase().collect::<String>() + cs.as_str()).unwrap_or_default()
}
