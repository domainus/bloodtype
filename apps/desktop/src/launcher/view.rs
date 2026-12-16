//! The launcher panel's view: the search field, then the root results, a plugin view (list,
//! grid, detail or form), the action panel (⌘K) or a permission question, and a footer with
//! the status and key hints. Also [`dispatch`], which steps the launcher's state machine and runs
//! the effects it returns.

use rune::{Cx, El, Key, KeyEvent, ScrollPos, ScrollSpec, SystemMaterial, TextEdit, Tx, col, el, row, spacer, text, text_input};
use rycast_catalog::Icon;
use rycast_ui::looks::{Surface, dress};
use rycast_ui::widgets::{action_bar_with, fade, keys, loading_bar, magnifier, panel_backing, panel_surface, status_pill_with};
use rycast_ui::{Palette, metrics, type_};

use super::form::{self, FieldKind};
use super::items;
use super::list::{grid, list, split};
use super::metadata::Meta;
use super::views::{Content, Frame, ViewData, ViewKind};
use super::{Effect, Event, Phase, actions, step};
use crate::App;
use crate::plugin_host::alert::Question;
use crate::shell::core::{Msg, core};

pub fn view(s: &App, cx: &mut Cx<App>) -> El {
    let p = crate::theme::palette(s, cx.system_dark());
    let rule = rycast_ui::style::with(|st| st.search_rule);
    let bar = if rule > 0.0 { search_bar(s, &p).border_sides([0.0, 0.0, rule, 0.0], p.border) } else { search_bar(s, &p) };
    let bar = dress(bar, Surface::Search);
    let mut panel = panel_surface(col().key("panel").w_full().grow(1.0).min_h(0.0), &p).child(bar);
    // Pictures pasted into Quick AI's composer wait in a tray under the field.
    if s.launcher.stack.last().is_some_and(|f| f.source == super::views::Source::Ai)
        && let Some(tray) = rycast_feature_quick_ai::view::tray(s, search_px(), &p)
    {
        panel = panel.child(tray);
    }
    panel = panel
        // The sweep under the field while a view is loading: its first answer, or more.
        .child(match s.launcher.stack.last() {
            Some(f) if matches!(f.content, Content::Loading) || f.data().is_some_and(|d| d.loading) => loading_bar(&p),
            _ => el().h(2.0).w_full(),
        });
    // Lists run under the action bar and fade out there, as Raycast's do; other views stop
    // above it.
    let lists = scrolls_under_bar(s);
    let body = dress(body(s, &p).grow(1.0).min_h(0.0), Surface::List);
    // Under the bar the rows are masked out as well as veiled: the veil alone leaves a bright
    // row (a colour tile) faintly showing between the pills on a translucent panel.
    panel = panel.child(if lists { body.clip_fade(0.0, 0.0, 0.0, metrics::foot_height()) } else { body.pb(metrics::foot_height()) });
    if lists {
        panel = panel.child(fade(&p).pin(Some(0.0), None, Some(0.0), Some(0.0)));
    }
    panel = panel.child(foot(s, &p));
    // ⌘K, ⌘P and alerts float over the view rather than replacing it.
    match s.launcher.phase {
        Phase::Actions { row, picked, menu } => panel = panel.child(super::panel::scrim(super::panel::close)).child(super::panel::popover_menu(s, row, picked, menu, &p)),
        Phase::Dropdown { picked, .. } => {
            let close = |s: &mut App, tx: &mut Tx| {
                super::list::toggle_dropdown(s, tx);
            };
            panel = panel.child(super::panel::scrim(close)).child(super::list::dropdown_popover(s, picked, &p));
        }
        Phase::Asking { .. } => panel = super::dialog::over(s, panel, &p),
        _ => {}
    }
    // macOS blurs the desktop behind a translucent theme (Raycast's vibrancy); elsewhere the
    // fill shows as it is. The material sits on a wrapper, not the panel: an element hosting a
    // native material skips its own fill on macOS, which left only the system's stock slate
    // popover and none of the theme's colour (Ryan's near black read as grey, Dec 12).
    let panel = if p.background.a < 1.0 {
        let r = metrics::panel_radius();
        col().key("panel-material").w_full().grow(1.0).min_h(0.0).radius(r).clip_rounded(r).system_material(SystemMaterial::Popover).child(panel)
    } else {
        panel
    };
    panel_backing(panel, &p, Surface::Panel)
}

/// Whether the body runs under the action bar, fading there: a list or grid of rows, a detail,
/// or Quick AI's transcript.
pub(super) fn scrolls_under_bar(s: &App) -> bool {
    if let Phase::Peek { .. } = s.launcher.phase {
        return false;
    }
    match s.launcher.stack.last().map(|f| &f.content) {
        None => true,
        // A detail's text and Quick AI's transcript run under the bar too, fading, as in Raycast's.
        Some(Content::Ready { data, .. }) if matches!(data.kind, ViewKind::Detail { .. } | ViewKind::Ai) => true,
        Some(Content::Ready { data, .. }) => matches!(data.kind, ViewKind::List | ViewKind::Grid { .. }) && !data.items.iter().any(|it| it.detail.is_some() || !it.metadata.is_empty()),
        Some(_) => false,
    }
}

/// The search bar's side padding: the field lines up with the rows under it.
fn search_px() -> f32 {
    (metrics::list_inset() + 10.0).max(18.0)
}

