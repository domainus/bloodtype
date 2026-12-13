//! Style: everything a theme sets besides its colours. That is its fonts, sizes, corners,
//! borders, spacing, shadows, how the picked row is marked, and its type (`[type]`: each text
//! style's size, weight and font). A theme file sets any of them under `[style]` and `[type]`;
//! what it leaves out is Rycast's own look (Iris):
//!
//! ```toml
//! [style]
//! font = "Space Grotesk"
//! panel_radius = 0
//! pick = "boxed"
//! pick_width = 3
//!
//! [type]
//! search = { size = 28, font = "display" }
//! heading = { font = "mono", tracking = 1.5 }
//! ```
//!
//! The views draw with the style of the theme showing: [`crate::theme`]'s caller installs it
//! ([`install`]) each frame with the palette, and [`crate::metrics`] and [`crate::type_`] read it.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::fmt;
use std::sync::Mutex;

use rune::tok::{Family, TextStyle};
use serde::{Deserialize, Serialize};

/// A font family name or a bit of text a theme sets, interned, so text styles (whose families are
/// `&'static str`) can name it. Each distinct name is kept once, for the app's life.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Name(&'static str);

impl Name {
    pub fn new(s: &str) -> Name {
        static NAMES: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());
        let mut names = NAMES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(&n) = names.get(s) {
            return Name(n);
        }
        let n: &'static str = Box::leak(s.to_owned().into_boxed_str());
        names.insert(n);
        Name(n)
    }

    pub const fn lit(s: &'static str) -> Name {
        Name(s)
    }

    pub fn as_str(self) -> &'static str {
        self.0
    }

    pub fn is_empty(self) -> bool {
        self.0.is_empty()
    }
}

impl Serialize for Name {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.0)
    }
}

impl<'de> Deserialize<'de> for Name {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(Name::new(&String::deserialize(d)?))
    }
}

/// Declares a one-of-many style setting: the enum, its words in a theme file, and serde.
macro_rules! choice {
    ($(#[$m:meta])* $name:ident { $($(#[$vm:meta])* $variant:ident $word:literal,)* }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $name {
            $($(#[$vm])* $variant,)*
        }

        impl $name {
            pub const ALL: &[$name] = &[$($name::$variant,)*];
            pub const WORDS: &[&str] = &[$($word,)*];

            pub fn word(self) -> &'static str {
                match self {
                    $($name::$variant => $word,)*
                }
            }

            pub fn parse(word: &str) -> Option<$name> {
                $name::ALL.iter().copied().find(|c| c.word() == word)
            }
        }

        impl Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.serialize_str(self.word())
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let w = String::deserialize(d)?;
                $name::parse(&w).ok_or_else(|| serde::de::Error::custom(format!("“{w}” is not one of: {}", $name::WORDS.join(", "))))
            }
        }
    };
}

choice! {
    /// How the picked row is marked.
    Pick {
        /// Filled with `selection`.
        Fill "fill",
        /// Filled, and outlined `pick_width` wide (in `text` when 2 or wider, else `accent`).
        Boxed "boxed",
        /// A faint fill and a bar of `accent`, `pick_width` wide, at the row's start.
        Bar "bar",
        /// Filled, glowing with `selection` around it.
        Glow "glow",
        /// Raised off the list on a soft shadow.
        Pillow "pillow",
    }
}

choice! {
    /// How a label's letters are cased.
    Case {
        Normal "normal",
        Upper "upper",
        Lower "lower",
    }
}

choice! {
    /// What leads a result row.
    Icons {
        /// The row's icon, emoji or app icon on a tile.
        Tiles "tiles",
        /// Nothing: titles start at the row's edge.
        None "none",
        /// A `>` on the picked row only, as a shell prompt.
        Caret "caret",
    }
}

choice! {
    /// A shadow under a surface.
    Shadow {
        None "none",
        /// A solid copy of the surface in `shadow`, offset `shadow_offset` down and right.
        Hard "hard",
        /// A soft blurred shadow, the surface floating over it.
        Soft "soft",
    }
}

