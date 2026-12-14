//! Plugin views on the launcher's back stack: the data a plugin's `render` returns
//! ([`ViewData`]), the host's own small forms (an item's alias), and the [`Frame`] each pushed
//! screen keeps (its state, its form values, the query and pick to restore on pop).

use rycast_catalog::{Aliases, Catalog, Color, Icon, Item, Kind};
use rycast_search::Visits;
use serde::Deserialize;
use serde_json::{Map, Value as Json};

use super::form::{self, Field, FormField};
use super::metadata::Meta;

use super::action_spec::{ActionSpec, Actions};

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ViewItem {
    pub id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub keywords: Vec<String>,
    pub icon: Icon,
    pub accessories: Vec<Accessory>,
    pub tooltip: Option<String>,
    pub detail: Option<String>,
    /// Under the side panel's markdown.
    pub metadata: Vec<Meta>,
    pub actions: Actions,
    /// A file Quick Look previews (⌘Y).
    #[serde(rename = "quickLook")]
    pub quick_look: Option<String>,
    /// A fixed-width column before the title (an event's times); `**…**` spans draw in the ink.
    pub lead: Option<String>,
    /// Drawn faded: something that is over.
    pub dimmed: bool,
    /// Which of the view's [`ViewData::sections`] holds it (set when the data is read).
    #[serde(skip)]
    pub section: usize,
}

/// Something drawn at the right of a list row, as the contract's `Accessory` describes it.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(from = "AccessorySpec")]
pub struct Accessory {
    pub content: AccessoryContent,
    pub icon: Icon,
    pub color: Option<Color>,
    pub tooltip: Option<String>,
}

/// An accessory's words: the first of `text`, `date`, `tag` and `keys` given.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum AccessoryContent {
    /// An icon alone.
    #[default]
    None,
    Text(String),
    /// Milliseconds since 1970, drawn relative to now.
    Date(f64),
    Tag(String),
    /// A shortcut, one keycap per key.
    Keys(Vec<String>),
}

/// An accessory as plugins write it.
#[derive(Default, Deserialize)]
#[serde(default)]
struct AccessorySpec {
    text: Option<String>,
    date: Option<f64>,
    tag: Option<String>,
    keys: Vec<String>,
    icon: Icon,
    color: Option<Color>,
    tooltip: Option<String>,
}

impl From<AccessorySpec> for Accessory {
    fn from(a: AccessorySpec) -> Self {
        let content = match (a.text, a.date, a.tag) {
            (Some(t), _, _) => AccessoryContent::Text(t),
            (None, Some(d), _) => AccessoryContent::Date(d),
            (None, None, Some(t)) => AccessoryContent::Tag(t),
            (None, None, None) if !a.keys.is_empty() => AccessoryContent::Keys(a.keys),
            (None, None, None) => AccessoryContent::None,
        };
        Accessory { content, icon: a.icon, color: a.color, tooltip: a.tooltip }
    }
}

impl Accessory {
    /// Plain text on the right of a row (the host's own rows).
    pub fn text(t: impl Into<String>) -> Self {
        Accessory { content: AccessoryContent::Text(t.into()), ..Accessory::default() }
    }

    /// The accessory as one line of text, for reports that can't see the panel.
    pub fn summary(&self) -> String {
        let words = match &self.content {
            AccessoryContent::None => String::new(),
            AccessoryContent::Text(t) | AccessoryContent::Tag(t) => t.clone(),
            AccessoryContent::Date(ms) => super::list::ago(*ms, rycast_platform::wall_ms() as f64),
            AccessoryContent::Keys(k) => k.concat(),
        };
        let glyph = match &self.icon {
            Icon::Glyph(g) => g.clone(),
            _ => String::new(),
        };
        [glyph, words].into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
    }
}

/// A heading over a group of rows. Section 0 holds the view's loose `items` and has no title.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Section {
    pub title: Option<String>,
    pub subtitle: Option<String>,
}

/// A section as plugins write it: its heading and its rows.
#[derive(Default, Deserialize)]
#[serde(default)]
struct SectionSpec {
    title: Option<String>,
    subtitle: Option<String>,
    items: Vec<ViewItem>,
}

