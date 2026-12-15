//! Themes: every colour Rycast draws with is a named token, and a theme sets them for one
//! appearance. The built-in themes are [`Palette::base`] plus a few overrides; a user theme is a
//! TOML file (`<config>/themes/<id>.toml`) that names its appearance and overrides any tokens:
//!
//! ```toml
//! name = "My Dark"
//! appearance = "dark"   # the tokens it leaves out come from Rycast Dark
//!
//! [colors]
//! accent = "#7c5cff"
//! selection = "#7c5cff40"
//! ```
//!
//! Colours are sRGB hex: `#rgb`, `#rrggbb` or `#rrggbbaa`. A theme also sets its fonts, sizes,
//! corners, borders and shadows under `[style]` and `[type]` ([`crate::style`]), so a theme can be
//! a whole look and not only colours: the built-in looks (Brutalist, Minimal, Luxe…) are theme
//! files in `crates/rycast-ui/themes/`.

use std::collections::BTreeMap;
use std::fmt;

use rune::Color;
use serde::{Deserialize, Serialize};

use crate::looks::{self, EffectDef, ShaderDef};
use crate::style::{Knob, Style, StyleFile, TypeToken, TypesFile};

/// Light or dark appearance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    Light,
    Dark,
}

impl Appearance {
    pub const ALL: [Appearance; 2] = [Appearance::Dark, Appearance::Light];

    pub fn word(self) -> &'static str {
        match self {
            Appearance::Light => "light",
            Appearance::Dark => "dark",
        }
    }
}

/// A colour as a theme file writes it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hex(pub Color);

impl Serialize for Hex {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.0.hex())
    }
}

impl<'de> Deserialize<'de> for Hex {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        rune::color::hex(s.trim()).map(Hex).ok_or_else(|| serde::de::Error::custom(format!("“{s}” is not a colour: write #rgb, #rrggbb or #rrggbbaa")))
    }
}

/// Declares the tokens once: [`Token`], [`Palette`]'s fields, a theme file's `[colors]` table
/// ([`Colors`]), and each token's file key and what it colours.
macro_rules! tokens {
    ($($variant:ident $name:ident: $doc:literal,)*) => {
        /// A colour a theme sets, by what it is for.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Token {
            $(#[doc = $doc] $variant,)*
        }

        impl Token {
            /// Every token, in drawing order.
            pub const ALL: &[Token] = &[$(Token::$variant,)*];

            /// Its key in a theme file's `[colors]`.
            pub fn key(self) -> &'static str {
                match self {
                    $(Token::$variant => stringify!($name),)*
                }
            }

            /// What it colours.
            pub fn doc(self) -> &'static str {
                match self {
                    $(Token::$variant => $doc,)*
                }
            }

            /// The token a theme file's key names.
            pub fn parse(key: &str) -> Option<Token> {
                Token::ALL.iter().copied().find(|t| t.key() == key)
            }
        }

        /// Semantic colours, named for what they are for, resolved for one appearance. Features
        /// and the shell draw with these, never with literal colours.
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct Palette {
            pub appearance: Appearance,
            $(#[doc = $doc] pub $name: Color,)*
        }

        /// A theme file's `[colors]`: any token may be left out.
        #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
        #[serde(deny_unknown_fields)]
        pub struct Colors {
            $(#[serde(default, skip_serializing_if = "Option::is_none")] pub $name: Option<Hex>,)*
        }

        impl Colors {
            /// These colours laid over `base`'s: each one set here wins.
            pub fn layered(&self, base: &Colors) -> Colors {
                Colors { $($name: self.$name.or(base.$name),)* }
            }

            pub fn is_empty(&self) -> bool {
                true $(&& self.$name.is_none())*
            }

            /// Sets `token` to `color`.
            pub fn set(&mut self, token: Token, color: Color) {
                match token {
                    $(Token::$variant => self.$name = Some(Hex(color)),)*
                }
            }
        }

        impl Palette {
            /// This palette with `colors` laid over it. A theme that sets its background and not
            /// where it fades to doesn't fade.
            pub fn with(mut self, colors: &Colors) -> Palette {
                $(if let Some(Hex(c)) = colors.$name { self.$name = c; })*
                if colors.background.is_some() && colors.background_end.is_none() {
                    self.background_end = self.background;
                }
                self
            }

            /// `token`'s colour.
            pub fn get(&self, token: Token) -> Color {
                match token {
                    $(Token::$variant => self.$name,)*
                }
            }
        }
    };
}