fn search_bar(s: &App, p: &Palette) -> El {
    let frame = s.launcher.stack.last();
    let placeholder = match frame {
        Some(f) if f.source == super::views::Source::Ai => rycast_feature_quick_ai::view::placeholder(s),
        Some(f) => f.data().and_then(|d| d.placeholder.clone()).unwrap_or_else(|| match f.data().map(|d| &d.kind) {
            Some(ViewKind::List | ViewKind::Grid { .. }) => format!("Search {}…", f.title),
            _ => String::new(),
        }),
        None => "Search for apps and commands…".to_owned(),
    };
    // Under a question the text stays as it was, but typing can't change it: the keys answer
    // the question (`window_keys`).
    if let Phase::Asking { .. } = s.launcher.phase {
        let q = s.launcher.query.text.as_str();
        let shown = if q.is_empty() { text(placeholder).color(p.tertiary_text) } else { text(q).color(p.text) };
        let still = shown.key("query").font(type_::search()).grow(1.0).truncate();
        let lead = if frame.is_some() { rycast_ui::widgets::back_button(p) } else { magnifier(p) };
        return row().h(metrics::search_height()).px(search_px()).gap(12.0).center_y().on_drag(crate::surfaces::window_position::drag).instant_changes().child(lead).child(still);
    }
    let field = text_input(&s.launcher.query, type_::search())
        .key("query")
        .label("Search")
        .single_line()
        .color(p.text)
        .on_edit(|s: &mut App| &mut s.launcher.query)
        .on_input_change(query_changed)
        .on_input_key(on_key)
        // Quick AI takes pasted files and pictures into its tray; elsewhere a paste is text.
        .on_input_paste(crate::surfaces::quick_ai::keys::paste)
        .on_submit(on_enter);
    // What the bar holds swaps at once with the view (a title for the field, ← for the magnifier):
    // only the body under it settles in.
    let bar = row().h(metrics::search_height()).px(search_px()).gap(12.0).center_y().on_drag(crate::surfaces::window_position::drag).instant_changes();
    // The picked row's argument fields follow what was typed, the field hugging it.
    if frame.is_none()
        && let Some(f) = super::arguments::inline(s)
    {
        return super::arguments::beside(s, f, bar, field.w_fit().min_w(2.0).shrink(), p);
    }
    if let Phase::Arguments { .. } = s.launcher.phase {
        return super::arguments::bar(s, bar, p);
    }
    // Grows into the bar's free space but never past it: a long query scrolls inside the
    // field to keep the caret in view, and whatever sits at the bar's right (Quick AI's model
    // picker, a list's dropdown, a link) stays put, as in Tinycast's Quick AI field.
    let field = field.grow(1.0).min_w(0.0).placeholder(placeholder, p.tertiary_text);
    let back = rycast_ui::widgets::back_button(p).on_press(|s: &mut App, tx: &mut Tx| pop(s, tx));
    let bar = match frame {
        // Nothing to type into (a detail, a failure): only the way back, as in Raycast and
        // Tinycast. The keys come from the window (`window_keys`).
        _ if keys_from_window(s) => bar.child(back).child(spacer()),
        // A form's own fields take the typing: the bar shows its title.
        Some(f) if f.data().is_some_and(|d| d.is_form() || d.kind == ViewKind::Camera) => {
            bar.child(back).child(text(f.title.as_str()).font(type_::search()).color(p.text).shrink().truncate()).child(spacer())
        }
        Some(f) => {
            let bar = bar.child(back).child(field);
            match f.data().and_then(|d| d.dropdown.as_ref()) {
                Some(d) => bar.child(super::list::dropdown_button(s, d, f.live.filter.as_deref(), matches!(s.launcher.phase, Phase::Dropdown { .. }), p)),
                None => bar,
            }
        }
        // Root search: a mark at the start, and Quick AI's key at the end (⇥ asks it).
        None => bar
            .child(magnifier(p))
            .child(field)
            .child(row().key("quick-ai").gap(8.0).center_y().child(text("Quick AI").font(type_::body()).color(p.tertiary_text)).child(keys("⇥", p))),
    };
    // A view's link (Raycast's `Form.LinkAccessory`) at the bar's right.
    match frame.and_then(Frame::data).and_then(|d| d.link.clone()) {
        Some(l) => bar.child(
            text(format!("{} ↗", l.title)).key("link").role("link").label(l.title.as_str()).font(type_::label()).color(p.accent).focusable(true).on_press(
                move |_s: &mut App, tx: &mut Tx| {
                    crate::shell::opens::url(tx, &l.url).ok();
                },
            ),
        ),
        None => bar,
    }
}

