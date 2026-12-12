//! Plugin forms: the fields a form view declares ([`FormField`]), the control each keeps
//! ([`Field`]), where a control's first value comes from (a re-render keeps what the user
//! changed; a draft or a stored value beats the plugin's `value`), and the form's view.
//!
//! The field set follows Raycast's `Form` (TextField, TextArea, PasswordField, Checkbox,
//! Dropdown, DatePicker, TagPicker, FilePicker, Separator, Description; `error`, `info`,
//! `storeValue`, `autoFocus`, `enableDrafts`, `LinkAccessory`). Differences, on purpose: a date
//! is typed, not picked from a calendar (`tomorrow`, `next fri`, read by the calculator, as a
//! launcher is driven from the keyboard), and values cross to JavaScript as JSON (a date as ISO
//! 8601 text, never a `Date`).

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

use jiff::Zoned;
use rune::{El, FileDialogOptions, Key, KeyEvent, TextEdit, Tx, col, el, row, spacer, text, text_input};
use rycast_calc::Precision;
use rycast_kernel::{Feature, KernelBuilder, Slot};
use rycast_store::Doc;
use rycast_ui::widgets::{ButtonStyle, button, checkbox, chevron, info_mark};
use rycast_ui::{Palette, type_};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value as Json};

use super::views::{Content, Frame, Source, ViewData};
use super::{Event, actions, view};
use crate::App;
use crate::shell::core::core;

/// A form control, as the contract's `FormField` describes it.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(from = "FieldSpec")]
pub struct FormField {
    pub id: String,
    pub title: String,
    pub kind: FieldKind,
    pub placeholder: Option<String>,
    pub value: Option<Json>,
    pub error: Option<String>,
    pub info: Option<String>,
    /// Start from the value the form was last submitted with (`storeValue`).
    pub store_value: bool,
    pub auto_focus: bool,
}

/// What kind of control a form field is, parsed from its `type`.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum FieldKind {
    #[default]
    Text,
    /// Several lines: Enter starts a new line, ⌘↵ submits.
    TextArea,
    Password,
    Checkbox,
    Dropdown { options: Vec<String> },
    /// `date` (a day) or `datetime` (a day and a clock time).
    Date(Precision),
    /// Any of `options`.
    Tags { options: Vec<String> },
    /// The system's open panel: `file` or `folder`.
    Paths { pick: Pick, multiple: bool },
    Separator,
    Description { text: String },
}

/// What a path field's open panel chooses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    Files,
    Folders,
}

impl FieldKind {
    /// A separator or description: shown, never in the values.
    fn is_shown_only(&self) -> bool {
        matches!(self, FieldKind::Separator | FieldKind::Description { .. })
    }
}

/// A form field as plugins write it.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct FieldSpec {
    id: String,
    title: String,
    #[serde(rename = "type")]
    kind: String,
    placeholder: Option<String>,
    value: Option<Json>,
    options: Vec<String>,
    text: String,
    multiple: bool,
    error: Option<String>,
    info: Option<String>,
    store_value: bool,
    auto_focus: bool,
}

impl From<FieldSpec> for FormField {
    fn from(f: FieldSpec) -> Self {
        let kind = match f.kind.as_str() {
            "textarea" => FieldKind::TextArea,
            "password" => FieldKind::Password,
            "checkbox" => FieldKind::Checkbox,
            "dropdown" => FieldKind::Dropdown { options: f.options },
            "date" => FieldKind::Date(Precision::Day),
            "datetime" => FieldKind::Date(Precision::Minute),
            "tags" => FieldKind::Tags { options: f.options },
            "file" => FieldKind::Paths { pick: Pick::Files, multiple: f.multiple },
            "folder" => FieldKind::Paths { pick: Pick::Folders, multiple: f.multiple },
            "separator" => FieldKind::Separator,
            "description" => FieldKind::Description { text: f.text },
            _ => FieldKind::Text,
        };
        FormField {
            id: f.id,
            title: f.title,
            kind,
            placeholder: f.placeholder,
            value: f.value,
            error: f.error,
            info: f.info,
            store_value: f.store_value,
            auto_focus: f.auto_focus,
        }
    }
}