tokens! {
    Background background: "The launcher's and Settings' surface (translucent: the desktop shows through, blurred on macOS).",
    BackgroundEnd background_end: "The surface's colour at its foot: it fades from background to this (the same: no fade).",
    Border border: "The hairline around the launcher and popovers.",
    Shadow shadow: "The shadow under floating surfaces.",
    Raised raised: "Surfaces floating over the list: the action bar, the ⌘K menu, popovers.",
    Dim dim: "The veil over the launcher behind an alert.",
    Text text: "Titles and typed text.",
    SecondaryText secondary_text: "Subtitles, section headings, kinds and hints.",
    TertiaryText tertiary_text: "Placeholders and the quietest labels.",
    Separator separator: "Lines between areas.",
    Selection selection: "The picked row's fill.",
    SelectionText selection_text: "Text on the picked row.",
    Control control: "Keycaps, alias chips, glyph tiles and plain buttons.",
    Accent accent: "Primary buttons, links and the loading bar.",
    Focus focus: "The ring around the focused form field, and a picked picture's ring.",
    Danger danger: "Errors and destructive actions.",
    Red red: "Plugins' `red`.",
    Orange orange: "Plugins' `orange`.",
    Yellow yellow: "Plugins' `yellow`.",
    Green green: "Plugins' `green`.",
    Blue blue: "Plugins' `blue`.",
    Purple purple: "Plugins' `purple`.",
    Magenta magenta: "Plugins' `magenta`.",
}

/// The colours plugins name (the contract's `ColorName`, less the text colours).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hue {
    Red,
    Orange,
    Yellow,
    Green,
    Blue,
    Purple,
    Magenta,
}

fn c(s: &str) -> Color {
    rune::color::hex(s).unwrap_or(Color::TRANSPARENT)
}

impl Palette {
    /// The default palette for `appearance` (Rycast Dark or Rycast Light): neutral translucent
    /// surfaces and macOS's greys, so it sits with the system, and an accent for the focus ring
    /// and a faint tint in the selection: iris (#5e6ad2) in both, on near black in dark and
    /// light gray in light (Ryan picked them, Dec 12).
    pub fn base(appearance: Appearance) -> Palette {
        // Plugins' named colours: the same lightness and chroma for every hue, a little lighter
        // on dark surfaces.
        let l = if appearance == Appearance::Dark { 0.72 } else { 0.62 };
        let hue = |dl: f32, ch: f32, h: f32| rune::oklch(l + dl, ch, h);
        let hues = (hue(-0.04, 0.19, 25.0), hue(0.02, 0.17, 55.0), hue(0.12, 0.16, 90.0), hue(0.0, 0.16, 150.0), hue(-0.02, 0.16, 255.0), hue(-0.02, 0.18, 300.0), hue(-0.02, 0.2, 345.0));
        let (red, orange, yellow, green, blue, purple, magenta) = hues;
        match appearance {
            Appearance::Dark => Palette {
                appearance,
                background: c("#0d0d0ff6"),
                background_end: c("#0d0d0ff6"),
                border: c("#ffffff24"),
                shadow: c("#00000080"),
                raised: c("#1b1b1e"),
                dim: c("#00000059"),
                text: c("#ececee"),
                secondary_text: c("#8e8e93"),
                tertiary_text: c("#6c6c70"),
                separator: c("#ffffff14"),
                selection: c("#5e6ad22e"),
                selection_text: c("#ffffff"),
                control: c("#ffffff1c"),
                accent: c("#5e6ad2"),
                focus: c("#5e6ad2b3"),
                danger: c("#ff6961"),
                red,
                orange,
                yellow,
                green,
                blue,
                purple,
                magenta,
            },
            Appearance::Light => Palette {
                appearance,
                background: c("#f7f7f8f0"),
                background_end: c("#f7f7f8f0"),
                border: c("#0000001f"),
                shadow: c("#0000004d"),
                raised: c("#ffffff"),
                dim: c("#0000002e"),
                text: c("#1d1d1f"),
                secondary_text: c("#6e6e73"),
                tertiary_text: c("#a1a1a6"),
                separator: c("#0000000f"),
                selection: c("#5e6ad21a"),
                selection_text: c("#1d1d1f"),
                control: c("#0000000f"),
                accent: c("#5e6ad2"),
                focus: c("#5e6ad299"),
                danger: c("#d70015"),
                red,
                orange,
                yellow,
                green,
                blue,
                purple,
                magenta,
            },
        }
    }