fn body(s: &App, p: &Palette) -> El {
    // Clicking a row, cell or choice leaves the search field focused, so the keys keep
    // working after a click; a form's fields still take focus when clicked.
    // One body per stack depth: a pushed view (or the one popped back to) settles in while the
    // one it replaces is gone at once.
    let area = rycast_ui::motion::view(col().key(format!("body-{}", s.launcher.stack.len()))).w_full().px(metrics::list_inset()).gap(0.0).clip_rounded(0.0).preserve_focus_on_press(true);
    if let Phase::Peek { .. } = s.launcher.phase {
        return super::peek::view(s, p, area);
    }
    let picked = picked_row(s);
    let Some(frame) = s.launcher.stack.last() else {
        // First runs: the welcome card above root search's rows, while nothing is typed.
        let welcome = s.launcher.query.text.is_empty().then(|| rycast_feature_welcome::card(s, p)).flatten();
        let area = match welcome {
            Some(card) => area.child(card.mx(8.0).mt(6.0).mb(4.0)),
            None => area,
        };
        return list(s, &items::rows(s), picked, p, area);
    };
    match &frame.content {
        // The sweep under the search field says it's loading; the body stays calm.
        Content::Loading => area,
        // A failure as an empty state in the danger hue, its error under it (⌘K still works).
        Content::Failed(e) => {
            let why = e.trim_start_matches("Error: ");
            let mut c = why.chars();
            let why: String = c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default();
            area.child(rycast_ui::widgets::empty_state(Some(rycast_ui::widgets::failure_tile(p)), &format!("{} Couldn't Open", frame.title), Some(&why), p))
        }
        Content::Ready { data, fields, .. } => match &data.kind {
            ViewKind::Grid { columns, cells } if data.items.iter().any(|it| matches!(it.icon, Icon::Image(_) | Icon::File(_))) => {
                super::cells::pictures(s, *columns, *cells, picked, p, area)
            }
            ViewKind::Grid { columns, .. } => grid(s, *columns, picked, p, area),
            ViewKind::Detail { markdown, metadata } => detail(s, markdown, metadata, p, area),
            ViewKind::Form { .. } => form::form(data, fields, p, area),
            ViewKind::Camera => rycast_feature_camera::stage(crate::surfaces::camera::state(s), p, area),
            ViewKind::Ai => rycast_feature_quick_ai::view::transcript(s, p, area),
            ViewKind::List if data.items.iter().any(|it| it.detail.is_some() || !it.metadata.is_empty()) => split(s, data, picked, p, area),
            ViewKind::List => list(s, &items::rows(s), picked, p, area),
        },
    }
}

/// Draws a view's Markdown (`super::markdown`).
pub fn markdown(s: &App, md: &str, p: &Palette, area: El) -> El {
    super::markdown::render(s, "detail", md, super::markdown::Flow::Whole, p, area)
}

/// A scroll viewport for text taller than the panel: a detail's markdown or metadata.
pub fn scroller(key: impl rune::IntoMemoKey) -> El {
    col().key(key).min_w(0.0).min_h(0.0).clip_rounded(0.0).scroll(ScrollSpec::default()).scroll_edge_fade(20.0)
}

/// The detail view's scroll viewport, one per stack depth so a pushed detail opens at its top.
fn detail_key(s: &App) -> String {
    format!("detail-scroll-{}", s.launcher.stack.len())
}

/// A detail view: its markdown, and its metadata in a column at the right (as Raycast's
/// `Detail.Metadata`). Both scroll on their own, by wheel or trackpad; ↑/↓ and Page Up/Down
/// scroll the markdown (`scroll_detail`).
fn detail(s: &App, md: &str, metadata: &[Meta], p: &Palette, area: El) -> El {
    let mut text = scroller(detail_key(s)).grow(1.0).h_full();
    if let Some(f) = s.launcher.stack.last() {
        let at = f.live.scrolled.clone();
        text = text.on_scroll_offset(move |pos: ScrollPos| at.set(pos.offset[1]));
    }
    // Room at the foot so the last lines scroll clear of the action bar.
    let body = text.child(markdown(s, md, p, col().w_full().min_w(0.0).px(18.0).pt(16.0).pb(metrics::foot_height() + 8.0).gap(0.0)));
    let mut columns = row().w_full().grow(1.0).min_h(0.0).child(body);
    if !metadata.is_empty() {
        let side = super::metadata::panel(s, metadata, p, col().w_full().px(16.0).pt(14.0).pb(metrics::foot_height() + 8.0).gap(16.0));
        columns = columns.child(el().w(1.0).h_full().fill(p.separator)).child(scroller("metadata").w(META_W).h_full().child(side));
    }
    area.padding(0.0).gap(0.0).child(columns)
}

/// ↑/↓ (and ⌃N/⌃P) scroll a detail view by a step, Page Up/Down by a page, since it has no
/// rows to move between (as Raycast's `Detail`). False when the top view isn't a detail.
fn scroll_detail(s: &App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    /// One ↑/↓ press: about three lines of body text.
    const STEP: f32 = 60.0;
    let Some(f) = s.launcher.stack.last().filter(|f| matches!(f.data().map(|d| &d.kind), Some(ViewKind::Detail { .. }))) else {
        return false;
    };
    let key = detail_key(s);
    let y = f.live.scrolled.get();
    match (&ev.key, nav(ev)) {
        (Key::PageDown, _) => tx.scroll_page(key, 1),
        (Key::PageUp, _) => tx.scroll_page(key, -1),
        (_, Some(Nav::Down)) => tx.scroll_to_y(key, y + STEP),
        (_, Some(Nav::Up)) => tx.scroll_to_y(key, (y - STEP).max(0.0)),
        _ => return false,
    }
    true
}

/// The metadata column's width in a detail view.
const META_W: f32 = 260.0;