/// The search bar's dropdown filter.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(from = "DropdownSpec")]
pub struct Dropdown {
    pub tooltip: Option<String>,
    pub options: Vec<DropdownOption>,
    /// Headings for the options' groups; 0 is the untitled one.
    pub sections: Vec<Section>,
    pub value: Option<String>,
    /// Remember the user's pick across launches.
    pub store: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct DropdownOption {
    pub title: String,
    pub value: String,
    pub icon: Icon,
    #[serde(skip)]
    pub section: usize,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct DropdownSectionSpec {
    title: Option<String>,
    items: Vec<DropdownOption>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct DropdownSpec {
    tooltip: Option<String>,
    items: Vec<DropdownOption>,
    sections: Vec<DropdownSectionSpec>,
    value: Option<String>,
    store_value: bool,
}

impl From<DropdownSpec> for Dropdown {
    fn from(d: DropdownSpec) -> Self {
        let mut sections = vec![Section::default()];
        let mut options = d.items;
        for (i, sec) in d.sections.into_iter().enumerate() {
            sections.push(Section { title: sec.title, subtitle: None });
            options.extend(sec.items.into_iter().map(|o| DropdownOption { section: i + 1, ..o }));
        }
        Dropdown { tooltip: d.tooltip, options, sections, value: d.value, store: d.store_value }
    }
}

impl Dropdown {
    /// The title of the option whose value is `value`.
    pub fn title_of(&self, value: Option<&str>) -> Option<&str> {
        self.options.iter().find(|o| Some(o.value.as_str()) == value).map(|o| o.title.as_str())
    }
}

/// What a list or grid shows with no rows.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct EmptyView {
    pub title: Option<String>,
    pub description: Option<String>,
    pub icon: Icon,
    pub actions: Actions,
}

/// Who filters a list or grid's rows as the user types.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Searching {
    /// The host ranks the rows itself.
    #[default]
    Host,
    /// The plugin's `onSearch`, on every keystroke.
    Plugin,
    /// The plugin's `onSearch`, once typing pauses.
    PluginThrottled,
}

/// Whether more rows can be loaded with `onLoadMore`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pagination {
    #[default]
    Done,
    /// Loading starts `ahead` rows before the end.
    More { ahead: usize },
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct PaginationSpec {
    has_more: bool,
    page_size: Option<usize>,
}

/// A link the host draws (`LinkSpec`): a form's link beside the search bar.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct LinkSpec {
    pub title: String,
    pub url: String,
}

/// What a plugin's `render` returns.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(from = "ViewSpec")]
pub struct ViewData {
    pub kind: ViewKind,
    pub title: Option<String>,
    pub placeholder: Option<String>,
    /// The rows of a list or grid, section by section.
    pub items: Vec<ViewItem>,
    /// The headings `items` point into; 0 is the untitled one.
    pub sections: Vec<Section>,
    pub actions: Actions,
    pub searching: Searching,
    /// Text the plugin puts in the search field.
    pub search_text: Option<String>,
    pub dropdown: Option<Dropdown>,
    pub empty: Option<EmptyView>,
    /// The plugin is still fetching: a bar under the search field, and no empty view yet.
    pub loading: bool,
    pub pagination: Pagination,
    /// The row to pick when this lands.
    pub selected: Option<String>,
    /// A form keeps what was typed when left unsubmitted (`drafts`).
    pub drafts: bool,
    pub link: Option<LinkSpec>,
    /// A block above a list's rows, hidden while the search field has text.
    pub header: Option<ListHeader>,
}

/// A list's header (`ListHeader`): a title with a line and a caption under it, and an aside at
/// its right. `**…**` spans in the smaller lines draw bold in the ink.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ListHeader {
    pub title: String,
    pub body: Option<String>,
    pub caption: Option<String>,
    pub aside: Option<ListHeaderAside>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ListHeaderAside {
    pub label: String,
    pub body: String,
}

/// What a view shows, parsed from its `kind`; each carries only what that kind uses.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum ViewKind {
    #[default]
    List,
    /// `columns` already clamped to what the panel fits.
    Grid { columns: usize, cells: Cells },
    Detail { markdown: String, metadata: Vec<Meta> },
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
#[serde(default, rename_all = "camelCase")]
struct ViewSpec {
    kind: String,
    title: Option<String>,
    placeholder: Option<String>,
    items: Vec<ViewItem>,
    sections: Vec<SectionSpec>,
    columns: Option<usize>,
    #[serde(rename = "aspectRatio")]
    aspect_ratio: AspectRatio,
    fit: Fit,
    inset: Inset,
    markdown: Option<String>,
    metadata: Vec<Meta>,
    fields: Vec<FormField>,
    actions: Actions,
    searchable: bool,
    drafts: bool,
    link: Option<LinkSpec>,
    throttle: bool,
    search_text: Option<String>,
    dropdown: Option<Dropdown>,
    empty_view: Option<EmptyView>,
    is_loading: bool,
    pagination: Option<PaginationSpec>,
    selected_item_id: Option<String>,
    header: Option<ListHeader>,
}