    /// A named colour in this theme.
    pub fn hue(&self, hue: Hue) -> Color {
        match hue {
            Hue::Red => self.red,
            Hue::Orange => self.orange,
            Hue::Yellow => self.yellow,
            Hue::Green => self.green,
            Hue::Blue => self.blue,
            Hue::Purple => self.purple,
            Hue::Magenta => self.magenta,
        }
    }

    pub fn is_dark(&self) -> bool {
        self.appearance == Appearance::Dark
    }
}

/// Where a theme comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    BuiltIn,
    /// A file in the themes folder.
    User,
}

/// What a theme sets over Rycast's own look: colours, style and type. The user's changes to a
/// theme (from Settings → Appearance or Quick AI) are an `Overrides` too, laid over the theme's
/// own ([`Theme::changed`]), so a theme with changes still looks like itself.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Overrides {
    #[serde(skip_serializing_if = "Colors::is_empty")]
    pub colors: Colors,
    #[serde(skip_serializing_if = "StyleFile::is_empty")]
    pub style: StyleFile,
    #[serde(rename = "type", skip_serializing_if = "TypesFile::is_empty")]
    pub types: TypesFile,
    /// Shaders by surface (`[shaders.panel]`): see [`crate::looks`].
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub shaders: BTreeMap<String, ShaderDef>,
    /// Effects by id (`[effects.scan]`): see [`crate::looks`].
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub effects: BTreeMap<String, EffectDef>,
}