/// The band at the panel's foot, floating over the body (after Raycast's): at the left a round
/// button to Settings at root, or the view's title (a toast while one shows); at the right the
/// action bar, the primary action and ⌘K.
fn foot(s: &App, p: &Palette) -> El {
    let toast = crate::plugin_host::with_toast(s, |t| t.map(|t| toast_pill(t, p)));
    let frame = s.launcher.stack.last();
    // Raycast's foot names the view's command, led by its icon.
    let command_icon = |f: &Frame| match &f.source {
        super::views::Source::Plugin { plugin, view } => {
            let icon = crate::plugin_host::view_icon(s, plugin, view);
            (icon != Icon::None).then(|| crate::images::icon(s, &icon, 18.0, false, p))
        }
        super::views::Source::Ai | super::views::Source::AiHistory => Some(rycast_feature_quick_ai::view::sparkle(16.0, p)),
        super::views::Source::Camera => Some(rycast_feature_camera::glyph(18.0, p)),
        super::views::Source::PickDate { .. } => Some(rycast_ui::widgets::icon(rycast_ui::widgets::RowIcon::Symbol("calendar"), false, p)),
        super::views::Source::OpenWith { .. } => Some(rycast_ui::widgets::icon(rycast_ui::widgets::RowIcon::Symbol("folder-open"), false, p)),
        _ => None,
    };
    let left = match (toast, frame) {
        (Some(t), _) => t,
        // A grid's cells may be glyphs only: name the picked one.
        (None, Some(f)) if f.data().is_some_and(|d| matches!(d.kind, ViewKind::Grid { .. })) => {
            status_pill_with(command_icon(f), &items::rows(s).get(picked_row(s)).map_or_else(|| f.title.clone(), |r| r.title.clone()), p)
        }
        (None, Some(f)) => status_pill_with(command_icon(f), &f.title, p),
        // Root search leaves its foot's left end empty: the mark there was distracting (Ryan,
        // Dec 12); ⌘, still opens Settings.
        (None, None) => el(),
    };
    // With no rows, ↵ runs only an empty view's own action (on_enter): the view's actions (a
    // clipboard's Clear Unpinned Entries) stay behind ⌘K rather than reading as ↵'s.
    let empty_without_action = items::rows(s).is_empty() && frame.and_then(Frame::data).is_some_and(|d| matches!(d.kind, ViewKind::List | ViewKind::Grid { .. }) && d.empty.as_ref().is_none_or(|e| e.actions.is_empty()));
    let primary = if empty_without_action { None } else { actions::for_picked(s, picked_row(s)).into_iter().next().map(|a| a.title) };
    let open = primary.as_deref().unwrap_or("Open");
    let hints: Vec<(&str, &str)> = match (s.launcher.phase, frame.and_then(Frame::data).map(|d| &d.kind)) {
        (Phase::Asking { .. }, _) => match crate::plugin_host::alert::question(s) {
            Some(Question::Confirm(_)) => vec![("Confirm", "↵"), ("Cancel", "esc")],
            _ => vec![("Allow", "↵"), ("Don't Allow", "esc")],
        },
        (Phase::Actions { menu: super::Menu::Sub(_), .. }, _) => vec![("Run", "↵"), ("Back", "esc")],
        (Phase::Actions { .. }, _) => vec![("Run", "↵"), ("Close", "⌘K")],
        (Phase::Dropdown { .. }, _) => vec![("Pick", "↵"), ("Close", "⌘P")],
        // Nothing to open while Quick Look has nothing to show: only the way out.
        (Phase::Peek { .. }, _) if matches!(s.launcher.preview, super::peek::Preview::Nothing) => vec![("Close", "⌘Y")],
        (Phase::Peek { .. }, _) => vec![("Open", "↵"), ("Close", "⌘Y")],
        (Phase::Arguments { .. }, _) => vec![("Run", "↵"), ("Next", "⇥"), ("Back", "esc")],
        // A chained step (`run`'s `then`) is what ↵ does here.
        _ if super::then::title(s).is_some() => vec![(super::then::title(s).unwrap_or_default(), "↵"), ("Actions", "⌘K")],
        (_, Some(ViewKind::Form { fields })) if fields.iter().any(|f| f.kind == FieldKind::TextArea) => vec![(primary.as_deref().unwrap_or("Submit"), "⌘↵"), ("Actions", "⌘K")],
        // The form's first action names what Enter does ("Save Alias"), as Raycast's bar does.
        (_, Some(ViewKind::Form { .. })) => vec![(primary.as_deref().unwrap_or("Submit"), "↵"), ("Actions", "⌘K")],
        // No photo to take while the camera can't show.
        (_, Some(ViewKind::Camera)) if matches!(crate::surfaces::camera::state(s).phase, rycast_feature_camera::Phase::Unavailable(_)) => vec![("Actions", "⌘K")],
        (_, Some(ViewKind::Camera)) => vec![("Take Photo", "↵"), ("Actions", "⌘K")],
        (_, Some(ViewKind::Ai)) => rycast_feature_quick_ai::view::hints(s).to_vec(),
        _ if items::rows(s).is_empty() && primary.is_none() => vec![("Actions", "⌘K")],
        _ => vec![(open, "↵"), ("Actions", "⌘K")],
    };
    // The foot's pills and hints swap at once with what they describe; a toast rises in.
    row()
        .key("foot")
        .instant_changes()
        .h(metrics::foot_height())
        .px(metrics::bar_inset())
        .gap(8.0)
        .center_y()
        .pin(Some(0.0), None, Some(0.0), Some(0.0))
        .preserve_focus_on_press(true)
        // The foot's free space moves the window too, as Raycast's does.
        .on_drag(crate::surfaces::window_position::drag)
        // Quick AI's ↓ to the newest line, centred under the pills so they draw over it.
        .child(match frame.map(|f| &f.source) {
            Some(super::views::Source::Ai) => rycast_feature_quick_ai::view::to_bottom::<App>(s, p),
            _ => el().key("no-to-bottom"),
        })
        .child(left)
        .child(spacer())
        .child(action_bar_with(&hints, p, |n, hint| {
            // Clicking a hint does what its key does.
            let does: Option<fn(&mut App, &mut Tx)> = match hints[n].1 {
                "↵" | "⌘↵" => Some(on_enter),
                "⌘K" => Some(|s: &mut App, tx: &mut Tx| {
                    let count = actions::for_picked(s, picked_row(s)).len();
                    dispatch(s, Event::ToggleActions { count }, tx);
                }),
                "esc" | "⌘P" | "⌘Y" => Some(escape),
                _ => None,
            };
            match does {
                Some(f) => hint.on_press(f),
                None => hint,
            }
        }))
}