choice! {
    /// What fills a Settings card.
    CardFill {
        /// A faint wash of `control`.
        Wash "wash",
        /// `raised`, as the action bar.
        Raised "raised",
        None "none",
    }
}

choice! {
    /// Which edges of a Settings card are drawn.
    CardEdges {
        /// All four, rounded.
        Box "box",
        /// Top and bottom only, as rules across the page.
        Rules "rules",
    }
}

choice! {
    /// How Settings' sidebar draws its tabs' icons.
    Tiles {
        /// White on a coloured tile, as System Settings does.
        Filled "filled",
        /// The glyph alone, in its colour.
        Glyph "glyph",
        /// The glyph alone, in grey.
        Mono "mono",
    }
}

choice! {
    /// Which font a text style uses.
    FontRole {
        /// The theme's `font`.
        Sans "sans",
        /// The theme's `mono_font`.
        Mono "mono",
        /// The theme's `display_font` (its `font` when none is set).
        Display "display",
    }
}

/// One text style: size and weight in points, its font, letter spacing, line height (0: 1.25 ×
/// size) and italic.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Type {
    pub size: f32,
    pub weight: f32,
    pub font: FontRole,
    pub tracking: f32,
    pub line_height: f32,
    pub italic: bool,
}

impl Type {
    const fn new(size: f32, weight: f32) -> Type {
        Type { size, weight, font: FontRole::Sans, tracking: 0.0, line_height: 0.0, italic: false }
    }

    const fn lh(self, line_height: f32) -> Type {
        Type { line_height, ..self }
    }
}

/// A theme file's text style: any part may be left out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TypeFile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font: Option<FontRole>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tracking: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_height: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub italic: Option<bool>,
}

impl TypeFile {
    /// This style's parts laid over `base`'s.
    fn layered(self, base: TypeFile) -> TypeFile {
        TypeFile {
            size: self.size.or(base.size),
            weight: self.weight.or(base.weight),
            font: self.font.or(base.font),
            tracking: self.tracking.or(base.tracking),
            line_height: self.line_height.or(base.line_height),
            italic: self.italic.or(base.italic),
        }
    }

    fn over(self, t: Type) -> Type {
        Type {
            size: self.size.unwrap_or(t.size),
            weight: self.weight.unwrap_or(t.weight),
            font: self.font.unwrap_or(t.font),
            tracking: self.tracking.unwrap_or(t.tracking),
            line_height: self.line_height.unwrap_or(t.line_height),
            italic: self.italic.unwrap_or(t.italic),
        }
    }

    /// Every part of `t`, as a file writes it in full.
    pub fn full(t: Type) -> TypeFile {
        TypeFile { size: Some(t.size), weight: Some(t.weight), font: Some(t.font), tracking: Some(t.tracking), line_height: Some(t.line_height), italic: Some(t.italic) }
    }
}

