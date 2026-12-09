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
    pub icon: Option<String>,
    pub accessory: Option<String>,
    pub detail: Option<String>,
    pub actions: Vec<ActionSpec>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct FormField {
    pub id: String,
    pub title: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub placeholder: Option<String>,
    pub value: Option<Json>,
    pub options: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ViewData {
    pub kind: String,
    pub title: Option<String>,
    pub placeholder: Option<String>,
    pub items: Vec<ViewItem>,
    pub columns: Option<usize>,
    pub markdown: Option<String>,
    pub metadata: Vec<(String, String)>,
    pub fields: Vec<FormField>,
    pub actions: Vec<ActionSpec>,
    pub searchable: bool,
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
            kind: "form".into(),
            title: Some(format!("Alias for {title}")),
            fields: vec![FormField {
                id: "alias".into(),
                title: "Alias".into(),
                kind: "text".into(),
                placeholder: Some("A short name, like `vs`".into()),
                value: current.map(|c| Json::String(c.to_owned())),
                options: Vec::new(),
            }],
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
                item.icon = it.icon.clone().map_or(Icon::None, Icon::Glyph);
                item
            })
            .collect();
        let mut index = Catalog::new(Visits::new(), Aliases::default());
        index.set("view", items);
        let fields: Vec<FieldValue> = data
            .fields
            .iter()
            .map(|f| match f.kind.as_str() {
                "checkbox" => FieldValue::Check(f.value.as_ref().and_then(Json::as_bool).unwrap_or(false)),
                "dropdown" => {
                    let v = f.value.as_ref().and_then(Json::as_str).unwrap_or_default();
                    FieldValue::Choice(f.options.iter().position(|o| o == v).unwrap_or(0))
                }
                _ => {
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
        if !matches!(data.kind.as_str(), "list" | "grid") {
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
        data.fields
            .iter()
            .zip(fields)
            .map(|(f, v)| {
                let value = match v {
                    FieldValue::Text(t) => Json::String(t.text.clone()),
                    FieldValue::Check(b) => Json::Bool(*b),
                    FieldValue::Choice(i) => Json::String(f.options.get(*i).cloned().unwrap_or_default()),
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