/// A toast (`plugin_host::toast`): its style's mark, title and message, and its buttons with
/// their keys; a button settles the plugin's `Toast.Show` with its id.
fn toast_pill(t: &crate::plugin_host::toast::Toast, p: &Palette) -> El {
    use crate::plugin_host::toast::{Event as ToastEvent, Style};
    let mut pill = rycast_ui::motion::rise(row().key("toast")).animated_changes().h(metrics::bar_height()).pl(10.0).pr(4.0).gap(8.0).center_y().radius(metrics::bar_height() / 2.0).fill(p.raised).border(1.0, p.border).min_w(0.0);
    pill = match t.style {
        Style::Plain => pill.pl(14.0),
        Style::Success => pill.child(rycast_ui::widgets::done_mark(p.green)),
        Style::Failure => pill.child(rycast_ui::widgets::failed_mark(p.danger)),
        // Working: a dot breathing in the accent.
        Style::Animated => {
            static PULSE: &[(f32, f32)] = &[(0.0, 0.3), (0.5, 1.0), (1.0, 0.3)];
            pill.child(row().key("toast-mark").size(15.0, 15.0).center().child(rune::el().size(8.0, 8.0).radius(4.0).fill(p.accent).cycle(rune::Cycle { period: 1.0, phase: 0.0, stops: PULSE, still: 0.7, fps: rune::Cycle::DISPLAY_RATE })))
        }
    };
    pill = pill.child(text(t.title.as_str()).font(type_::label()).color(p.text).truncate());
    if let Some(m) = &t.message {
        pill = pill.child(text(m.as_str()).font(type_::label()).color(p.secondary_text).truncate());
    }
    for (i, b) in t.buttons.iter().enumerate() {
        let mut button = row().key(format!("toast-{i}")).h(metrics::bar_height() - 8.0).px(8.0).gap(6.0).center_y().radius((metrics::bar_height() - 8.0) / 2.0).fill(p.control).child(text(b.title.as_str()).font(type_::label()).color(p.text));
        if let Some(k) = &b.keys {
            button = button.child(keys(k, p));
        }
        pill = pill.child(button.on_press(move |s: &mut App| crate::plugin_host::toast_event(s, ToastEvent::Press(i))));
    }
    if t.buttons.is_empty() {
        pill = pill.pr(14.0);
    }
    pill
}

/// After an event, scrolls the lines that show the pick (a menu's, or the body's) the least that
/// shows it, if the pick moved or the lines are new. A wheel or trackpad scrolls them without an
/// event, so the pick can sit out of view until a key moves it, as in Raycast.
fn follow_pick(s: &App, ev: &Event, (phase, depth): (Phase, usize), tx: &mut Tx) {
    use std::mem::discriminant;
    let now = s.launcher.phase;
    if now == phase && depth == s.launcher.stack.len() && !matches!(ev, Event::QueryEdited | Event::FindEdited | Event::Summon) {
        return;
    }
    let laid = match now {
        Phase::Hidden => return,
        Phase::Actions { row, picked, menu } => Some((super::panel::laid(s, row, picked, menu), discriminant(&now) != discriminant(&phase) || matches!(ev, Event::FindEdited))),
        Phase::Dropdown { picked, .. } => super::list::choices_laid(s, picked).map(|l| (l, discriminant(&now) != discriminant(&phase) || matches!(ev, Event::FindEdited))),
        Phase::Open { picked } | Phase::Peek { picked } | Phase::Asking { picked } | Phase::Arguments { picked } => {
            // New lines (another view, a new query, the panel just shown) start from the top.
            let fresh = depth != s.launcher.stack.len() || matches!(ev, Event::QueryEdited | Event::Summon | Event::Pushed | Event::Popped { .. });
            body_lines(s, picked).map(|l| (l, fresh))
        }
    };
    if let Some((lines, fresh)) = laid {
        super::scroll::reveal(s, &lines, fresh, tx);
    }
}

/// The body's scrolling lines with row `picked` the pick: root search's, or the top view's list
/// or grid. `None` for anything else (a detail, form, Quick AI), which scrolls on its own.
fn body_lines(s: &App, picked: usize) -> Option<super::scroll::Lines> {
    let Some(frame) = s.launcher.stack.last() else { return Some(super::list::laid(s, &items::rows(s), picked)) };
    let Content::Ready { data, .. } = &frame.content else { return None };
    match &data.kind {
        ViewKind::Grid { columns, cells } if data.items.iter().any(|it| matches!(it.icon, Icon::Image(_) | Icon::File(_))) => Some(super::cells::laid(s, *columns, *cells, picked)),
        ViewKind::Grid { columns, .. } => Some(super::list::glyphs_laid(s, *columns, picked)),
        ViewKind::List => Some(super::list::laid(s, &items::rows(s), picked)),
        _ => None,
    }
}

/// The search field's text changed (typed, or set by `rycast type`).
pub fn query_changed(s: &mut App, tx: &mut Tx) {
    dispatch(s, Event::QueryEdited, tx);
    if s.launcher.stack.is_empty() {
        let q = s.launcher.query.text.clone();
        rycast_feature_calculator::typed(s, &q);
        rycast_feature_file_search::typed(s, &q);
        crate::surfaces::quick_ai::menus::typed(s, &q);
    }
    super::pickers::typed(s);
    crate::plugin_host::live::typed(s);
}