/// One control's state.
pub enum Input {
    Text(Box<TextEdit>),
    Check(bool),
    Choice(usize),
    /// What was typed, and the moment it reads as (none: empty, or not a date).
    Date { edit: Box<TextEdit>, at: Option<Zoned> },
    /// Which of the field's options are on.
    Tags(Vec<bool>),
    Paths { paths: Vec<String>, dialog: Dialog },
    /// A separator or description.
    Shown,
}

/// A path field's open panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dialog {
    Closed,
    /// Showing: the panel's focus loss mustn't dismiss the launcher.
    Showing,
}

/// A control, and the error the plugin gave it (dropped once the user changes the control).
pub struct Field {
    pub input: Input,
    pub error: Option<String>,
}

/// The controls for `specs`. A re-render (`before` set) keeps each control the user may have
/// changed, unless the plugin changed that field's `value`; text fields keep their caret. A
/// first render starts each field from `seeds` (a draft or stored values), else its `value`.
pub fn build(specs: &[FormField], before: Option<(&[FormField], Vec<Field>)>, seeds: &Map<String, Json>) -> Vec<Field> {
    let mut old: HashMap<&str, (&FormField, Field)> = HashMap::new();
    let first = before.is_none();
    if let Some((old_specs, fields)) = before {
        for (spec, field) in old_specs.iter().zip(fields) {
            old.insert(spec.id.as_str(), (spec, field));
        }
    }
    let mut fields: Vec<Field> = specs
        .iter()
        .map(|spec| {
            let input = match old.remove(spec.id.as_str()) {
                Some((was, field)) if was.value == spec.value => carry(was, field.input, spec),
                _ => seed(spec, seeds.get(&spec.id).or(spec.value.as_ref())),
            };
            Field { input, error: spec.error.clone() }
        })
        .collect();
    if first {
        let wanted = specs.iter().position(|f| f.auto_focus).or_else(|| fields.iter().position(|f| text_edit(&f.input).is_some()));
        if let Some(t) = wanted.and_then(|i| text_edit_mut(&mut fields[i].input)) {
            t.focused = true;
        }
    }
    fields
}

/// The field to focus with `tx.focus` on a first render: an `autoFocus` field that isn't text
/// (a text field takes focus through its editor's own flag).
pub fn focus_key(specs: &[FormField], fields: &[Field]) -> Option<String> {
    let i = specs.iter().position(|f| f.auto_focus)?;
    text_edit(&fields.get(i)?.input).is_none().then(|| control_key(i, &specs[i].kind))
}

/// A re-render's control for a field that was showing.
fn carry(was: &FormField, input: Input, spec: &FormField) -> Input {
    match (&spec.kind, input) {
        (FieldKind::Text | FieldKind::TextArea | FieldKind::Password, Input::Text(t)) => Input::Text(t),
        (FieldKind::Date(_), Input::Date { edit, at }) => Input::Date { edit, at },
        (_, input) => seed(spec, value(was, &input).as_ref()),
    }
}

/// A control starting at `v`.
fn seed(spec: &FormField, v: Option<&Json>) -> Input {
    let s = v.and_then(Json::as_str).unwrap_or_default();
    let strings: Vec<&str> = match v {
        Some(Json::Array(xs)) => xs.iter().filter_map(Json::as_str).collect(),
        Some(Json::String(x)) if !x.is_empty() => vec![x.as_str()],
        _ => Vec::new(),
    };
    match &spec.kind {
        FieldKind::Text | FieldKind::TextArea | FieldKind::Password => Input::Text(Box::new(unfocused(s))),
        FieldKind::Checkbox => Input::Check(v.and_then(Json::as_bool).unwrap_or(false)),
        FieldKind::Dropdown { options } => Input::Choice(options.iter().position(|o| o == s).unwrap_or(0)),
        FieldKind::Date(precision) => {
            let at = iso(s);
            let shown = at.as_ref().map_or_else(|| s.to_owned(), |z| typed(z, *precision));
            Input::Date { edit: Box::new(unfocused(&shown)), at }
        }
        FieldKind::Tags { options } => Input::Tags(options.iter().map(|o| strings.contains(&o.as_str())).collect()),
        FieldKind::Paths { .. } => Input::Paths { paths: strings.into_iter().map(str::to_owned).collect(), dialog: Dialog::Closed },
        FieldKind::Separator | FieldKind::Description { .. } => Input::Shown,
    }
}

