//! Plugin views on the launcher's back stack: the data a plugin's `render` returns
//! ([`ViewData`]), the host's own small forms (an item's alias), and the [`Frame`] each pushed
//! screen keeps (its state, its form values, the query and pick to restore on pop).

use rune::TextEdit;
use rycast_catalog::{Aliases, Catalog, Icon, Item, Kind};
use rycast_search::Visits;
use serde::Deserialize;
use serde_json::Value as Json;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ActionSpec {
    pub id: String,
    pub title: String,
    pub icon: Icon,
    pub shortcut: Option<String>,
    pub style: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ViewItem {
    pub id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub keywords: Vec<String>,
    pub icon: Icon,
    pub accessory: Option<String>,
    pub detail: Option<String>,
    pub actions: Vec<ActionSpec>,
}

/// A form control, as the contract's `FormField` describes it.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(from = "FieldSpec")]
pub struct FormField {
    pub id: String,
    pub title: String,
    pub kind: FieldKind,
    pub placeholder: Option<String>,
    pub value: Option<Json>,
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
}

/// A form field as plugins write it.
#[derive(Default, Deserialize)]
#[serde(default)]
struct FieldSpec {
    id: String,
    title: String,
    #[serde(rename = "type")]
    kind: String,
    placeholder: Option<String>,
    value: Option<Json>,
    options: Vec<String>,
}

impl From<FieldSpec> for FormField {
    fn from(f: FieldSpec) -> Self {
        let kind = match f.kind.as_str() {
            "textarea" => FieldKind::TextArea,
            "password" => FieldKind::Password,
            "checkbox" => FieldKind::Checkbox,
            "dropdown" => FieldKind::Dropdown { options: f.options },
            _ => FieldKind::Text,
        };
        FormField { id: f.id, title: f.title, kind, placeholder: f.placeholder, value: f.value }
    }
}

/// What a plugin's `render` returns.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(from = "ViewSpec")]
pub struct ViewData {
    pub kind: ViewKind,
    pub title: Option<String>,
    pub placeholder: Option<String>,
    /// The rows of a list or grid.
    pub items: Vec<ViewItem>,
    pub actions: Vec<ActionSpec>,
    /// The plugin filters the rows itself (`onSearch`).
    pub searchable: bool,
}

/// What a view shows, parsed from its `kind`; each carries only what that kind uses.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum ViewKind {
    #[default]
    List,
    /// `columns` already clamped to what the panel fits.
    Grid { columns: usize, cells: Cells },
    Detail { markdown: String, metadata: Vec<(String, String)> },
    Form { fields: Vec<FormField> },
    /// The camera's live preview (the host's own; plugins can't ask for it).
    Camera,
    /// Quick AI's transcript (the host's own).
    Ai,
}

/// How a grid draws its cells' pictures (Raycast's `Grid` `aspectRatio`, `fit` and `inset`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cells {
    pub aspect_ratio: AspectRatio,
    pub fit: Fit,
    pub inset: Inset,
}

/// A grid cell's width to height.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub enum AspectRatio {
    #[default]
    #[serde(rename = "1")]
    Square,
    #[serde(rename = "3/2")]
    ThreeTwo,
    #[serde(rename = "2/3")]
    TwoThree,
    #[serde(rename = "4/3")]
    FourThree,
    #[serde(rename = "3/4")]
    ThreeFour,
    #[serde(rename = "16/9")]
    SixteenNine,
    #[serde(rename = "9/16")]
    NineSixteen,
}

impl AspectRatio {
    /// Width over height.
    pub fn ratio(self) -> f32 {
        match self {
            AspectRatio::Square => 1.0,
            AspectRatio::ThreeTwo => 1.5,
            AspectRatio::TwoThree => 2.0 / 3.0,
            AspectRatio::FourThree => 4.0 / 3.0,
            AspectRatio::ThreeFour => 0.75,
            AspectRatio::SixteenNine => 16.0 / 9.0,
            AspectRatio::NineSixteen => 9.0 / 16.0,
        }
    }
}

/// How a grid cell's picture fills it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Fit {
    /// All of it shows.
    #[default]
    Contain,
    /// It covers the cell, cropped.
    Fill,
}

/// Space between a grid cell's edge and its picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Inset {
    None,
    #[default]
    Small,
    Medium,
    Large,
}

impl Inset {
    /// The gap as a fraction of the cell's shorter side.
    pub fn fraction(self) -> f32 {
        match self {
            Inset::None => 0.0,
            Inset::Small => 0.1,
            Inset::Medium => 0.18,
            Inset::Large => 0.26,
        }
    }
}