/// Escape, as the keyboard sends it: answers a permission question with no, else backs out.
pub fn escape(s: &mut App, tx: &mut Tx) {
    if let Phase::Asking { .. } = s.launcher.phase {
        crate::plugin_host::alert::answer(s, false, tx);
        return;
    }
    let depth = s.launcher.stack.len();
    dispatch(s, Event::Escape { depth }, tx);
}

/// How many rows (or actions, with ⌘K open) are showing.
pub fn count(s: &App) -> usize {
    match s.launcher.phase {
        Phase::Actions { row, menu, .. } => actions::shown(s, row, menu).len(),
        Phase::Dropdown { .. } => super::list::choices(s).len(),
        _ => items::rows(s).len(),
    }
}

fn picked_row(s: &App) -> usize {
    match s.launcher.phase {
        Phase::Open { picked } | Phase::Actions { row: picked, .. } | Phase::Asking { picked } | Phase::Dropdown { row: picked, .. } | Phase::Peek { picked } | Phase::Arguments { picked } => picked,
        Phase::Hidden => 0,
    }
}

pub(crate) fn is_grid(s: &App) -> Option<usize> {
    let d = s.launcher.stack.last().and_then(Frame::data)?;
    match d.kind {
        ViewKind::Grid { columns, .. } => Some(columns),
        _ => None,
    }
}

/// Keys in the search field (and, while the camera shows, from the window: `surfaces::camera::keys`).
pub fn on_key(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if let Some(taken) = crate::surfaces::quick_ai::keys::key(s, ev, tx) {
        return taken;
    }
    if let Phase::Asking { .. } = s.launcher.phase {
        if ev.key == Key::Escape {
            crate::plugin_host::alert::answer(s, false, tx);
            return true;
        }
        return false;
    }
    let depth = s.launcher.stack.len();
    // ⌘P opens a view's dropdown, as in Raycast. Where ⌘ is Ctrl (Linux), this takes ⌃P from
    // moving up, but only in a view that has a dropdown.
    if ev.is_command('p') && matches!(s.launcher.phase, Phase::Open { .. } | Phase::Dropdown { .. }) && super::list::toggle_dropdown(s, tx) {
        return true;
    }
    if matches!(s.launcher.phase, Phase::Dropdown { .. }) && ev.is_command('k') {
        return true;
    }
    if ev.is_command('k') {
        let count = actions::for_picked(s, picked_row(s)).len();
        dispatch(s, Event::ToggleActions { count }, tx);
        return true;
    }
    // Quick Look, as Finder's and Raycast's ⌘Y: on a row with a file, or closing it.
    if ev.is_command('y') && matches!(s.launcher.phase, Phase::Open { .. } | Phase::Peek { .. }) && actions::preview_path(s, picked_row(s)).is_some() {
        super::peek::toggle(s, tx);
        return true;
    }
    // A toast's button chord (⌘T for its primary one) while it shows.
    if !matches!(s.launcher.phase, Phase::Hidden) && let Some(i) = toast_button(s, ev) {
        crate::plugin_host::toast_event(s, crate::plugin_host::toast::Event::Press(i));
        return true;
    }
    // An action's own shortcut (a plugin's `cmd+c`, a file row's ⌘↵), for the picked row or
    // the view.
    if matches!(s.launcher.phase, Phase::Open { .. }) {
        let row = picked_row(s);
        if let Some(i) = actions::for_picked(s, row).iter().position(|a| a.chord().is_some_and(|c| c.matches(ev))) {
            actions::run_at(s, row, super::Menu::Top, i, tx);
            return true;
        }
    }
    // A window key from the hotkey registry (⌘, for Settings), after the row's own shortcuts
    // so a plugin's action can still use the same chord.
    if matches!(s.launcher.phase, Phase::Open { .. } | Phase::Actions { .. }) && let Some(id) = window_key(s, ev) {
        if let Err(e) = crate::shell::actions::run(s, &id, crate::shell::actions::Launch::new(crate::shell::actions::LaunchType::Launcher), tx) {
            crate::plugin_host::toast(s, e);
        }
        if crate::shell::actions::dismisses(s, &id) {
            dispatch(s, Event::Dismiss, tx);
        }
        return true;
    }
    // → at the query's end walks into the picked row's argument fields.
    if super::quick::run_digit(s, ev, tx) || super::arguments::arrow(s, ev, tx) {
        return true;
    }
    if matches!(s.launcher.phase, Phase::Open { .. }) && scroll_detail(s, ev, tx) {
        return true;
    }
    // A grid owns all four directions while it shows: the caret stays put, as in Raycast's
    // emoji grid. A list (and the action panel) moves only up and down, so ←/→ and ⌃F/⌃B
    // still move the caret there, as in any macOS field.
    let grid = match (is_grid(s).filter(|_| !matches!(s.launcher.phase, Phase::Peek { .. })), s.launcher.phase) {
        (Some(cols), Phase::Open { .. }) => Some(cols as i32),
        _ => None,
    };
    let event = match (nav(ev), grid) {
        (Some(Nav::Down), cols) => Event::Move { delta: cols.unwrap_or(1), count: count(s) },
        (Some(Nav::Up), cols) => Event::Move { delta: -cols.unwrap_or(1), count: count(s) },
        (Some(Nav::Right), Some(_)) => Event::Move { delta: 1, count: count(s) },
        (Some(Nav::Left), Some(_)) => Event::Move { delta: -1, count: count(s) },
        (Some(_), None) => return false,
        (None, _) => match &ev.key {
            // At root, a first Escape clears what was typed and a second one closes, as in
            // Raycast's root search: a stray Escape doesn't throw the panel away mid-thought.
            Key::Escape if depth == 0 && matches!(s.launcher.phase, Phase::Open { .. }) && !s.launcher.query.text.is_empty() => {
                // The rows swap as if it were typed away, so it lands at once: animated, the
                // welcome card faded in over suggestions still gliding down under it.
                tx.instant();
                crate::control::launcher::set_query(s, "", tx);
                return true;
            }
            Key::Escape => Event::Escape { depth },
            Key::Backspace if depth > 0 && s.launcher.query.text.is_empty() && matches!(s.launcher.phase, Phase::Open { .. }) => Event::Escape { depth },
            _ => return false,
        },
    };
    // Keyboard movement lands at once, highlight and scroll alike: a glide behind every arrow
    // press makes the list feel slower than the keys (Ryan, Dec 12). Clicks still glide.
    if let Event::Move { .. } = event {
        tx.instant();
    }
    dispatch(s, event, tx);
    true
}