fn unfocused(s: &str) -> TextEdit {
    let mut t = TextEdit::new(s);
    t.focused = false;
    t
}

fn text_edit(input: &Input) -> Option<&TextEdit> {
    match input {
        Input::Text(t) | Input::Date { edit: t, .. } => Some(t),
        _ => None,
    }
}

fn text_edit_mut(input: &mut Input) -> Option<&mut TextEdit> {
    match input {
        Input::Text(t) | Input::Date { edit: t, .. } => Some(t),
        _ => None,
    }
}

/// A field's value as `onSubmit` and `onChange` receive it; none for a separator or description.
pub fn value(spec: &FormField, input: &Input) -> Option<Json> {
    let strings = |xs: &mut dyn Iterator<Item = &String>| Json::Array(xs.map(|x| Json::String(x.clone())).collect());
    Some(match (input, &spec.kind) {
        (Input::Shown, _) => return None,
        (Input::Text(t), _) => Json::String(t.text.clone()),
        (Input::Check(b), _) => Json::Bool(*b),
        (Input::Choice(i), FieldKind::Dropdown { options }) => Json::String(options.get(*i).cloned().unwrap_or_default()),
        (Input::Date { at: Some(z), .. }, FieldKind::Date(precision)) => Json::String(out(z, *precision)),
        (Input::Tags(on), FieldKind::Tags { options }) => strings(&mut options.iter().zip(on).filter(|(_, on)| **on).map(|(o, _)| o)),
        (Input::Paths { paths, .. }, _) => strings(&mut paths.iter()),
        _ => Json::Null,
    })
}

/// Every value of a form.
pub fn values(specs: &[FormField], fields: &[Field]) -> Map<String, Json> {
    specs.iter().zip(fields).filter_map(|(f, v)| Some((f.id.clone(), value(f, &v.input)?))).collect()
}

// --- Dates -------------------------------------------------------------------------------------

/// ISO 8601 as values carry it: `2026-12-24`, `2026-12-24T09:00:00-05:00`, `2026-12-24 09:00`.
fn iso(s: &str) -> Option<Zoned> {
    let s = s.trim();
    let tz = jiff::tz::TimeZone::system();
    if let Ok(z) = s.parse::<Zoned>() {
        return Some(z);
    }
    if let Ok(t) = s.parse::<jiff::Timestamp>() {
        return Some(t.to_zoned(tz));
    }
    if let Ok(dt) = s.parse::<jiff::civil::DateTime>() {
        return dt.to_zoned(tz).ok();
    }
    s.parse::<jiff::civil::Date>().ok().and_then(|d| d.to_zoned(tz).ok())
}

/// What a date field holds after ↑ ↓ or a stored value: ISO, which reads back exactly.
fn typed(z: &Zoned, precision: Precision) -> String {
    match precision {
        Precision::Day => z.strftime("%Y-%m-%d").to_string(),
        Precision::Minute => z.strftime("%Y-%m-%d %H:%M").to_string(),
    }
}

/// The value a date field hands the plugin.
fn out(z: &Zoned, precision: Precision) -> String {
    match precision {
        Precision::Day => z.strftime("%Y-%m-%d").to_string(),
        Precision::Minute => z.strftime("%Y-%m-%dT%H:%M:%S%:z").to_string(),
    }
}

/// How a read date is shown under its field.
fn spoken(z: &Zoned, precision: Precision) -> String {
    match precision {
        Precision::Day => z.strftime("%a, %b %-d, %Y").to_string(),
        Precision::Minute => z.strftime("%a, %b %-d, %Y at %-I:%M %p").to_string(),
    }
}