impl From<ViewSpec> for ViewData {
    fn from(v: ViewSpec) -> Self {
        let kind = match v.kind.as_str() {
            "grid" => ViewKind::Grid { columns: v.columns.unwrap_or(5).clamp(2, 8), cells: Cells { aspect_ratio: v.aspect_ratio, fit: v.fit, inset: v.inset } },
            "detail" => ViewKind::Detail { markdown: v.markdown.unwrap_or_default(), metadata: v.metadata },
            "form" => ViewKind::Form { fields: v.fields },
            _ => ViewKind::List,
        };
        let mut sections = vec![Section::default()];
        let mut items = v.items;
        for (i, sec) in v.sections.into_iter().enumerate() {
            sections.push(Section { title: sec.title, subtitle: sec.subtitle });
            items.extend(sec.items.into_iter().map(|it| ViewItem { section: i + 1, ..it }));
        }
        let searching = match (v.searchable, v.throttle) {
            (false, _) => Searching::Host,
            (true, false) => Searching::Plugin,
            (true, true) => Searching::PluginThrottled,
        };
        let pagination = match v.pagination {
            Some(PaginationSpec { has_more: true, page_size }) => Pagination::More { ahead: (page_size.unwrap_or(20) / 2).clamp(1, 10) },
            _ => Pagination::Done,
        };
        ViewData {
            kind,
            title: v.title,
            placeholder: v.placeholder,
            items,
            sections,
            actions: v.actions,
            searching,
            search_text: v.search_text,
            dropdown: v.dropdown,
            empty: v.empty_view,
            loading: v.is_loading,
            pagination,
            selected: v.selected_item_id,
            drafts: v.drafts,
            link: v.link,
            header: v.header,
        }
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
/// object (`{ push, props }`, `{ pop: true }`, `{ popToRoot: true }`, `{ close: true }`,
/// `{ reload: true }`, any of them with `clearSearchBar`); it is read once into this, the first
/// of push, pop, popToRoot, close and reload winning.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(from = "NavFields")]
pub struct Nav {
    pub go: Go,
    /// Empty the search field too (`clearSearchBar`): a fact independent of where we go.
    pub clear_search: bool,
}

/// Where a [`Nav`] goes.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Go {
    /// Nothing returned: stay where we are.
    #[default]
    Stay,
    Push { view: String, props: Json },
    Pop,
    /// Drop every pushed view: back to root search.
    PopToRoot,
    Close,
    Reload,
}

/// The contract's `Nav` object as plugins write it.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct NavFields {
    push: Option<String>,
    props: Option<Json>,
    pop: bool,
    pop_to_root: bool,
    close: bool,
    reload: bool,
    clear_search_bar: bool,
}

impl From<NavFields> for Nav {
    fn from(f: NavFields) -> Self {
        let clear_search = f.clear_search_bar;
        let go = match f {
            NavFields { push: Some(view), props, .. } => Go::Push { view, props: props.unwrap_or(Json::Null) },
            NavFields { pop: true, .. } => Go::Pop,
            NavFields { pop_to_root: true, .. } => Go::PopToRoot,
            NavFields { close: true, .. } => Go::Close,
            NavFields { reload: true, .. } => Go::Reload,
            _ => Go::Stay,
        };
        Nav { go, clear_search }
    }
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
    /// The installed apps, to open `target` in (the Open With action).
    OpenWith { target: String },
    /// Dates to pick from for a PickDate action of the view below: `action` and the row it was
    /// picked on go back to that view's `onAction` with the date.
    PickDate { action: String, item: Option<String> },
}

#[allow(clippy::large_enum_variant)] // One per pushed view; Ready is the common case.
/// A frame's content: explicit, so a frame is never "ready" with stale data or "loading" with none.
pub enum Content {
    Loading,
    Ready { data: ViewData, index: Catalog, fields: Vec<Field> },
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
    pub live: Live,
    /// A step chained after the action that opened this view (`run`'s `then`): ↵ runs it.
    pub then: Option<rycast_control::proto::Then>,
}

/// A list or grid's state that outlives each render.
#[derive(Default)]
pub struct Live {
    /// The dropdown's pick, passed to `render` and `onSearch` as `filter`.
    pub filter: Option<String>,
    pub throttle: Throttle,
    pub paging: Paging,
    /// The row id `onSelectionChange` last heard about.
    pub selection: Option<String>,
    /// How far down a detail view's text is scrolled, mirrored from its viewport so ↑/↓ can
    /// scroll it by a step (`view::scroll_detail`).
    pub scrolled: std::rc::Rc<std::cell::Cell<f32>>,
}

/// A throttled `onSearch` waiting for typing to pause.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Throttle {
    #[default]
    Idle,
    /// The text changed; the next frame-clock poll sets the deadline.
    Typed,
    /// Call `onSearch` at this frame-clock time.
    Due { at: f64 },
}

