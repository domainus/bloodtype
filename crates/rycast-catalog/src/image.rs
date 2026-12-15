//! Icons and colours as plugins give them (the contract's `Image` and `Color`), parsed once where
//! plugin data enters. Headless: the desktop's `images` module draws them.
//!
//! After Raycast's `Image` (`@raycast/api` `Image.ImageLike`: a source with a mask, a tint, a
//! fallback and light and dark versions), with one field per kind of source instead of one
//! string the host has to guess at.

use std::path::PathBuf;

use serde::Deserialize;

/// What a row, cell, accessory or action draws as its icon.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Deserialize)]
#[serde(try_from = "ImageSpec")]
pub enum Icon {
    #[default]
    None,
    /// The OS icon of a file: an app bundle on macOS, a `.desktop` entry on Linux.
    File(PathBuf),
    /// A short text glyph (an emoji, a symbol).
    Glyph(String),
    /// Anything else a plugin can ask for (a picture, a mask, a tint).
    Image(Box<Image>),
}

/// A picture with how to draw it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Image {
    pub source: Source,
    /// Drawn instead in dark appearance.
    pub dark: Icon,
    pub mask: Option<Mask>,
    pub tint: Option<Color>,
    /// Drawn while the picture loads and when it can't.
    pub fallback: Icon,
}

/// Where a picture comes from.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Source {
    Glyph(String),
    /// A Lucide line icon by name (`camera`), from the set the desktop bundles; one it doesn't
    /// have draws the image's fallback.
    Symbol(String),
    /// `http(s)://`, downloaded once and cached on disk.
    Url(String),
    /// A file inside a plugin's folder. Plugin data names it relative to the plugin; the host
    /// qualifies it as `<plugin id>/<path>` where the data enters
    /// (`rycast_plugin_runtime::qualify_assets`).
    Asset { plugin: String, path: String },
    /// A picture file (a leading `~/` not yet expanded).
    File(PathBuf),
    /// The OS icon of any file or folder (a leading `~/` not yet expanded).
    FileIcon(PathBuf),
    /// An app's icon, by bundle id, name or path.
    App(String),
    /// A swatch.
    Color(Color),
}

/// A shape a picture is clipped to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mask {
    Circle,
    RoundedRectangle,
}

/// A colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(try_from = "ColorSpec")]
pub enum Color {
    /// Follows the appearance.
    Named(Hue),
    /// sRGB with alpha.
    Rgba([u8; 4]),
    Themed { light: [u8; 4], dark: [u8; 4] },
}

/// The contract's `ColorName`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hue {
    Red,
    Orange,
    Yellow,
    Green,
    Blue,
    Purple,
    Magenta,
    PrimaryText,
    SecondaryText,
}

impl Icon {
    /// A plain string as plugins write one: a URL when it starts `http(s)://`, else a glyph.
    pub fn parse(text: &str) -> Icon {
        let text = text.trim();
        if text.is_empty() {
            Icon::None
        } else if is_url(text) {
            Icon::Image(Box::new(Image::plain(Source::Url(text.to_owned()))))
        } else {
            Icon::Glyph(text.to_owned())
        }
    }

    /// A Lucide icon by name, drawn plain.
    pub fn symbol(name: &str) -> Icon {
        Icon::Image(Box::new(Image::plain(Source::Symbol(name.to_owned()))))
    }

    pub fn is_none(&self) -> bool {
        *self == Icon::None
    }
}

impl Image {
    pub fn plain(source: Source) -> Self {
        Self { source, dark: Icon::None, mask: None, tint: None, fallback: Icon::None }
    }
}

fn is_url(text: &str) -> bool {
    text.starts_with("https://") || text.starts_with("http://")
}

/// The contract's `Image` as plugins write it.
#[derive(Deserialize)]
#[serde(untagged)]
enum ImageSpec {
    Text(String),
    Spec(Box<SpecFields>),
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct SpecFields {
    glyph: Option<String>,
    symbol: Option<String>,
    url: Option<String>,
    asset: Option<String>,
    file: Option<String>,
    file_icon: Option<String>,
    app: Option<String>,
    color: Option<Color>,
    dark: Option<Icon>,
    mask: Option<String>,
    tint: Option<Color>,
    fallback: Option<Icon>,
}

impl TryFrom<ImageSpec> for Icon {
    type Error = String;