/// Reads typed text as a date: ISO first, else whatever the calculator reads as a moment.
fn read_date(s: &App, text: &str) -> Option<Zoned> {
    if text.trim().is_empty() {
        return None;
    }
    iso(text).or_else(|| rycast_feature_calculator::moment(s, text).map(|(z, _)| z))
}

// --- Drafts and stored values ------------------------------------------------------------------

/// What Rycast remembers of one plugin's forms, by view id.
type Memory = BTreeMap<String, Remembered>;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Remembered {
    /// What was typed when the form was last left unsubmitted (views with `drafts`).
    draft: Map<String, Json>,
    /// The last submitted value of each `storeValue` field.
    stored: Map<String, Json>,
}

/// In each plugin's own store folder, beside its `Store` data.
const FORMS: Doc<Memory> = Doc::new("forms");

/// Each plugin's form memory, read from disk the first time one of its forms opens.
#[derive(Default)]
pub struct FormsState {
    plugins: HashMap<String, Memory>,
}

static FORMS_SLOT: Slot<FormsState> = Slot::new();

pub struct FormsFeature;

impl Feature<App> for FormsFeature {
    fn id(&self) -> &'static str {
        "forms"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.register_slot(&FORMS_SLOT);
    }
}

fn memory<'a>(s: &'a mut App, plugin: &str) -> &'a mut Memory {
    let store = core(s).store.scope("plugins").scope(plugin);
    s.kernel.slots.get_mut(&FORMS_SLOT).plugins.entry(plugin.to_owned()).or_insert_with(|| store.read(&FORMS))
}

fn save(s: &mut App, plugin: &str) {
    let store = core(s).store.scope("plugins").scope(plugin);
    if let Some(m) = s.kernel.slots.get(&FORMS_SLOT).plugins.get(plugin) {
        store.write(&FORMS, m);
    }
}

/// Where a plugin form's first render starts: its stored values, then its draft over them.
pub fn seeds(s: &mut App, plugin: &str, view: &str, data: &ViewData) -> Map<String, Json> {
    let remembered = memory(s, plugin).get(view).cloned().unwrap_or_default();
    let mut seeds = remembered.stored;
    if data.drafts {
        seeds.extend(remembered.draft);
    }
    seeds
}

/// The top form is being submitted: stores its `storeValue` fields and drops its draft.
pub fn submitted(s: &mut App) {
    let Some(frame) = s.launcher.stack.last() else { return };
    let (Source::Plugin { plugin, view }, Content::Ready { data, fields, .. }) = (&frame.source, &frame.content) else { return };
    let (plugin, view) = (plugin.clone(), view.clone());
    let stored: Map<String, Json> = data.fields().iter().zip(fields).filter(|(f, _)| f.store_value).filter_map(|(f, v)| Some((f.id.clone(), value(f, &v.input)?))).collect();
    let r = memory(s, &plugin).entry(view).or_default();
    r.stored.extend(stored);
    r.draft.clear();
    save(s, &plugin);
}

/// Field `i` of the top form changed: its error goes, the draft is saved, and the plugin's
/// `onChange` hears of it.
pub fn changed(s: &mut App, i: usize) {
    let Some(frame) = s.launcher.stack.last_mut() else { return };
    let Content::Ready { data, fields, .. } = &mut frame.content else { return };
    let Some(field) = fields.get_mut(i) else { return };
    field.error = None;
    let Some(spec) = data.fields().get(i) else { return };
    let id = spec.id.clone();
    let draft = data.drafts.then(|| values(data.fields(), fields));
    if let (Some(draft), Source::Plugin { plugin, view }) = (draft, frame.source.clone()) {
        memory(s, &plugin).entry(view).or_default().draft = draft;
        save(s, &plugin);
    }
    crate::plugin_host::view_change(s, &id);
}

/// A path field's open panel is showing (the launcher stays open while it has focus).
pub fn picking(s: &App) -> bool {
    match s.launcher.stack.last().map(|f| &f.content) {
        Some(Content::Ready { fields, .. }) => fields.iter().any(|f| matches!(f.input, Input::Paths { dialog: Dialog::Showing, .. })),
        _ => false,
    }
}

