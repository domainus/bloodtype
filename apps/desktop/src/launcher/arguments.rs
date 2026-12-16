//! A command's arguments (Raycast's command arguments: `Raycast/API/Arguments`): up to three
//! fields beside the search bar, filled before the command runs. They show inline as soon as a
//! root row whose command takes them is picked, after what was typed, as in Raycast and
//! Tinycast (`docs/features/palette.md` § Inline row arguments): ⇥ or → at the query's end walks
//! into them, ↵ runs the command with them (or moves to a required one left empty), and moving
//! the pick takes them away. A launch that needs them with no such row picked (its hotkey,
//! `rycast run`) shows them in place of the search field instead. The launcher's
//! `Phase::Arguments` says the keyboard is in them; what they hold lives here, in [`Args`].

use rune::tok::TextStyle;
use rune::{El, Key, KeyEvent, TextEdit, Tx, el, row, text, text_input};
use rycast_catalog::Icon;
use rycast_plugin_runtime::{ArgumentInfo, ArgumentKind, CommandInfo};
use rycast_ui::widgets::{chevron, magnifier};
use rycast_ui::{Palette, type_};

use super::{Event, Phase};
use crate::App;
use crate::shell::actions::{ActionId, Launch, LaunchType};

/// One field's value.
pub enum Input {
    Text(Box<TextEdit>),
    /// A dropdown: the index of its choice.
    Choice(usize),
}

/// Where the fields came from, which decides where they show and how they go.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// The picked root row's command: they sit after the query while that row is picked.
    Row,
    /// A launch that needs them (a hotkey, `rycast run`): they take the search field's place
    /// until the command runs or escape drops them.
    Launch,
}

/// The fields showing, and the command they are for.
pub struct Filling {
    pub action: ActionId,
    pub title: String,
    pub icon: Icon,
    pub specs: Vec<ArgumentInfo>,
    pub inputs: Vec<Input>,
    /// Which field has (or last had) focus.
    pub focus: usize,
    /// How the command was started, its query and context: what it runs with.
    pub launch: Launch,
    pub origin: Origin,
}

#[derive(Default)]
pub enum Args {
    #[default]
    Closed,
    Filling(Box<Filling>),
}

fn key(i: usize) -> String {
    format!("arg-{i}")
}

/// The fields for `info`, filled from what `launch` already has.
fn fields(action: ActionId, info: CommandInfo, launch: Launch, origin: Origin) -> Filling {
    let mut text = launch.text.clone();
    let inputs: Vec<Input> = info
        .arguments
        .iter()
        .map(|a| match &a.kind {
            ArgumentKind::Dropdown(choices) => {
                let given = launch.arguments.get(&a.name);
                Input::Choice(given.and_then(|v| choices.iter().position(|(_, value)| value == v)).unwrap_or(0))
            }
            kind => {
                let typed = if *kind == ArgumentKind::Text { text.take() } else { None };
                let value = launch.arguments.get(&a.name).cloned().or(typed).unwrap_or_default();
                let mut t = TextEdit::new(value.as_str());
                t.set_caret(value.len());
                Input::Text(Box::new(t))
            }
        })
        .collect();
    let focus = first_empty(&info.arguments, &inputs).unwrap_or(0);
    Filling { action, title: info.title, icon: info.icon, specs: info.arguments, inputs, focus, launch, origin }
}

/// Puts the keyboard in field `i` (the launcher's `Phase::Arguments`).
fn enter(s: &mut App, i: usize, tx: &mut Tx) {
    let Some(f) = filling_mut(s) else { return };
    f.focus = i;
    s.launcher.query.focused = false;
    if !matches!(s.launcher.phase, Phase::Arguments { .. }) {
        super::view::dispatch(s, Event::FillArguments, tx);
    }
    tx.focus(key(i), false);
}