    fn try_from(spec: ImageSpec) -> Result<Self, String> {
        let f = match spec {
            ImageSpec::Text(t) => return Ok(Icon::parse(&t)),
            ImageSpec::Spec(f) => *f,
        };
        let mut sources = Vec::new();
        if let Some(g) = f.glyph {
            sources.push(Source::Glyph(g));
        }
        if let Some(n) = f.symbol {
            sources.push(Source::Symbol(n));
        }
        if let Some(u) = f.url {
            if !is_url(&u) {
                return Err(format!("image url `{u}` must start with https:// or http://"));
            }
            sources.push(Source::Url(u));
        }
        if let Some(a) = f.asset {
            let (plugin, path) = a.split_once('/').ok_or_else(|| format!("image asset `{a}` wasn't qualified with its plugin"))?;
            sources.push(Source::Asset { plugin: plugin.to_owned(), path: path.to_owned() });
        }
        if let Some(p) = f.file {
            sources.push(Source::File(home(&p)));
        }
        if let Some(p) = f.file_icon {
            sources.push(Source::FileIcon(home(&p)));
        }
        if let Some(a) = f.app {
            sources.push(Source::App(a));
        }
        if let Some(c) = f.color {
            sources.push(Source::Color(c));
        }
        let source = match sources.len() {
            1 => sources.remove(0),
            0 => return Err("an image needs one of glyph, symbol, url, asset, file, fileIcon, app or color".into()),
            _ => return Err("an image takes only one of glyph, symbol, url, asset, file, fileIcon, app or color".into()),
        };
        let mask = match f.mask.as_deref() {
            None => None,
            Some("circle") => Some(Mask::Circle),
            Some("roundedRectangle") => Some(Mask::RoundedRectangle),
            Some(m) => return Err(format!("unknown image mask `{m}` (circle or roundedRectangle)")),
        };
        let image = Image { source, dark: f.dark.unwrap_or_default(), mask, tint: f.tint, fallback: f.fallback.unwrap_or_default() };
        // A bare glyph stays the simple kind every row already draws.
        Ok(match image {
            Image { source: Source::Glyph(g), dark: Icon::None, mask: None, tint: None, .. } => Icon::Glyph(g),
            image => Icon::Image(Box::new(image)),
        })
    }
}

/// Kept as written: the desktop expands a leading `~/` when it draws (headless crates don't
/// read the environment).
fn home(path: &str) -> PathBuf {
    PathBuf::from(path)
}

/// The contract's `Color` as plugins write it.
#[derive(Deserialize)]
#[serde(untagged)]
enum ColorSpec {
    Text(String),
    Themed { light: String, dark: String },
}

impl TryFrom<ColorSpec> for Color {
    type Error = String;

    fn try_from(spec: ColorSpec) -> Result<Self, String> {
        match spec {
            ColorSpec::Themed { light, dark } => Ok(Color::Themed { light: rgba(&light)?, dark: rgba(&dark)? }),
            ColorSpec::Text(t) => {
                let hue = match t.as_str() {
                    "red" => Hue::Red,
                    "orange" => Hue::Orange,
                    "yellow" => Hue::Yellow,
                    "green" => Hue::Green,
                    "blue" => Hue::Blue,
                    "purple" => Hue::Purple,
                    "magenta" => Hue::Magenta,
                    "primaryText" => Hue::PrimaryText,
                    "secondaryText" => Hue::SecondaryText,
                    _ => return rgba(&t).map(Color::Rgba),
                };
                Ok(Color::Named(hue))
            }
        }
    }
}

/// `#rgb`, `#rrggbb` or `#rrggbbaa`.
fn rgba(text: &str) -> Result<[u8; 4], String> {
    let bad = || format!("unknown colour `{text}`: a name (red, orange, yellow, green, blue, purple, magenta, primaryText, secondaryText) or a hex #rrggbb");
    let h = text.strip_prefix('#').filter(|h| h.is_ascii()).ok_or_else(bad)?;
    let byte = |s: &str| u8::from_str_radix(s, 16).map_err(|_| bad());
    match h.len() {
        3 => {
            let n = |i: usize| byte(&h[i..i + 1]).map(|v| v * 17);
            Ok([n(0)?, n(1)?, n(2)?, 255])
        }
        6 => Ok([byte(&h[0..2])?, byte(&h[2..4])?, byte(&h[4..6])?, 255]),
        8 => Ok([byte(&h[0..2])?, byte(&h[2..4])?, byte(&h[4..6])?, byte(&h[6..8])?]),
        _ => Err(bad()),
    }
}