// --- The view ----------------------------------------------------------------------------------

/// The key of field `i`'s control (`rycast` and `tx.focus` find it by this).
fn control_key(i: usize, kind: &FieldKind) -> String {
    match kind {
        FieldKind::Tags { .. } => format!("field-{i}-tag-0"),
        _ => format!("field-{i}"),
    }
}

fn input_mut(s: &mut App, i: usize) -> Option<&mut Input> {
    s.launcher.stack.last_mut().and_then(|f| f.field_mut(i)).map(|f| &mut f.input)
}

/// The text editor of field `i` of the top form, or a scratch edit when the form changed underneath.
fn field_text(s: &mut App, i: usize) -> &mut TextEdit {
    let has = matches!(input_mut(s, i), Some(Input::Text(_) | Input::Date { .. }));
    // Borrows the stack, not all of `s`, so the scratch edit stays reachable.
    if has && let Some(t) = s.launcher.stack.last_mut().and_then(|f| f.field_mut(i)).and_then(|f| text_edit_mut(&mut f.input)) {
        return t;
    }
    &mut s.launcher.scratch
}

/// The labels' column (right-aligned against the fields) and the fields' width, after
/// Raycast's forms: a centred pair of columns, not a full-width sheet.
const LABEL_W: f32 = 150.0;
const FIELD_W: f32 = 362.0;
/// A one-line field's height.
const FIELD_H: f32 = 34.0;

pub fn form(data: &ViewData, fields: &[Field], p: &Palette, mut area: El) -> El {
    area = area.px(0.0).pt(20.0).pb(16.0).gap(14.0).items_center().on_key(form_key);
    for (i, (f, v)) in data.fields().iter().zip(fields).enumerate() {
        if f.kind == FieldKind::Separator {
            // Edge to edge, as Raycast's line between groups runs.
            area = area.child(el().key(format!("field-{i}")).h(1.0).w_full().my(4.0).fill(p.separator));
            continue;
        }
        let mut stack = col().w(FIELD_W).min_w(0.0).gap(4.0).child(control(i, f, &v.input, p));
        if let (FieldKind::Date(precision), Input::Date { edit, at }) = (&f.kind, &v.input) {
            stack = match at {
                Some(z) => stack.child(text(spoken(z, *precision)).font(type_::LABEL()).color(p.secondary_text)),
                None if !edit.text.trim().is_empty() => stack.child(text("Not a date: try 2026-12-24, tomorrow or next fri").font(type_::LABEL()).color(p.secondary_text)),
                None => stack,
            };
        }

        if let Some(e) = &v.error {
            stack = stack.child(text(e.as_str()).key(format!("field-{i}-error")).font(type_::LABEL()).color(p.danger).w_full().wrap());
        }
        // The label right-aligned beside its field, its `info` behind an ⓘ (shown on hover).
        let mut label = row().w(LABEL_W).h(FIELD_H).gap(5.0).justify_end().center_y().child(text(f.title.as_str()).font(LABEL).color(p.text).truncate());
        if let Some(info) = &f.info {
            label = label.child(info_mark(p).help(info.as_str()));
        }
        area = area.child(row().gap(20.0).items_start().child(label).child(stack));
    }
    // No submit button: ↵ (or ⌘↵) and the action bar submit, as in Raycast.
    area
}

/// A field's label: smaller than the field's text, as Raycast's are.
const LABEL: rune::tok::TextStyle = rune::tok::TextStyle::new(12.5, 500.0);

/// A text field's frame, a dropdown's or a file chooser's: Raycast's rounded box with a
/// hairline border that brightens while it has focus.
fn boxed(e: El, p: &Palette) -> El {
    e.w_full().radius(8.0).fill(p.control.alpha(p.control.a * 0.6)).border(1.0, p.border).focus_within_ring(1.5, 0.0, p.focus)
}