/// A launch of `action` needs its fields filled: the picked row's own, when that row is the
/// command (⌘K's Open on it), else fields in the search field's place.
pub fn open(s: &mut App, action: ActionId, info: CommandInfo, launch: Launch, tx: &mut Tx) {
    if inline(s).is_some_and(|f| f.action == action) {
        submit(s, tx);
        return;
    }
    let f = fields(action, info, launch, Origin::Launch);
    let focus = f.focus;
    s.launcher.args = Args::Filling(Box::new(f));
    enter(s, focus, tx);
}

/// The picked root row's command, when it takes arguments.
fn picked_command(s: &App) -> Option<(ActionId, CommandInfo)> {
    let picked = match s.launcher.phase {
        Phase::Open { picked } | Phase::Actions { row: picked, .. } | Phase::Dropdown { row: picked, .. } | Phase::Arguments { picked } if s.launcher.stack.is_empty() => picked,
        _ => return None,
    };
    let row = super::items::rows(s).into_iter().nth(picked)?;
    let super::items::Target::Action(id @ ActionId::PluginCommand { .. }) = row.target else { return None };
    let info = crate::plugin_host::arguments_of(s, &id)?;
    Some((id, info))
}

/// After every launcher event: the picked root row's fields show while it stays picked, empty
/// when it was just picked, and go when the pick moves off it.
pub fn follow(s: &mut App) {
    if !matches!(s.launcher.phase, Phase::Open { .. } | Phase::Actions { .. } | Phase::Dropdown { .. }) {
        return;
    }
    if !crate::plugin_host::any_arguments(s) {
        s.launcher.args = Args::Closed;
        return;
    }
    match picked_command(s) {
        Some((id, _)) if matches!(&s.launcher.args, Args::Filling(f) if f.origin == Origin::Row && f.action == id) => {}
        Some((id, info)) => s.launcher.args = Args::Filling(Box::new(fields(id, info, Launch::new(LaunchType::Launcher), Origin::Row))),
        None => s.launcher.args = Args::Closed,
    }
}

/// The fields showing after the query: the picked root row's own.
pub fn inline(s: &App) -> Option<&Filling> {
    let f = filling(s).filter(|f| f.origin == Origin::Row)?;
    let still = picked_command(s).is_some_and(|(id, _)| id == f.action);
    still.then_some(f)
}

/// Whether any argument fields show (`rycast form set` fills them then).
pub fn showing(s: &App) -> bool {
    matches!(s.launcher.phase, Phase::Arguments { .. }) || inline(s).is_some()
}

/// The first required field left empty, else the first empty one.
fn first_empty(specs: &[ArgumentInfo], inputs: &[Input]) -> Option<usize> {
    let empty = |i: usize| matches!(&inputs[i], Input::Text(t) if t.text.trim().is_empty());
    (0..specs.len()).find(|&i| specs[i].required && empty(i)).or_else(|| (0..specs.len()).find(|&i| empty(i)))
}

fn filling(s: &App) -> Option<&Filling> {
    match &s.launcher.args {
        Args::Filling(f) => Some(f),
        Args::Closed => None,
    }
}

fn filling_mut(s: &mut App) -> Option<&mut Filling> {
    match &mut s.launcher.args {
        Args::Filling(f) => Some(f),
        Args::Closed => None,
    }
}

/// ↵ in a field, or on the row whose fields show: runs the command, or moves to a required
/// field left empty (Tinycast focuses it rather than launching a half-filled row).
pub fn submit(s: &mut App, tx: &mut Tx) {
    let in_fields = matches!(s.launcher.phase, Phase::Arguments { .. });
    let Some(f) = filling_mut(s) else { return };
    let missing = (0..f.specs.len()).find(|&i| f.specs[i].required && matches!(&f.inputs[i], Input::Text(t) if t.text.trim().is_empty()));
    if let Some(i) = missing {
        let name = f.specs[i].placeholder.clone();
        enter(s, i, tx);
        if in_fields {
            crate::plugin_host::toast(s, format!("{name} is required"));
        }
        return;
    }
    if in_fields {
        let count = super::view::count(s);
        super::view::dispatch(s, Event::Submit { count }, tx);
    } else {
        run(s, tx);
    }
}