impl Overrides {
    /// These overrides laid over `base`: each colour, setting or part of a text style set here
    /// wins, and `base` keeps the rest.
    pub fn layered(&self, base: &Overrides) -> Overrides {
        Overrides {
            colors: self.colors.layered(&base.colors),
            style: self.style.layered(&base.style),
            types: self.types.layered(&base.types),
            shaders: looks::layer_map(&self.shaders, &base.shaders, ShaderDef::layered),
            effects: looks::layer_map(&self.effects, &base.effects, EffectDef::layered),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.colors.is_empty() && self.style.is_empty() && self.types.is_empty() && self.shaders.is_empty() && self.effects.is_empty()
    }

    /// Reads changes as `(key, value)` pairs: a colour token (`accent`, `colors.accent`) to a hex
    /// string, a style setting (`row_height`, `style.row_height`) to its value, or a text style
    /// (`row`, `type.row`) to a table of the parts that change (`{ size = 15 }`), or any part of a
    /// shader or effect by its path (`shaders.panel.params.roll`, `effects.scan.scanline`,
    /// `effects.glow` to a whole table). The errors are a theme file's.
    pub fn parse_changes<V: Serialize>(changes: impl IntoIterator<Item = (String, V)>) -> Result<Overrides, String> {
        let mut file = toml::Table::new();
        for (key, value) in changes {
            if let Some((section @ ("shaders" | "effects"), path)) = key.split_once('.') {
                let value = toml::Value::try_from(value).map_err(|e| format!("{key}: {e}"))?;
                let mut at = file.entry(section).or_insert_with(|| toml::Value::Table(toml::Table::new()));
                let parts: Vec<&str> = path.split('.').collect();
                for (i, part) in parts.iter().enumerate() {
                    let toml::Value::Table(t) = at else { return Err(format!("{key}: {} is not a table", parts[..i].join("."))) };
                    if i + 1 == parts.len() {
                        t.insert((*part).to_owned(), value);
                        break;
                    }
                    at = t.entry(*part).or_insert_with(|| toml::Value::Table(toml::Table::new()));
                }
                continue;
            }
            let (section, name) = match key.split_once('.') {
                Some((section @ ("colors" | "style" | "type"), name)) => (section, name.to_owned()),
                Some(_) => return Err(unknown(&key)),
                None if Token::parse(&key).is_some() => ("colors", key.clone()),
                None if Knob::ALL.iter().any(|k| k.key() == key) => ("style", key.clone()),
                None if TypeToken::ALL.iter().any(|t| t.key() == key) => ("type", key.clone()),
                None => return Err(unknown(&key)),
            };
            let value = toml::Value::try_from(value).map_err(|e| format!("{key}: {e}"))?;
            let table = file.entry(section).or_insert_with(|| toml::Value::Table(toml::Table::new()));
            if let toml::Value::Table(t) = table {
                t.insert(name, value);
            }
        }
        toml::Value::Table(file).try_into().map_err(|e: toml::de::Error| e.message().to_owned())
    }

    /// As a theme file writes it (only what is set).
    pub fn to_toml(&self) -> String {
        toml::to_string(self).unwrap_or_default()
    }
}

fn unknown(key: &str) -> String {
    format!("no theme setting `{key}`: name a colour (`accent`), a style setting (`row_height`), a text style (`row`), or a shader or effect's part (`shaders.panel.params.roll`, `effects.scan.scanline`), as `theme.show` lists them")
}

/// A theme: its id (the file name without `.toml`), name, appearance and overrides.
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub id: String,
    pub name: String,
    pub appearance: Appearance,
    pub overrides: Overrides,
    pub origin: Origin,
}

/// A theme file as written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    name: Option<String>,
    appearance: Appearance,
    #[serde(default)]
    colors: Colors,
    #[serde(default)]
    style: StyleFile,
    #[serde(default, rename = "type")]
    types: TypesFile,
    #[serde(default)]
    shaders: BTreeMap<String, ShaderDef>,
    #[serde(default)]
    effects: BTreeMap<String, EffectDef>,
}

/// A theme file that could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Broken {
    pub id: String,
    pub error: String,
}

impl fmt::Display for Broken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.toml: {}", self.id, self.error)
    }
}

impl Theme {
    /// Reads a theme file's text. `id` is its file name without `.toml`.
    pub fn parse(id: &str, text: &str) -> Result<Theme, Broken> {
        let file: File = toml::from_str(text).map_err(|e| Broken { id: id.to_owned(), error: e.message().to_owned() })?;
        let overrides = Overrides { colors: file.colors, style: file.style, types: file.types, shaders: file.shaders, effects: file.effects };
        Ok(Theme { id: id.to_owned(), name: file.name.unwrap_or_else(|| id.to_owned()), appearance: file.appearance, overrides, origin: Origin::User })
    }

    /// This theme with the user's `changes` laid over its own overrides.
    pub fn changed(&self, changes: &Overrides) -> Theme {
        Theme { overrides: changes.layered(&self.overrides), ..self.clone() }
    }

    /// Its resolved colours.
    pub fn palette(&self) -> Palette {
        Palette::base(self.appearance).with(&self.overrides.colors)
    }

    /// Its resolved style and type.
    pub fn style(&self) -> Style {
        Style::default().with(&self.overrides.style, &self.overrides.types)
    }

