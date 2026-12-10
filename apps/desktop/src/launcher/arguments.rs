//! A command's arguments (Raycast's command arguments: `Raycast/API/Arguments`): up to three
//! fields beside the search bar, filled before the command runs. Picking a command that takes
//! arguments (↵, or ⇥ on its row) opens them; so does its hotkey. The launcher's
//! `Phase::Arguments` says they show; what they hold lives here, in [`Args`].

use rune::{El, Key, KeyEvent, TextEdit, Tx, row, text, text_input};
use rycast_catalog::Icon;
use rycast_plugin_runtime::{ArgumentInfo, ArgumentKind};
use rycast_ui::widgets::{ButtonStyle, button};
use rycast_ui::{Palette, type_};

use super::{Event, Phase};
use crate::App;
use crate::shell::actions::{ActionId, Launch};

/// One field's value.
pub enum Input {
    Text(Box<TextEdit>),
    /// A dropdown: the index of its choice.
    Choice(usize),
}

/// The fields showing, and the command they are for.
pub struct Filling {
    pub action: ActionId,
    pub title: String,
    pub icon: Icon,
    pub specs: Vec<ArgumentInfo>,
    pub inputs: Vec<Input>,
    /// Which field has focus (⇥ and ⇧⇥ move it).
    pub focus: usize,
    /// How the command was started, its query and context: what it runs with.
    pub launch: Launch,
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

/// Opens the fields for `action`, filled from what `launch` already has.
pub fn open(s: &mut App, action: ActionId, title: String, icon: Icon, specs: Vec<ArgumentInfo>, launch: Launch, tx: &mut Tx) {
    let mut text = launch.text.clone();
    let inputs: Vec<Input> = specs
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
    let focus = first_empty(&specs, &inputs).unwrap_or(0);
    s.launcher.args = Args::Filling(Box::new(Filling { action, title, icon, specs, inputs, focus, launch }));
    s.launcher.query.focused = false;
    super::view::dispatch(s, Event::FillArguments, tx);
    tx.focus(key(focus), false);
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

/// ↵ in any field: runs the command, or moves to a required field left empty.
pub fn submit(s: &mut App, tx: &mut Tx) {
    let Some(f) = filling_mut(s) else { return };
    let missing = (0..f.specs.len()).find(|&i| f.specs[i].required && matches!(&f.inputs[i], Input::Text(t) if t.text.trim().is_empty()));
    if let Some(i) = missing {
        f.focus = i;
        let name = f.specs[i].placeholder.clone();
        tx.focus(key(i), false);
        crate::plugin_host::toast(s, format!("{name} is required"));
        return;
    }
    let count = super::view::count(s);
    super::view::dispatch(s, Event::Submit { count }, tx);
}

/// Runs the command with the fields' values (the launcher's `Effect::RunArguments`).
pub fn run(s: &mut App, tx: &mut Tx) {
    let Args::Filling(f) = std::mem::take(&mut s.launcher.args) else { return };
    s.launcher.query.focused = true;
    let Filling { action, specs, inputs, mut launch, .. } = *f;
    launch.text = None;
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
}

/// Drops the fields (escape, or the panel closed).
pub fn close(s: &mut App) {
    s.launcher.args = Args::Closed;
    s.launcher.query.focused = true;
}

/// ⇥ from the window: on a root row whose command takes arguments, opens them (before Quick AI
/// takes ⇥); among the fields, moves to the next (⇧⇥ the previous).
pub fn tab(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let m = ev.mods;
    if ev.key != Key::Tab || m.cmd || m.ctrl || m.alt {
        return false;
    }
    match s.launcher.phase {
        Phase::Arguments { .. } => {
            let Some(f) = filling_mut(s) else { return false };
            let n = f.inputs.len().max(1);
            f.focus = if m.shift { (f.focus + n - 1) % n } else { (f.focus + 1) % n };
            tx.focus(key(f.focus), false);
            true
        }
        Phase::Open { picked } if s.launcher.stack.is_empty() && !m.shift => {
            let Some(row) = super::items::rows(s).into_iter().nth(picked) else { return false };
            let id = match &row.target {
                super::items::Target::Action(id @ ActionId::PluginCommand { .. }) => id.clone(),
                _ => return false,
            };
            crate::plugin_host::ask_arguments(s, &id, Launch::new(crate::shell::actions::LaunchType::Launcher).query(&s.launcher.query.text.clone()), tx)
        }
        _ => false,
    }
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

fn field_key(s: &mut App, i: usize, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if ev.key == Key::Escape {
        let depth = s.launcher.stack.len();
        super::view::dispatch(s, Event::Escape { depth }, tx);
        return true;
    }
    if let Some(f) = filling_mut(s) {
        f.focus = i;
    }
    false
}

/// The search bar while the fields show: the command's icon and title, then each field.
pub fn bar(s: &App, bar: El, p: &Palette) -> El {
    let Some(f) = filling(s) else { return bar };
    let mut bar = bar.child(crate::images::icon(s, &f.icon, 22.0, false, p)).child(text(f.title.as_str()).font(type_::SEARCH).color(p.text).truncate().max_w(220.0));
    for (i, (a, input)) in f.specs.iter().zip(&f.inputs).enumerate() {
        let hint = if a.required { a.placeholder.clone() } else { format!("{} (optional)", a.placeholder) };
        let field = match (input, &a.kind) {
            (Input::Text(t), kind) => {
                let mut field = text_input(t, type_::BODY.lh(22.0))
                    .key(key(i))
                    .label(a.placeholder.as_str())
                    .single_line()
                    .w(150.0)
                    .px(10.0)
                    .py(5.0)
                    .radius(7.0)
                    .fill(p.control)
                    .color(p.text)
                    .placeholder(hint, p.tertiary_text)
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
                button(key(i), &format!("{shown} ▾"), ButtonStyle::Plain, p).label(a.placeholder.as_str()).focusable(true).on_key(move |s: &mut App, ev: &KeyEvent, tx: &mut Tx| {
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
        bar = bar.child(field);
    }
    bar.child(row().grow(1.0))
}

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