/// Runs the command with the fields' values (the launcher's `Effect::RunArguments`, or ↵ on
/// the row).
pub fn run(s: &mut App, tx: &mut Tx) {
    let Args::Filling(f) = std::mem::take(&mut s.launcher.args) else { return };
    s.launcher.query.focused = true;
    let Filling { action, specs, inputs, mut launch, origin, .. } = *f;
    launch.text = None;
    // Searched for, the command learns what found it.
    if origin == Origin::Row {
        launch.query = Some(s.launcher.query.text.clone());
    }
    for (a, input) in specs.iter().zip(inputs) {
        let value = match (input, &a.kind) {
            (Input::Text(t), _) => t.text.clone(),
            (Input::Choice(i), ArgumentKind::Dropdown(choices)) => choices.get(i).map(|(_, v)| v.clone()).unwrap_or_default(),
            (Input::Choice(_), _) => String::new(),
        };
        launch.arguments.insert(a.name.clone(), value);
    }
    if let Err(e) = crate::shell::actions::run(s, &action, launch, tx) {
        crate::plugin_host::toast(s, e);
    }
    follow(s);
}

/// Drops the fields (the panel closed, or a question covers them).
pub fn close(s: &mut App) {
    s.launcher.args = Args::Closed;
    s.launcher.query.focused = true;
}

/// The keyboard left the fields (escape, the pick moved, ⇥ past the last): the row's fields
/// stay with their values, a launch's go.
pub fn leave(s: &mut App, tx: &mut Tx) {
    if filling(s).is_some_and(|f| f.origin == Origin::Launch) {
        s.launcher.args = Args::Closed;
    }
    s.launcher.query.focused = true;
    tx.focus("query", false);
}

/// ⇥ from the window: on the row whose fields show, walks into the first; among the fields,
/// moves to the next (⇧⇥ the previous). Past either end of the row's fields it goes back to the
/// query, as Tinycast's ring does; a launch's fields wrap. Before Quick AI takes ⇥.
pub fn tab(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let m = ev.mods;
    if ev.key != Key::Tab || m.cmd || m.ctrl || m.alt {
        return false;
    }
    match s.launcher.phase {
        Phase::Arguments { .. } => {
            let Some(f) = filling(s) else { return false };
            let n = f.inputs.len().max(1);
            let next = match (f.origin, m.shift) {
                (Origin::Launch, false) => Some((f.focus + 1) % n),
                (Origin::Launch, true) => Some((f.focus + n - 1) % n),
                (Origin::Row, false) => Some(f.focus + 1).filter(|&j| j < n),
                (Origin::Row, true) => f.focus.checked_sub(1),
            };
            match next {
                Some(j) => enter(s, j, tx),
                None => back(s, tx),
            }
            true
        }
        Phase::Open { .. } if !m.shift && inline(s).is_some() => {
            enter(s, 0, tx);
            true
        }
        _ => false,
    }
}

/// → at the query's end walks into the row's first field (Tinycast's arrows continue ⇥'s ring).
pub fn arrow(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let m = ev.mods;
    let q = &s.launcher.query;
    let at_end = q.anchor == q.focus && q.focus == q.text.len();
    if ev.key != Key::Right || m.cmd || m.ctrl || m.alt || m.shift || !at_end || !matches!(s.launcher.phase, Phase::Open { .. }) || inline(s).is_none() {
        return false;
    }
    enter(s, 0, tx);
    true
}

/// Back to the query from the fields.
fn back(s: &mut App, tx: &mut Tx) {
    let depth = s.launcher.stack.len();
    super::view::dispatch(s, Event::Escape { depth }, tx);
}

fn text_mut(s: &mut App, i: usize) -> &mut TextEdit {
    // The scratch edit stands in when the fields closed under the editor.
    if let Args::Filling(f) = &mut s.launcher.args
        && let Some(Input::Text(t)) = f.inputs.get_mut(i)
    {
        return t;
    }
    &mut s.launcher.scratch
}