fn control(i: usize, f: &FormField, input: &Input, p: &Palette) -> El {
    match input {
        Input::Text(t) | Input::Date { edit: t, .. } => {
            let mut input = boxed(text_input(t, type_::BODY().lh(20.0)), p)
                .key(format!("field-{i}"))
                .label(f.title.as_str())
                .px(12.0)
                .py(7.0)
                .min_h(if f.kind == FieldKind::TextArea { 80.0 } else { 0.0 })
                .color(p.text)
                .placeholder(f.placeholder.clone().unwrap_or_default(), p.secondary_text)
                .on_edit(move |s: &mut App| field_text(s, i))
                .on_input_change(move |s: &mut App, _tx: &mut Tx| typed_into(s, i))
                .on_input_key(move |s: &mut App, ev: &KeyEvent, tx: &mut Tx| date_key(s, i, ev) || form_key(s, ev, tx));
            // Enter submits from a one-line field; in a text area it starts a new line and ⌘↵
            // submits (`form_key`).
            input = if f.kind == FieldKind::TextArea { input.return_inserts_newline(true) } else { input.single_line() }
                .on_submit(|s: &mut App, tx: &mut Tx| actions::submit_form(s, tx));
            if f.kind == FieldKind::Password {
                input = input.secure();
            }
            input
        }
        Input::Check(on) => row()
            .key(format!("field-{i}"))
            .role("checkbox")
            .label(f.title.as_str())
            .focusable(true)
            .h(FIELD_H)
            .gap(8.0)
            .center_y()
            .focus_ring(1.5, 2.0, p.focus)
            .child(checkbox(*on, p))
            .child(text(f.placeholder.as_deref().unwrap_or_default()).font(type_::BODY()).color(p.text))
            .on_press(move |s: &mut App| {
                if let Some(Input::Check(b)) = input_mut(s, i) {
                    *b = !*b;
                    changed(s, i);
                }
            }),
        Input::Choice(k) => {
            let options: &[String] = match &f.kind {
                FieldKind::Dropdown { options } => options,
                _ => &[],
            };
            let n = options.len().max(1);
            boxed(row(), p)
                .key(format!("field-{i}"))
                .h(FIELD_H)
                .px(12.0)
                .gap(8.0)
                .center_y()
                .child(text(options.get(*k).map_or("", String::as_str)).font(type_::BODY()).color(p.text).truncate())
                .child(spacer())
                .child(chevron(false, p))
                .label(f.title.as_str())
                .focusable(true)
                .on_key(move |s: &mut App, ev: &KeyEvent, _tx: &mut Tx| {
                    let step = match ev.key {
                        Key::Down => 1,
                        Key::Up => n - 1,
                        _ => return false,
                    };
                    choose(s, i, n, step);
                    true
                })
                .on_press(move |s: &mut App| choose(s, i, n, 1))
        }
        Input::Tags(on) => {
            let options: &[String] = match &f.kind {
                FieldKind::Tags { options } => options,
                _ => &[],
            };
            let mut chips = row().w_full().gap(6.0).flex_wrap();
            for (k, (o, on)) in options.iter().zip(on).enumerate() {
                // On: tinted with the accent and edged in it, as a picked token; off: a quiet chip.
                let (fill, edge) = if *on { (p.accent.alpha(0.22), p.accent.alpha(0.55)) } else { (p.control, rune::Color::TRANSPARENT) };
                let ink = p.text;
                chips = chips.child(
                    row()
                        .key(format!("field-{i}-tag-{k}"))
                        .role("checkbox")
                        .label(o.as_str())
                        .focusable(true)
                        .h(26.0)
                        .px(10.0)
                        .center_y()
                        .radius(7.0)
                        .focus_ring(1.5, 1.0, p.focus)
                        .fill(fill)
                        .border(1.0, edge)
                        .hover_brightness(if p.is_dark() { 1.15 } else { 0.96 })
                        .press_scale(0.96)
                        .child(text(o.as_str()).font(type_::LABEL()).color(ink))
                        .on_press(move |s: &mut App| {
                            if let Some(Input::Tags(on)) = input_mut(s, i)
                                && let Some(b) = on.get_mut(k)
                            {
                                *b = !*b;
                                changed(s, i);
                            }
                        }),
                );
            }
            chips
        }
        Input::Paths { paths, dialog } => {
            let names: Vec<&str> = paths.iter().map(|p| p.rsplit('/').find(|s| !s.is_empty()).unwrap_or(p)).collect();
            let label = match (paths.len(), dialog) {
                (_, Dialog::Showing) => "Choosing…".to_owned(),
                (0, _) => f.placeholder.clone().unwrap_or_else(|| "Nothing chosen".into()),
                _ => names.join(", "),
            };
            let pick = match &f.kind {
                FieldKind::Paths { pick, multiple } => (*pick, *multiple),
                _ => (Pick::Files, false),
            };
            let title = f.title.clone();
            row()
                .w_full()
                .gap(10.0)
                .center_y()
                .child(
                    button(format!("field-{i}"), if pick.0 == Pick::Folders { "Choose Folder…" } else { "Choose…" }, ButtonStyle::Plain, p)
                        .label(f.title.as_str())
                        .focusable(true)
                        .on_key(move |s: &mut App, ev: &KeyEvent, _tx: &mut Tx| {
                            // ⌫ clears what was chosen.
                            if ev.key != Key::Backspace {
                                return false;
                            }
                            if let Some(Input::Paths { paths, .. }) = input_mut(s, i) {
                                paths.clear();
                                changed(s, i);
                            }
                            true
                        })
                        .on_press_tx(move |s: &mut App, tx: &mut Tx| choose_paths(s, i, &title, pick, tx)),
                )
                .child(text(label).font(type_::LABEL()).color(if paths.is_empty() { p.secondary_text } else { p.text }).grow(1.0).min_w(0.0).truncate())
        }
        Input::Shown => match &f.kind {
            FieldKind::Description { text: t } => text(t.as_str()).key(format!("field-{i}")).font(type_::BODY()).color(p.text).w_full().wrap().pt(4.0),
            _ => el(),
        },
    }
}