/// Declares the text styles once: [`TypeToken`], [`Types`]' fields and defaults, and a theme
/// file's `[type]` table ([`TypesFile`]).
macro_rules! types {
    ($($variant:ident $name:ident = $default:expr, $doc:literal;)*) => {
        /// A text style a theme sets, by what it is for.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum TypeToken {
            $(#[doc = $doc] $variant,)*
        }

        impl TypeToken {
            pub const ALL: &[TypeToken] = &[$(TypeToken::$variant,)*];

            /// Its key in a theme file's `[type]`.
            pub fn key(self) -> &'static str {
                match self {
                    $(TypeToken::$variant => stringify!($name),)*
                }
            }

            pub fn doc(self) -> &'static str {
                match self {
                    $(TypeToken::$variant => $doc,)*
                }
            }
        }

        /// Every text style, resolved.
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct Types {
            $(#[doc = $doc] pub $name: Type,)*
        }

        impl Default for Types {
            fn default() -> Self {
                Types { $($name: $default,)* }
            }
        }

        impl Types {
            pub fn get(&self, t: TypeToken) -> Type {
                match t {
                    $(TypeToken::$variant => self.$name,)*
                }
            }
        }

        /// A theme file's `[type]`: any style, or part of one, may be left out.
        #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
        #[serde(deny_unknown_fields)]
        pub struct TypesFile {
            $(#[serde(default, skip_serializing_if = "Option::is_none")] pub $name: Option<TypeFile>,)*
        }

        impl TypesFile {
            fn over(&self, mut t: Types) -> Types {
                $(if let Some(f) = self.$name { t.$name = f.over(t.$name); })*
                t
            }

            /// These styles laid over `base`'s, part by part.
            pub fn layered(&self, base: &TypesFile) -> TypesFile {
                TypesFile { $($name: match (self.$name, base.$name) {
                    (Some(a), Some(b)) => Some(a.layered(b)),
                    (a, b) => a.or(b),
                },)* }
            }

            pub fn is_empty(&self) -> bool {
                true $(&& self.$name.is_none())*
            }

            pub fn set(&mut self, token: TypeToken, ty: Type) {
                match token {
                    $(TypeToken::$variant => self.$name = Some(TypeFile::full(ty)),)*
                }
            }
        }
    };
}

types! {
    Search search = Type::new(19.0, 400.0).lh(26.0), "The launcher's search field.";
    Row row = Type::new(14.0, 400.0), "A result row's title.";
    RowDetail row_detail = Type::new(14.0, 400.0), "A result row's subtitle.";
    Kind kind = Type::new(14.0, 400.0), "What a row is (Command, Application), at its right.";
    Heading heading = Type::new(12.5, 450.0), "Section headings over the launcher's rows.";
    Hero hero = Type::new(28.0, 500.0), "The calculator's question and answer.";
    Body body = Type::new(13.0, 400.0), "Plain text: settings, menus, forms.";
    Label label = Type::new(12.0, 500.0), "Small labels, buttons and keycaps.";
    Title title = Type::new(13.0, 600.0), "Small titles (an empty list's).";
    Cap cap = Type::new(12.0, 450.0), "Shortcut keycaps and chips.";
    Bar bar = Type::new(12.5, 450.0), "The action bar's labels.";
    Button button = Type::new(13.0, 400.0), "Settings' push buttons.";
    PageTitle page_title = Type::new(15.0, 650.0), "Settings' page title in the toolbar.";
    Section section = Type::new(13.0, 600.0), "A Settings section's title over its card.";
    Caption caption = Type::new(11.5, 400.0), "Settings' subtitles and notes.";
    Group group = Type::new(11.5, 400.0), "The group headings in Settings' sidebar.";
}

/// A number setting's range in the editor (min, max, step).
pub type Range = (f32, f32, f32);