/// A key in field `i`: escape goes back to the query (a launch's fields go), ↑/↓ move the pick
/// off the row and take its fields with them, and ← at a field's start or → at its end step to
/// the field beside it, as ⇥ does.
fn field_key(s: &mut App, i: usize, ev: &KeyEvent, tx: &mut Tx) -> bool {
    // A click put the caret here: the keyboard is in the fields now.
    if !matches!(s.launcher.phase, Phase::Arguments { .. }) && filling(s).is_some() {
        enter(s, i, tx);
    }
    if let Some(f) = filling_mut(s) {
        f.focus = i;
    }
    let Some(f) = filling(s) else { return false };
    let (origin, n) = (f.origin, f.inputs.len());
    let (at_start, at_end) = match f.inputs.get(i) {
        Some(Input::Text(t)) => (t.anchor == t.focus && t.focus == 0, t.anchor == t.focus && t.focus == t.text.len()),
        _ => (true, true),
    };
    let m = ev.mods;
    let bare = !m.cmd && !m.ctrl && !m.alt && !m.shift;
    match ev.key {
        Key::Escape => back(s, tx),
        Key::Up | Key::Down if origin == Origin::Row => {
            let delta = if ev.key == Key::Up { -1 } else { 1 };
            let count = super::view::count(s);
            tx.instant();
            super::view::dispatch(s, Event::Move { delta, count }, tx);
        }
        Key::Left if bare && at_start && i > 0 => enter(s, i - 1, tx),
        Key::Left if bare && at_start && origin == Origin::Row => back(s, tx),
        Key::Right if bare && at_end && i + 1 < n => enter(s, i + 1, tx),
        _ => return false,
    }
    true
}

/// The search bar while a launch's fields show, as Raycast's: what was typed (else the
/// command's title), the command's icon, then the fields.
pub fn bar(s: &App, bar: El, p: &Palette) -> El {
    let Some(f) = filling(s) else { return bar };
    let typed = s.launcher.query.text.trim();
    let lead = if typed.is_empty() { f.title.as_str() } else { typed };
    bar.gap(10.0).child(magnifier(p)).child(text(lead).font(type_::search()).color(p.text).truncate().max_w(240.0)).child(crate::images::icon(s, &f.icon, 22.0, false, p)).children(chips(f, p)).child(row().grow(1.0))
}

/// Root search's bar with the picked row's fields after the query: the field, sized to what
/// was typed (Tinycast's `.afterQuery`), the row's icon anchoring the fields to it, then the
/// fields.
pub fn beside(s: &App, f: &Filling, bar: El, query: El, p: &Palette) -> El {
    bar.gap(10.0).child(magnifier(p)).child(query).child(crate::images::icon(s, &f.icon, 22.0, false, p)).children(chips(f, p)).child(row().grow(1.0))
}