/// An `onLoadMore` in flight (its result lands like a render, and resets this).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Paging {
    #[default]
    Idle,
    Loading,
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
            live: Live::default(),
            then: None,
        }
    }

    /// The host's alias form for `key`.
    pub fn alias(key: &str, title: &str, current: Option<&str>, saved_query: String, saved_picked: usize) -> Self {
        let data = ViewData {
            kind: ViewKind::Form {
                fields: vec![
                    FormField {
                        id: "about".into(),
                        kind: crate::launcher::form::FieldKind::Description { text: format!("Type the alias in root search and {title} comes first.") },
                        ..FormField::default()
                    },
                    FormField {
                        id: "alias".into(),
                        title: "Alias".into(),
                        placeholder: Some("A short name, like vs".into()),
                        value: current.map(|c| Json::String(c.to_owned())),
                        auto_focus: true,
                        ..FormField::default()
                    },
                ],
            },
            title: Some(format!("Alias for {title}")),
            actions: Actions::flat(vec![ActionSpec::plugin("save", "Save Alias")]),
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
            live: Live::default(),
            then: None,
        };
        f.land(data);
        f
    }

    /// Open Camera's preview.
    pub fn camera(saved_query: String, saved_picked: usize) -> Self {
        let mut f = Self { source: Source::Camera, title: "Camera".into(), props: Json::Null, content: Content::Loading, saved_query, saved_picked, generation: 0, live: Live::default(), then: None };
        f.land(ViewData { kind: ViewKind::Camera, ..ViewData::default() });
        f
    }

    /// Quick AI's transcript; the search field is its composer.
    pub fn ai(saved_query: String, saved_picked: usize) -> Self {
        let mut f = Self { source: Source::Ai, title: "Quick AI".into(), props: Json::Null, content: Content::Loading, saved_query, saved_picked, generation: 0, live: Live::default(), then: None };
        f.land(ViewData { kind: ViewKind::Ai, ..ViewData::default() });
        f
    }

    /// Quick AI's Chat History (its rows land from `surfaces::quick_ai::history`).
    pub fn ai_history(saved_query: String, saved_picked: usize) -> Self {
        Self { source: Source::AiHistory, title: "AI Chat History".into(), props: Json::Null, content: Content::Loading, saved_query, saved_picked, generation: 0, live: Live::default(), then: None }
    }

    /// Takes a render's data: builds the row index and the form's controls.
    pub fn land(&mut self, data: ViewData) {
        self.land_seeded(data, &Map::new());
    }

    /// [`Frame::land`], a form's first render starting from `seeds` (a draft or stored values).
    /// A re-render of a form keeps what the user changed (`form::build`).
    pub fn land_seeded(&mut self, data: ViewData, seeds: &Map<String, Json>) {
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
        let before = match std::mem::replace(&mut self.content, Content::Loading) {
            Content::Ready { data: old, fields, .. } if old.is_form() => Some((old, fields)),
            _ => None,
        };
        let fields = match before {
            Some((old, fields)) => form::build(data.fields(), Some((old.fields(), fields)), seeds),
            None => form::build(data.fields(), None, seeds),
        };
        if let Some(t) = &data.title {
            self.title = t.clone();
        }
        self.live.paging = Paging::Idle;
        // The dropdown's pick: the user's, else the plugin's, else the first choice.
        if let Some(d) = &data.dropdown {
            let known = |v: &Option<String>| v.as_ref().filter(|v| d.options.iter().any(|o| &o.value == *v)).cloned();
            self.live.filter = known(&self.live.filter).or_else(|| known(&d.value)).or_else(|| d.options.first().map(|o| o.value.clone()));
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
    /// searchable view's rows come from the plugin already filtered. Ranked rows stay in their
    /// sections (best first within each), as Raycast's filtered lists keep theirs.
    pub fn rows(&self, query: &str) -> Vec<usize> {
        let Content::Ready { data, index, .. } = &self.content else { return Vec::new() };
        if !matches!(data.kind, ViewKind::List | ViewKind::Grid { .. }) {
            return Vec::new();
        }
        if data.searching != Searching::Host || query.trim().is_empty() {
            let mut all: Vec<usize> = (0..data.items.len()).collect();
            all.sort_by_key(|&i| data.items[i].section);
            return all;
        }
        let mut ranked: Vec<usize> = index.rank(query, 0, data.items.len()).into_iter().filter_map(|it| it.key.parse().ok()).collect();
        // Stable: rank order survives within a section.
        ranked.sort_by_key(|&i| data.items[i].section);
        ranked
    }

    /// The form's values as `onSubmit` receives them.
    pub fn values(&self) -> Map<String, Json> {
        let Content::Ready { data, fields, .. } = &self.content else { return Map::new() };
        form::values(data.fields(), fields)
    }

    pub fn field_mut(&mut self, i: usize) -> Option<&mut Field> {
        match &mut self.content {
            Content::Ready { fields, .. } => fields.get_mut(i),
            _ => None,
        }
    }
}