/// What the editor needs to show and change a setting.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Number(f32, Range),
    Flag(bool),
    /// One of `options`.
    Choice(&'static str, &'static [&'static str]),
    Text(&'static str),
}

/// A setting's type, as the editor and a theme file see it.
pub trait Setting: Copy {
    fn value(self, range: Option<Range>) -> Value;
    fn from_value(v: &Value) -> Option<Self>;
}

impl Setting for f32 {
    fn value(self, range: Option<Range>) -> Value {
        Value::Number(self, range.unwrap_or((0.0, 100.0, 1.0)))
    }
    fn from_value(v: &Value) -> Option<Self> {
        if let Value::Number(n, _) = v { Some(*n) } else { None }
    }
}

impl Setting for bool {
    fn value(self, _: Option<Range>) -> Value {
        Value::Flag(self)
    }
    fn from_value(v: &Value) -> Option<Self> {
        if let Value::Flag(b) = v { Some(*b) } else { None }
    }
}

impl Setting for Name {
    fn value(self, _: Option<Range>) -> Value {
        Value::Text(self.0)
    }
    fn from_value(v: &Value) -> Option<Self> {
        if let Value::Text(t) = v { Some(Name::new(t)) } else { None }
    }
}

macro_rules! choice_setting {
    ($($t:ty),*) => {$(
        impl Setting for $t {
            fn value(self, _: Option<Range>) -> Value {
                Value::Choice(self.word(), <$t>::WORDS)
            }
            fn from_value(v: &Value) -> Option<Self> {
                if let Value::Choice(w, _) = v { <$t>::parse(w) } else { None }
            }
        }
    )*};
}

choice_setting!(Pick, Case, Icons, Shadow, CardFill, CardEdges, Tiles);

/// Declares the settings once: [`Knob`], [`Style`]'s fields and defaults (Iris), and a theme
/// file's `[style]` table ([`StyleFile`]).
macro_rules! knobs {
    ($($variant:ident $name:ident: $ty:ty = $default:expr, $range:expr, $doc:literal;)*) => {
        /// A setting a theme sets, besides colours and type.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Knob {
            $(#[doc = $doc] $variant,)*
        }

        impl Knob {
            pub const ALL: &[Knob] = &[$(Knob::$variant,)*];

            /// Its key in a theme file's `[style]`.
            pub fn key(self) -> &'static str {
                match self {
                    $(Knob::$variant => stringify!($name),)*
                }
            }

            pub fn doc(self) -> &'static str {
                match self {
                    $(Knob::$variant => $doc,)*
                }
            }
        }

        /// Everything a theme sets besides colours, resolved.
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct Style {
            $(#[doc = $doc] pub $name: $ty,)*
            pub types: Types,
        }

        impl Default for Style {
            fn default() -> Self {
                Style { $($name: $default,)* types: Types::default() }
            }
        }

        impl Style {
            /// `knob`'s value, for the editor.
            pub fn get(&self, knob: Knob) -> Value {
                match knob {
                    $(Knob::$variant => Setting::value(self.$name, $range),)*
                }
            }
        }

        /// A theme file's `[style]`: any setting may be left out.
        #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
        #[serde(deny_unknown_fields)]
        pub struct StyleFile {
            $(#[serde(default, skip_serializing_if = "Option::is_none")] pub $name: Option<$ty>,)*
        }

        impl StyleFile {
            fn over(&self, mut s: Style) -> Style {
                $(if let Some(v) = self.$name { s.$name = v; })*
                s
            }

            /// These settings laid over `base`'s.
            pub fn layered(&self, base: &StyleFile) -> StyleFile {
                StyleFile { $($name: self.$name.or(base.$name),)* }
            }

            pub fn is_empty(&self) -> bool {
                true $(&& self.$name.is_none())*
            }

            /// Sets `knob` to `v`; false if `v` isn't the knob's kind of value.
            pub fn set(&mut self, knob: Knob, v: &Value) -> bool {
                match knob {
                    $(Knob::$variant => match Setting::from_value(v) {
                        Some(x) => { self.$name = Some(x); true }
                        None => false,
                    },)*
                }
            }

            /// Every setting of `s`, as a file writes it in full.
            pub fn full(s: &Style) -> StyleFile {
                StyleFile { $($name: Some(s.$name),)* }
            }
        }
    };
}

const fn r(min: f32, max: f32, step: f32) -> Option<Range> {
    Some((min, max, step))
}

knobs! {
    Font font: Name = Name::lit("Inter"), None, "The UI font: a family installed on this Mac, or a list (\"Inter, Helvetica\").";
    MonoFont mono_font: Name = Name::lit("ui-monospace"), None, "The monospaced font (type styles with font = \"mono\").";
    DisplayFont display_font: Name = Name::lit(""), None, "A display font for type styles with font = \"display\" (empty: the UI font).";
    PanelRadius panel_radius: f32 = 16.0, r(0.0, 40.0, 1.0), "The launcher's and Settings' corner radius.";
    BorderWidth border_width: f32 = 1.0, r(0.0, 6.0, 0.5), "The width of the outline round the launcher and the action bar.";
    PanelShadow panel_shadow: Shadow = Shadow::None, None, "The shadow under the launcher and Settings (hard: a solid offset copy in the shadow colour).";
    ShadowOffset shadow_offset: f32 = 0.0, r(0.0, 16.0, 1.0), "How far hard shadows fall, down and right (cards and menus take part of it).";
    Glow glow: bool = false, None, "Blur the launcher's hard shadow into a glow.";
    SearchHeight search_height: f32 = 58.0, r(40.0, 110.0, 1.0), "The search field's height.";
    SearchRule search_rule: f32 = 0.0, r(0.0, 6.0, 0.5), "A line under the search field, in the border colour (0: none).";
    SearchIcon search_icon: Name = Name::lit("magnifier"), None, "What leads the search field: \"magnifier\", any text (\"→\", \"rycast:~$\"), or empty for nothing.";
    ListInset list_inset: f32 = 8.0, r(0.0, 48.0, 1.0), "The space between the launcher's sides and its rows.";
    RowHeight row_height: f32 = 38.0, r(24.0, 64.0, 1.0), "A result row's height.";
    RowRadius row_radius: f32 = 8.0, r(0.0, 32.0, 1.0), "A result row's corner radius (and the pick's).";
    RowRules row_rules: bool = false, None, "Hairlines between rows, in the separator colour.";
    Icons icons: Icons = Icons::Tiles, None, "What leads a result row: its icon on a tile, nothing, or a caret on the picked row.";
    IconSize icon_size: f32 = 22.0, r(12.0, 40.0, 1.0), "A row icon's size.";
    IconRadius icon_radius: f32 = 5.0, r(0.0, 20.0, 1.0), "An icon tile's corner radius.";
    Pick pick: Pick = Pick::Fill, None, "How the picked row is marked.";
    PickWidth pick_width: f32 = 0.0, r(0.0, 6.0, 0.5), "The picked row's outline (boxed) or bar (bar) width.";
    Kinds kinds: bool = true, None, "Show what each row is (Command, Application) at its right.";
    KindCase kind_case: Case = Case::Normal, None, "How kinds are cased.";
    SectionHeight section_height: f32 = 28.0, r(16.0, 60.0, 1.0), "A section heading's height over its rows.";
    HeadingCase heading_case: Case = Case::Normal, None, "How section headings are cased.";
    HeadingPrefix heading_prefix: Name = Name::lit(""), None, "Text before every section heading (\"// \", \"■ \").";
    HeadingSuffix heading_suffix: Name = Name::lit(""), None, "Text after every section heading.";
    HeadingAccent heading_accent: bool = false, None, "Section headings in the accent colour.";
    BarHeight bar_height: f32 = 34.0, r(24.0, 48.0, 1.0), "The action bar's height.";
    BarInset bar_inset: f32 = 10.0, r(4.0, 30.0, 1.0), "The action bar's distance from the launcher's corner.";
    PillRadius pill_radius: f32 = 17.0, r(0.0, 24.0, 1.0), "The action bar's and status pills' corner radius.";
    CardHeight card_height: f32 = 124.0, r(90.0, 180.0, 1.0), "The calculator card's height.";
    ControlRadius control_radius: f32 = 5.0, r(0.0, 16.0, 1.0), "Keycaps', chips', buttons' and fields' corner radius.";
    ControlBorder control_border: f32 = 0.0, r(0.0, 4.0, 0.5), "An outline round buttons, keycaps and segmented controls, in the border colour.";
    CardRadius card_radius: f32 = 10.0, r(0.0, 32.0, 1.0), "Settings cards' corner radius.";
    CardFill card_fill: CardFill = CardFill::Wash, None, "What fills a Settings card.";
    CardEdges card_edges: CardEdges = CardEdges::Box, None, "A Settings card's outline: a box, or rules above and below.";
    CardBorder card_border: f32 = 1.0, r(0.0, 4.0, 0.5), "A Settings card's outline width, in the separator colour.";
    CardDashed card_dashed: bool = false, None, "Dash Settings cards' outlines.";
    CardShadow card_shadow: Shadow = Shadow::None, None, "The shadow under Settings cards and the launcher's menus.";
    SidebarTiles sidebar_tiles: Tiles = Tiles::Filled, None, "How Settings' sidebar draws its icons.";
    SidebarAccent sidebar_accent: bool = true, None, "Fill the picked Settings tab with the accent; off, it is marked as the launcher marks its pick.";
    SwitchRadius switch_radius: f32 = 11.0, r(0.0, 11.0, 1.0), "A switch's corner radius (11: round, 0: square).";
    ButtonCase button_case: Case = Case::Normal, None, "How Settings' button labels are cased.";
    ButtonShadow button_shadow: bool = false, None, "Settings' buttons stand on the raised colour with a small hard shadow.";
}

/// `s` as a TOML string.
fn quoted(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

impl Value {
    /// As a theme file writes it.
    pub fn toml(&self) -> String {
        match self {
            Value::Number(n, _) => format!("{n}"),
            Value::Flag(b) => format!("{b}"),
            Value::Choice(w, _) => quoted(w),
            Value::Text(t) => quoted(t),
        }
    }
}

impl Type {
    /// As a theme file writes it: an inline table.
    pub fn toml(&self) -> String {
        format!(
            "{{ size = {}, weight = {}, font = \"{}\", tracking = {}, line_height = {}, italic = {} }}",
            self.size,
            self.weight,
            self.font.word(),
            self.tracking,
            self.line_height,
            self.italic
        )
    }
}

impl Case {
    pub fn apply(self, s: &str) -> String {
        match self {
            Case::Normal => s.to_owned(),
            Case::Upper => s.to_uppercase(),
            Case::Lower => s.to_lowercase(),
        }
    }
}

impl Style {
    /// This style with a theme file's `[style]` and `[type]` laid over it.
    pub fn with(self, style: &StyleFile, types: &TypesFile) -> Style {
        let mut s = style.over(self);
        s.types = types.over(s.types);
        s
    }

    /// `t` as Rune draws it: its font named from this style's.
    pub fn text(&self, t: Type) -> TextStyle {
        let family = match t.font {
            FontRole::Sans => Family::Sans,
            FontRole::Mono => Family::Mono,
            FontRole::Display if self.display_font.is_empty() => Family::Sans,
            FontRole::Display => Family::Named(self.display_font.as_str()),
        };
        let s = TextStyle::new(t.size, t.weight).family(family).tracking(t.tracking).lh(t.line_height);
        if t.italic { s.italic() } else { s }
    }

    /// A section heading's words: cased, between the prefix and suffix.
    pub fn heading(&self, label: &str) -> String {
        format!("{}{}{}", self.heading_prefix.as_str(), self.heading_case.apply(label), self.heading_suffix.as_str())
    }

    /// A hard shadow `k` of the way out (menus and cards take part of the launcher's).
    pub fn hard(&self, k: f32, color: rune::Color) -> Option<rune::Shadow> {
        (self.shadow_offset > 0.0).then_some(rune::Shadow { x: self.shadow_offset * k, y: self.shadow_offset * k, blur: 0.0, spread: 0.0, color, inset: false })
    }
}

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

thread_local! {
    static CURRENT: RefCell<Style> = RefCell::new(Style::default());
}

/// Draws with `style` from now on (the theme showing; called with the palette each frame).
pub fn install(style: &Style) {
    CURRENT.with_borrow_mut(|c| {
        if c != style {
            *c = *style;
        }
    });
}

/// Reads the style drawing now.
pub fn with<R>(f: impl FnOnce(&Style) -> R) -> R {
    CURRENT.with_borrow(f)
}

/// The style drawing now.
pub fn current() -> Style {
    with(|s| *s)
}