/// A view as plugins write it.
#[derive(Default, Deserialize)]
#[serde(default)]
struct ViewSpec {
    kind: String,
    title: Option<String>,
    placeholder: Option<String>,
    items: Vec<ViewItem>,
    columns: Option<usize>,
    #[serde(rename = "aspectRatio")]
    aspect_ratio: AspectRatio,
    fit: Fit,
    inset: Inset,
    markdown: Option<String>,
    metadata: Vec<(String, String)>,
    fields: Vec<FormField>,
    actions: Vec<ActionSpec>,
    searchable: bool,
}

impl From<ViewSpec> for ViewData {
    fn from(v: ViewSpec) -> Self {
        let kind = match v.kind.as_str() {
            "grid" => ViewKind::Grid { columns: v.columns.unwrap_or(5).clamp(2, 8), cells: Cells { aspect_ratio: v.aspect_ratio, fit: v.fit, inset: v.inset } },
            "detail" => ViewKind::Detail { markdown: v.markdown.unwrap_or_default(), metadata: v.metadata },
            "form" => ViewKind::Form { fields: v.fields },
            _ => ViewKind::List,
        };
        ViewData { kind, title: v.title, placeholder: v.placeholder, items: v.items, actions: v.actions, searchable: v.searchable }
    }
}

impl ViewData {
    /// A form's fields; none for any other kind.
    pub fn fields(&self) -> &[FormField] {
        match &self.kind {
            ViewKind::Form { fields } => fields,
            _ => &[],
        }
    }

    pub fn is_form(&self) -> bool {
        matches!(self.kind, ViewKind::Form { .. })
    }
}

/// What a command, item, fallback or action asks for next. Plugins write the contract's `Nav`
/// object (`{ push, props }`, `{ pop: true }`, `{ close: true }`, `{ reload: true }`); it is
/// read once into this enum, the first of push, pop, close and reload winning.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(from = "NavFields")]
pub enum Nav {
    /// Nothing returned: stay where we are.
    #[default]
    Stay,
    Push { view: String, props: Json },
    Pop,
    Close,
    Reload,
}

/// The contract's `Nav` object as plugins write it.
#[derive(Default, Deserialize)]
#[serde(default)]
struct NavFields {
    push: Option<String>,
    props: Option<Json>,
    pop: bool,
    close: bool,
    reload: bool,
}

impl From<NavFields> for Nav {
    fn from(f: NavFields) -> Self {
        match f {
            NavFields { push: Some(view), props, .. } => Nav::Push { view, props: props.unwrap_or(Json::Null) },
            NavFields { pop: true, .. } => Nav::Pop,
            NavFields { close: true, .. } => Nav::Close,
            NavFields { reload: true, .. } => Nav::Reload,
            _ => Nav::Stay,
        }
    }
}

/// One form control's value.
pub enum FieldValue {
    Text(Box<TextEdit>),
    Check(bool),
    Choice(usize),
}

/// Where a frame's content comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    Plugin { plugin: String, view: String },
    /// The host's "Set Alias" form for a catalog item.
    Alias { key: String, title: String },
    /// Open Camera's preview.
    Camera,
    /// Quick AI.
    Ai,
    /// Quick AI's Chat History.
    AiHistory,
}

#[allow(clippy::large_enum_variant)] // One per pushed view; Ready is the common case.
/// A frame's content: explicit, so a frame is never "ready" with stale data or "loading" with none.
pub enum Content {
    Loading,
    Ready { data: ViewData, index: Catalog, fields: Vec<FieldValue> },
    Failed(String),
}

pub struct Frame {
    pub source: Source,
    pub title: String,
    pub props: Json,
    pub content: Content,
    /// The query and pick of the screen below, restored on pop.
    pub saved_query: String,
    pub saved_picked: usize,
    /// Bumped on every render request; a result for an older one is dropped.
    pub generation: u64,
}

impl Frame {
    pub fn plugin(plugin: &str, view: &str, title: String, props: Json, saved_query: String, saved_picked: usize) -> Self {
        Self {
            source: Source::Plugin { plugin: plugin.to_owned(), view: view.to_owned() },
            title,
            props,
            content: Content::Loading,
            saved_query,
            saved_picked,
            generation: 0,
        }
    }

    /// The host's alias form for `key`.
    pub fn alias(key: &str, title: &str, current: Option<&str>, saved_query: String, saved_picked: usize) -> Self {
        let data = ViewData {
            kind: ViewKind::Form {
                fields: vec![FormField {
                    id: "alias".into(),
                    title: "Alias".into(),
                    kind: FieldKind::Text,
                    placeholder: Some("A short name, like `vs`".into()),
                    value: current.map(|c| Json::String(c.to_owned())),
                }],
            },
            title: Some(format!("Alias for {title}")),
            actions: vec![ActionSpec { id: "save".into(), title: "Save Alias".into(), ..ActionSpec::default() }],
            ..ViewData::default()
        };
        let mut f = Self {
            source: Source::Alias { key: key.to_owned(), title: title.to_owned() },
            title: format!("Alias for {title}"),
            props: Json::Null,
            content: Content::Loading,
            saved_query,
            saved_picked,
            generation: 0,
        };
        f.land(data);
        f
    }