/// Whether the top view has nothing that typing changes (a detail, a view that failed), so the
/// bar draws no search field and its keys come from the window. Lists and grids filter or
/// search as you type, forms and Quick AI have their own fields, and the camera hands its keys
/// over itself (`surfaces::camera::keys`).
pub fn keys_from_window(s: &App) -> bool {
    match s.launcher.stack.last().map(|f| &f.content) {
        Some(Content::Failed(_)) => true,
        Some(Content::Ready { data, .. }) => matches!(data.kind, ViewKind::Detail { .. }),
        _ => false,
    }
}

/// Keys from the window (its capture phase) while [`keys_from_window`] or a question shows: ↵,
/// and everything the search field would send to [`on_key`] (esc, ⌘K, the arrows that scroll a
/// detail, action shortcuts). Plain typing goes on, to ⌘K's search field while that shows.
pub fn window_keys(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let asking = matches!(s.launcher.phase, Phase::Asking { .. });
    if !(keys_from_window(s) || asking) || matches!(s.launcher.phase, Phase::Hidden) {
        return false;
    }
    let m = ev.mods;
    if ev.key == Key::Enter && !m.cmd && !m.ctrl && !m.alt && !m.shift {
        on_enter(s, tx);
        return true;
    }
    // A question takes no typing: what it doesn't answer goes nowhere.
    on_key(s, ev, tx) || asking
}

/// The toast button whose chord `ev` is.
fn toast_button(s: &App, ev: &KeyEvent) -> Option<usize> {
    crate::plugin_host::state(s).shared.as_ref().and_then(|sh| sh.borrow().toast.button_for(ev))
}

/// The action a window key ([`rycast_kernel::WindowKey`]) binds to `ev`, if any.
fn window_key(s: &App, ev: &KeyEvent) -> Option<crate::shell::actions::ActionId> {
    let k = s.kernel.hotkeys.window_keys().iter().find(|k| rune::Chord::parse(k.chord).is_ok_and(|c| c.matches(ev)))?;
    k.action.parse().ok()
}

/// A direction the pick can move.
#[derive(Clone, Copy)]
enum Nav {
    Up,
    Down,
    Left,
    Right,
}

/// The arrow keys, and the Emacs keys every macOS field and Raycast know: ⌃N/⌃P down and up,
/// ⌃F/⌃B right and left. ↑/↓ move with any modifier (as before); ←/→ only bare, so ⌥← and ⌘←
/// still reach the caret.
fn nav(ev: &KeyEvent) -> Option<Nav> {
    let m = ev.mods;
    let bare = !m.cmd && !m.ctrl && !m.alt && !m.shift && !m.logo;
    match &ev.key {
        Key::Down => return Some(Nav::Down),
        Key::Up => return Some(Nav::Up),
        Key::Right if bare => return Some(Nav::Right),
        Key::Left if bare => return Some(Nav::Left),
        _ => {}
    }
    if !m.ctrl || m.alt || m.shift || m.logo {
        return None;
    }
    // ⌃N arrives as `Text("n")` with `ctrl` on macOS and as `Command('n')` (with `cmd` set
    // too) elsewhere; see `rune_headless::list_nav`, which reads Ctrl+N/P the same way.
    let letter = match &ev.key {
        Key::Text(t) if !m.cmd && t.chars().count() == 1 => t.chars().next()?.to_ascii_lowercase(),
        Key::Command(c) if !cfg!(target_os = "macos") => *c,
        _ => return None,
    };
    match letter {
        'n' => Some(Nav::Down),
        'p' => Some(Nav::Up),
        'f' => Some(Nav::Right),
        'b' => Some(Nav::Left),
        _ => None,
    }
}