/// Typing in field `i` (a text or date field).
fn typed_into(s: &mut App, i: usize) {
    let text = match input_mut(s, i) {
        Some(Input::Date { edit, .. }) => Some(edit.text.clone()),
        _ => None,
    };
    if let Some(text) = text {
        let read = read_date(s, &text);
        if let Some(Input::Date { at, .. }) = input_mut(s, i) {
            *at = read;
        }
    }
    changed(s, i);
}

/// ↑ ↓ in a date field: a day later or earlier (from today when it holds no date).
fn date_key(s: &mut App, i: usize, ev: &KeyEvent) -> bool {
    let days: i64 = match ev.key {
        Key::Up => 1,
        Key::Down => -1,
        _ => return false,
    };
    let precision = match s.launcher.stack.last().and_then(Frame::data).and_then(|d| d.fields().get(i)).map(|f| &f.kind) {
        Some(FieldKind::Date(p)) => *p,
        _ => return false,
    };
    let Some(Input::Date { edit, at }) = input_mut(s, i) else { return false };
    let from = at.clone().unwrap_or_else(|| Zoned::now().start_of_day().unwrap_or_else(|_| Zoned::now()));
    let Ok(next) = from.checked_add(jiff::Span::new().days(days)) else { return true };
    let shown = typed(&next, precision);
    let mut t = TextEdit::new(shown.as_str());
    t.set_caret(shown.len());
    t.focused = true;
    **edit = t;
    *at = Some(next);
    changed(s, i);
    true
}

fn choose(s: &mut App, i: usize, n: usize, step: usize) {
    if let Some(Input::Choice(c)) = input_mut(s, i) {
        *c = (*c + step) % n;
        changed(s, i);
    }
}