    /// Open Camera's preview.
    pub fn camera(saved_query: String, saved_picked: usize) -> Self {
        let mut f = Self { source: Source::Camera, title: "Camera".into(), props: Json::Null, content: Content::Loading, saved_query, saved_picked, generation: 0 };
        f.land(ViewData { kind: ViewKind::Camera, ..ViewData::default() });
        f
    }

    /// Quick AI's transcript; the search field is its composer.
    pub fn ai(saved_query: String, saved_picked: usize) -> Self {
        let mut f = Self { source: Source::Ai, title: "Quick AI".into(), props: Json::Null, content: Content::Loading, saved_query, saved_picked, generation: 0 };
        f.land(ViewData { kind: ViewKind::Ai, ..ViewData::default() });
        f
    }

    /// Quick AI's Chat History (its rows land from `ai::history`).
    pub fn ai_history(saved_query: String, saved_picked: usize) -> Self {
        Self { source: Source::AiHistory, title: "AI Chat History".into(), props: Json::Null, content: Content::Loading, saved_query, saved_picked, generation: 0 }
    }

    /// Takes a render's data: builds the row index and the form's controls.
    pub fn land(&mut self, data: ViewData) {
        let items: Vec<Item> = data
            .items
            .iter()
            .enumerate()
            .map(|(i, it)| {
                // Keyed by position, so a ranked row maps back to its item in O(1) (an emoji grid
                // holds thousands of rows).
                let mut item = Item::new(i.to_string(), it.title.clone(), Kind::PluginItem);
                item.subtitle = it.subtitle.clone();
                item.keywords = it.keywords.clone();
                item
            })
            .collect();
        let mut index = Catalog::new(Visits::new(), Aliases::default());
        index.set("view", items);
        let fields: Vec<FieldValue> = data
            .fields()
            .iter()
            .map(|f| match &f.kind {
                FieldKind::Checkbox => FieldValue::Check(f.value.as_ref().and_then(Json::as_bool).unwrap_or(false)),
                FieldKind::Dropdown { options } => {
                    let v = f.value.as_ref().and_then(Json::as_str).unwrap_or_default();
                    FieldValue::Choice(options.iter().position(|o| o == v).unwrap_or(0))
                }
                FieldKind::Text | FieldKind::TextArea | FieldKind::Password => {
                    let mut t = TextEdit::new(f.value.as_ref().and_then(Json::as_str).unwrap_or_default());
                    t.focused = false;
                    FieldValue::Text(Box::new(t))
                }
            })
            .collect();
        let mut fields = fields;
        if let Some(FieldValue::Text(t)) = fields.iter_mut().find(|f| matches!(f, FieldValue::Text(_))) {
            t.focused = true;
        }
        if let Some(t) = &data.title {
            self.title = t.clone();
        }
        self.content = Content::Ready { data, index, fields };
    }

    pub fn data(&self) -> Option<&ViewData> {
        match &self.content {
            Content::Ready { data, .. } => Some(data),
            _ => None,
        }
    }

    /// The rows matching `query` (list and grid views), as indices into the view's items. A
    /// searchable view's rows come from the plugin already filtered.
    pub fn rows(&self, query: &str) -> Vec<usize> {
        let Content::Ready { data, index, .. } = &self.content else { return Vec::new() };
        if !matches!(data.kind, ViewKind::List | ViewKind::Grid { .. }) {
            return Vec::new();
        }
        if data.searchable || query.trim().is_empty() {
            return (0..data.items.len()).collect();
        }
        index.rank(query, 0, data.items.len()).into_iter().filter_map(|it| it.key.parse().ok()).collect()
    }

    /// The form's values as `onSubmit` receives them.
    pub fn values(&self) -> serde_json::Map<String, Json> {
        let Content::Ready { data, fields, .. } = &self.content else { return Default::default() };
        data.fields()
            .iter()
            .zip(fields)
            .map(|(f, v)| {
                let value = match (v, &f.kind) {
                    (FieldValue::Text(t), _) => Json::String(t.text.clone()),
                    (FieldValue::Check(b), _) => Json::Bool(*b),
                    (FieldValue::Choice(i), FieldKind::Dropdown { options }) => Json::String(options.get(*i).cloned().unwrap_or_default()),
                    (FieldValue::Choice(_), _) => Json::Null,
                };
                (f.id.clone(), value)
            })
            .collect()
    }

    pub fn field_mut(&mut self, i: usize) -> Option<&mut FieldValue> {
        match &mut self.content {
            Content::Ready { fields, .. } => fields.get_mut(i),
            _ => None,
        }
    }
}