    /// The themes that come with Rycast, each appearance's default first.
    pub fn built_in() -> Vec<Theme> {
        let theme = |id: &str, name: &str, appearance, overrides: &[(&str, &str)]| {
            let mut colors = Colors::default();
            for (key, hex) in overrides {
                if let Some(token) = Token::parse(key) {
                    colors.set(token, c(hex));
                }
            }
            Theme { id: id.to_owned(), name: name.to_owned(), appearance, overrides: Overrides { colors, ..Overrides::default() }, origin: Origin::BuiltIn }
        };
        let mut themes = vec![
            theme(DEFAULT_DARK, "Rycast Dark", Appearance::Dark, &[]),
            theme(DEFAULT_LIGHT, "Rycast Light", Appearance::Light, &[]),
            theme("midnight", "Midnight", Appearance::Dark, &[
                ("background", "#151826f2"),
                ("raised", "#222739"),
                ("border", "#8ea2ff2e"),
                ("text", "#e8ebf7"),
                ("secondary_text", "#8e96b3"),
                ("tertiary_text", "#646b87"),
                ("selection", "#5b7cfa59"),
                ("selection_text", "#ffffff"),
                ("control", "#8ea2ff24"),
                ("accent", "#7c9bff"),
            ]),
            theme("paper", "Paper", Appearance::Light, &[
                ("background", "#fbf7eef2"),
                ("raised", "#fffdf8"),
                ("border", "#5a4a2a26"),
                ("text", "#2b2520"),
                ("secondary_text", "#7a6e60"),
                ("tertiary_text", "#ab9f90"),
                ("selection", "#c0622d26"),
                ("selection_text", "#2b2520"),
                ("control", "#5a4a2a14"),
                ("accent", "#c0622d"),
            ]),
        ];
        // The looks: whole themes (type, shape and colour), as theme files.
        for (id, text) in LOOKS {
            match Theme::parse(id, text) {
                Ok(t) => themes.push(Theme { origin: Origin::BuiltIn, ..t }),
                Err(e) => eprintln!("rycast: built-in theme {e}"),
            }
        }
        themes
    }

    /// A theme file that sets every token, setting and text style to this theme's: the start of
    /// a custom theme.
    pub fn to_file(&self, name: &str) -> String {
        let p = self.palette();
        let style = self.style();
        let mut out = format!(
            "# A Rycast theme. Edit and save: Rycast picks the change up at once.\n# Colours are sRGB hex: #rgb, #rrggbb or #rrggbbaa. Leave a token out to keep the\n# default for this appearance.\n\nname = \"{name}\"\nappearance = \"{}\"\n\n[colors]\n",
            self.appearance.word()
        );
        for &t in Token::ALL {
            out.push_str(&format!("# {}\n{} = \"{}\"\n", t.doc(), t.key(), p.get(t).hex()));
        }
        out.push_str("\n[style]\n");
        for &k in Knob::ALL {
            out.push_str(&format!("# {}\n{} = {}\n", k.doc(), k.key(), style.get(k).toml()));
        }
        out.push_str("\n# Each text style: size, weight, font (\"sans\", \"mono\" or \"display\"), tracking,\n# line_height (0: 1.25 × size) and italic.\n[type]\n");
        for &t in TypeToken::ALL {
            out.push_str(&format!("# {}\n{} = {}\n", t.doc(), t.key(), style.types.get(t).toml()));
        }
        let looks = Overrides { shaders: self.overrides.shaders.clone(), effects: self.overrides.effects.clone(), ..Overrides::default() };
        out.push_str(&looks::help());
        out.push_str(&looks.to_toml());
        out
    }
}

/// The built-in looks, by id.
const LOOKS: &[(&str, &str)] = &[
    ("brutalist", include_str!("../themes/brutalist.toml")),
    ("minimal", include_str!("../themes/minimal.toml")),
    ("luxe", include_str!("../themes/luxe.toml")),
    ("cyber", include_str!("../themes/cyber.toml")),
    ("terminal", include_str!("../themes/terminal.toml")),
    ("candy", include_str!("../themes/candy.toml")),
    ("editorial", include_str!("../themes/editorial.toml")),
    ("dead-air", include_str!("../themes/dead-air.toml")),
];

/// The default theme for each appearance.
pub const DEFAULT_DARK: &str = "rycast-dark";
pub const DEFAULT_LIGHT: &str = "rycast-light";