/// Opens the system's panel for path field `i`; the answer lands on the same field if its form
/// is still on top.
fn choose_paths(s: &mut App, i: usize, title: &str, (pick, multiple): (Pick, bool), tx: &mut Tx) {
    let Some(Input::Paths { dialog, .. }) = input_mut(s, i) else { return };
    *dialog = Dialog::Showing;
    let depth = s.launcher.stack.len();
    let options = FileDialogOptions { title: title.to_owned(), ..FileDialogOptions::default() };
    let land = move |s: &mut App, chosen: Option<Vec<PathBuf>>| {
        if s.launcher.stack.len() != depth {
            return;
        }
        let Some(Input::Paths { paths, dialog }) = input_mut(s, i) else { return };
        *dialog = Dialog::Closed;
        if let Some(chosen) = chosen {
            *paths = chosen.into_iter().map(|p| p.display().to_string()).collect();
            changed(s, i);
        }
    };
    match (pick, multiple) {
        (Pick::Files, true) => tx.open_files(options, move |s: &mut App, r, _tx: &mut Tx| land(s, r.ok().flatten())),
        (Pick::Files, false) => tx.open_file(options, move |s: &mut App, r, _tx: &mut Tx| land(s, r.ok().flatten().map(|p| vec![p]))),
        // The panel picks one folder at a time on every platform.
        (Pick::Folders, _) => tx.open_folder(options, move |s: &mut App, r, _tx: &mut Tx| land(s, r.ok().flatten().map(|p| vec![p]))),
    }
}

/// Keys anywhere in a form: Escape goes back, ⌘↵ submits.
fn form_key(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    match ev.key {
        Key::Escape => {
            let depth = s.launcher.stack.len();
            view::dispatch(s, Event::Escape { depth }, tx);
            true
        }
        Key::Enter if ev.mods.cmd || ev.mods.ctrl => {
            actions::submit_form(s, tx);
            true
        }
        _ => false,
    }
}

/// The form for `rycast launcher`, for agents that can't see the panel.
pub fn describe(data: &ViewData, fields: &[Field]) -> String {
    let mut out = String::new();
    for (f, v) in data.fields().iter().zip(fields) {
        let shown = match (&f.kind, value(f, &v.input)) {
            (FieldKind::Separator, _) => "—".to_owned(),
            (FieldKind::Description { text }, _) => text.clone(),
            (FieldKind::Password, Some(Json::String(t))) => "•".repeat(t.chars().count()),
            (_, Some(v)) => v.to_string(),
            (_, None) => String::new(),
        };
        out.push_str(&format!("\n  {} ({}): {shown}", f.id, f.title));
        if let Some(e) = &v.error {
            out.push_str(&format!("  [error: {e}]"));
        }
    }
    if let Some(l) = &data.link {
        out.push_str(&format!("\n  link: {} <{}>", l.title, l.url));
    }
    out
}

/// Sets field `id` of the top form from JSON, as the user would (`rycast form set`).
pub fn set(s: &mut App, id: &str, v: &Json) -> Result<(), String> {
    let Some(data) = s.launcher.stack.last().and_then(Frame::data).filter(|d| d.is_form()) else { return Err("no form is showing".into()) };
    let Some(i) = data.fields().iter().position(|f| f.id == id) else {
        let ids: Vec<&str> = data.fields().iter().filter(|f| !f.kind.is_shown_only()).map(|f| f.id.as_str()).collect();
        return Err(format!("the form has no field `{id}` (fields: {})", ids.join(", ")));
    };
    let spec = data.fields()[i].clone();
    if spec.kind.is_shown_only() {
        return Err(format!("`{id}` only shows something; it holds no value"));
    }
    let v = match (&spec.kind, v) {
        (FieldKind::Checkbox, Json::String(t)) => Json::Bool(matches!(t.as_str(), "true" | "on" | "yes" | "1")),
        (FieldKind::Tags { .. } | FieldKind::Paths { .. }, Json::String(t)) => {
            Json::Array(t.split(',').map(str::trim).filter(|x| !x.is_empty()).map(|x| Json::String(x.to_owned())).collect())
        }
        _ => v.clone(),
    };
    let mut input = seed(&spec, Some(&v));
    // Typed words (`tomorrow`) as well as ISO dates.
    if let Input::Date { edit, at } = &mut input
        && at.is_none()
    {
        let typed = v.as_str().unwrap_or_default();
        **edit = unfocused(typed);
        *at = read_date(s, typed);
    }
    if let Some(field) = s.launcher.stack.last_mut().and_then(|f| f.field_mut(i)) {
        field.input = input;
    }
    changed(s, i);
    Ok(())
}