/// Each field as a rounded chip sized to its placeholder; an optional one wears a small "?" at
/// its corner.
fn chips(f: &Filling, p: &Palette) -> Vec<El> {
    let mut out = Vec::new();
    for (i, (a, input)) in f.specs.iter().zip(&f.inputs).enumerate() {
        // Wide enough for the placeholder at the bar's size, as Raycast's chips are.
        let w = (a.placeholder.chars().count() as f32 * 9.5 + 26.0).clamp(84.0, 200.0);
        let field = match (input, &a.kind) {
            (Input::Text(t), kind) => {
                let mut field = text_input(t, CHIP)
                    .key(key(i))
                    .label(a.placeholder.as_str())
                    .single_line()
                    .w(w)
                    .py(5.0)
                    .px(9.0)
                    .radius(7.0)
                    .fill(p.control)
                    .color(p.text)
                    .placeholder(a.placeholder.clone(), p.tertiary_text)
                    .focus_within_ring(1.0, 0.0, p.focus)
                    .on_edit(move |s: &mut App| text_mut(s, i))
                    .on_input_key(move |s: &mut App, ev: &KeyEvent, tx: &mut Tx| field_key(s, i, ev, tx))
                    .on_submit(submit);
                if *kind == ArgumentKind::Password {
                    field = field.secure();
                }
                field
            }
            (Input::Choice(c), ArgumentKind::Dropdown(choices)) => {
                let n = choices.len().max(1);
                let shown = choices.get(*c).map_or("", |(title, _)| title.as_str());
                row()
                    .key(key(i))
                    .h(32.0)
                    .pl(10.0)
                    .pr(7.0)
                    .gap(6.0)
                    .center_y()
                    .radius(7.0)
                    .fill(p.control)
                    .focus_within_ring(1.0, 0.0, p.focus)
                    .child(text(shown).font(CHIP).color(p.text))
                    .child(chevron(false, p))
                    .label(a.placeholder.as_str())
                    .focusable(true)
                    .on_key(move |s: &mut App, ev: &KeyEvent, tx: &mut Tx| {
                        let step = match ev.key {
                            Key::Down => 1,
                            Key::Up => n - 1,
                            Key::Enter => {
                                submit(s, tx);
                                return true;
                            }
                            _ => return field_key(s, i, ev, tx),
                        };
                        if let Some(Filling { inputs, focus, .. }) = filling_mut(s)
                            && let Some(Input::Choice(c)) = inputs.get_mut(i)
                        {
                            *c = (*c + step) % n;
                            *focus = i;
                        }
                        true
                    })
            }
            (Input::Choice(_), _) => continue,
        };
        // Raycast marks an optional argument with a "?" badge on the chip's top-right corner.
        let chip = if a.required {
            field
        } else {
            let badge = row().size(14.0, 14.0).center().radius(7.0).fill(p.raised.alpha(1.0)).border(1.0, p.border).child(text("?").font(BADGE).color(p.secondary_text));
            el().child(field).child(badge.pin(None, Some(-5.0), Some(-5.0), None))
        };
        out.push(chip);
    }
    out
}

/// The chips' text: a little smaller than the search field's.
const CHIP: TextStyle = TextStyle::new(16.0, 400.0).lh(22.0);
const BADGE: TextStyle = TextStyle::new(9.5, 600.0).lh(12.0);

/// `rycast launcher`'s view of the fields: each placeholder and its value.
pub fn report(s: &App) -> Vec<String> {
    let Some(f) = filling(s) else { return Vec::new() };
    f.specs
        .iter()
        .zip(&f.inputs)
        .map(|(a, input)| {
            let value = match (input, &a.kind) {
                (Input::Text(_), ArgumentKind::Password) => "••••".to_owned(),
                (Input::Text(t), _) => t.text.clone(),
                (Input::Choice(c), ArgumentKind::Dropdown(choices)) => choices.get(*c).map(|(t, _)| t.clone()).unwrap_or_default(),
                (Input::Choice(_), _) => String::new(),
            };
            format!("{}{}: {value}", a.placeholder, if a.required { "*" } else { "" })
        })
        .collect()
}

/// `rycast form set NAME VALUE` while the fields show: sets the argument named (or placeholdered)
/// `field`. False when no field matches.
pub fn set(s: &mut App, field: &str, value: &str) -> Result<(), String> {
    let Some(f) = filling_mut(s) else { return Err("no arguments are showing".into()) };
    let i = f.specs.iter().position(|a| a.name == field || a.placeholder.eq_ignore_ascii_case(field)).ok_or_else(|| format!("no argument `{field}`"))?;
    match (&mut f.inputs[i], &f.specs[i].kind) {
        (Input::Text(t), _) => {
            **t = TextEdit::new(value);
            t.set_caret(value.len());
        }
        (Input::Choice(c), ArgumentKind::Dropdown(choices)) => {
            *c = choices.iter().position(|(t, v)| v == value || t.eq_ignore_ascii_case(value)).ok_or_else(|| format!("`{field}` has no choice `{value}`"))?;
        }
        (Input::Choice(_), _) => {}
    }
    Ok(())
}