/// Enter, as the keyboard sends it.
pub fn on_enter(s: &mut App, tx: &mut Tx) {
    match s.launcher.phase {
        Phase::Asking { .. } => crate::plugin_host::alert::answer(s, true, tx),
        Phase::Arguments { .. } => super::arguments::submit(s, tx),
        Phase::Open { .. } if super::arguments::inline(s).is_some() => super::arguments::submit(s, tx),
        Phase::Actions { .. } | Phase::Dropdown { .. } => {
            let count = count(s);
            dispatch(s, Event::Submit { count }, tx);
        }
        // An empty list's empty view: ↵ runs its first action.
        Phase::Open { .. } if items::rows(s).is_empty() && s.launcher.stack.last().and_then(Frame::data).is_some_and(|d| d.empty.as_ref().is_some_and(|e| !e.actions.is_empty())) => {
            actions::run_at(s, 0, super::Menu::Top, 0, tx);
        }
        _ if super::then::title(s).is_some() => super::then::run(s, tx),
        _ if s.launcher.stack.last().and_then(Frame::data).is_some_and(ViewData::is_form) => actions::submit_form(s, tx),
        _ if crate::surfaces::quick_ai::showing(s) => crate::surfaces::quick_ai::submit(s),
        _ if crate::surfaces::camera::showing(s) => crate::surfaces::camera::act(s, rycast_control::proto::CameraAction::Photo, None, tx),
        _ => {
            let count = count(s);
            dispatch(s, Event::Submit { count }, tx);
        }
    }
}

/// Pops the top view, restoring the query and pick of the screen below.
pub fn pop(s: &mut App, tx: &mut Tx) {
    let Some(frame) = s.launcher.stack.pop() else { return };
    let mut query = TextEdit::new(frame.saved_query.as_str());
    query.set_caret(frame.saved_query.len());
    query.focused = true;
    s.launcher.query = query;
    dispatch(s, Event::Popped { picked: frame.saved_picked }, tx);
    // The view underneath may be stale (a form above it saved something): render it again.
    // Its rows stay showing until the new ones land.
    if s.launcher.stack.last().is_some_and(|f| matches!(f.source, super::views::Source::Plugin { .. })) {
        crate::plugin_host::render(s, crate::plugin_host::Ask::Render);
    }
}

/// Drops every pushed view: back to root search, with its query and pick as they were.
pub fn pop_to_root(s: &mut App, tx: &mut Tx) {
    if s.launcher.stack.is_empty() {
        return;
    }
    s.launcher.stack.truncate(1);
    pop(s, tx);
}

/// Empties the search field (`clearSearchBar`), as typing it away would.
pub fn clear_search(s: &mut App, tx: &mut Tx) {
    if s.launcher.query.text.is_empty() {
        return;
    }
    s.launcher.query.clear();
    query_changed(s, tx);
}

/// Steps the launcher's state machine and runs the effects it returns.
pub fn dispatch(s: &mut App, ev: Event, tx: &mut Tx) {
    let before = (s.launcher.phase, s.launcher.stack.len());
    for effect in step(&mut s.launcher, ev) {
        match effect {
            Effect::RecordFrontmost => {
                let c = core(s);
                let (input, inbox) = (c.os.input.clone(), c.inbox.clone());
                rune::task::spawn("rycast-frontmost", move || inbox.send(Msg::Frontmost(input.frontmost()))).ok();
            }
            Effect::ShowWindow => {
                crate::plugin_host::clear_toast(s);
                crate::surfaces::welcome::summoned(s);
                crate::shell::window::show(s);
            }
            Effect::HideWindow => {
                crate::plugin_host::clear_toast(s);
                tx.close_window();
            }
            Effect::ClearQuery => {
                s.launcher.query.clear();
                rycast_feature_file_search::dispatch(s, rycast_feature_file_search::Event::Cleared);
            }
            Effect::Rescan => crate::catalog::apps::request(s),
            Effect::Run(i) => {
                if let Some(r) = items::rows(s).into_iter().nth(i) {
                    actions::run_row(s, &r, tx);
                }
            }
            // `action` and the filter's index count what the menu's search field left showing.
            Effect::RunAction { row, menu, action } => {
                if let Some((i, _)) = actions::shown(s, row, menu).get(action) {
                    actions::run_at(s, row, menu, *i, tx);
                }
            }
            Effect::PickFilter(k) => match super::list::choices(s).get(k).copied() {
                Some(i) if crate::surfaces::quick_ai::showing(s) => crate::surfaces::quick_ai::menus::pick_at(s, i),
                Some(i) => crate::plugin_host::live::pick_filter(s, i),
                None => {}
            },
            Effect::ClearFind => s.launcher.find = TextEdit::new(""),
            Effect::Refocus => {
                let menu = matches!(s.launcher.phase, Phase::Actions { .. } | Phase::Dropdown { .. });
                s.launcher.find.focused = menu;
                s.launcher.query.focused = !menu;
                tx.focus(if menu { "find" } else { "query" }, false);
            }
            Effect::Preview => super::peek::load(s),
            Effect::ClosePreview => super::peek::close(s),
            Effect::PopView => pop(s, tx),
            Effect::ClearStack => {
                s.launcher.stack.clear();
                s.launcher.query.focused = true;
            }
            Effect::RunArguments => super::arguments::run(s, tx),
            Effect::DropArguments => super::arguments::close(s),
            Effect::LeaveArguments => super::arguments::leave(s, tx),
        }
    }
    if matches!(s.launcher.phase, Phase::Actions { .. }) && !matches!(before.0, Phase::Actions { .. }) {
        crate::surfaces::welcome::opened_actions(s);
    }
    // A question that was asked while the panel was hidden shows on the next open.
    if matches!(ev, Event::Summon) && matches!(s.launcher.phase, Phase::Open { .. }) && crate::plugin_host::alert::question(s).is_some() {
        dispatch(s, Event::Ask, tx);
    }
    follow_pick(s, &ev, before, tx);
    // The camera runs only while its preview shows.
    crate::surfaces::camera::follow(s);
    crate::plugin_host::live::follow(s);
    super::arguments::follow(s);
}
