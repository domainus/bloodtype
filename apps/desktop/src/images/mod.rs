//! Draws the icons plugins give (`rycast_catalog::Icon`, the contract's `Image`) wherever the
//! launcher shows one: rows, grid cells, actions, accessories, markdown. Pictures decode on
//! Rune's decoder threads (`ImageCache`), URLs download on a worker ([`download`]); both paint
//! nothing until they land, so the row shows the image's fallback (or its glyph tile) meanwhile.
//!
//! After Raycast's `Image` (`@raycast/api` `Image.ImageLike`); masks, tints and light/dark
//! sources behave as there.

pub mod download;

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rune::{El, ImageCache, SurfaceFit, el, text};
use rycast_catalog::{Color, Hue, Icon, Image, Kind, Mask, Source};
use rycast_kernel::{Feature, KernelBuilder, Slot};
use rycast_plugin_runtime::Asset;
use rycast_ui::{Appearance, Palette, type_};

use crate::App;
use crate::shell::core::core;

/// Device pixels per point the pictures decode at (Retina).
const SCALE: f32 = 2.0;

/// The most picture handles kept alive between frames.
const HELD_LIMIT: usize = 512;

#[derive(Default)]
pub struct ImageState {
    pub downloads: download::Downloads,
    /// Decoded pictures by source and size, held so the cache keeps them while rows redraw.
    /// Interior mutability: the view asks for pictures while it draws, which only borrows the app.
    held: RefCell<HashMap<(Source, u32), rune::Image>>,
}

pub static IMAGES: Slot<ImageState> = Slot::new();

pub struct ImagesFeature;

impl Feature<App> for ImagesFeature {
    fn id(&self) -> &'static str {
        "images"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.register_slot(&IMAGES);
    }
}

pub fn state(s: &App) -> &ImageState {
    s.kernel.slots.get(&IMAGES)
}

/// `icon` as a decoded picture and its tint, for a surface that draws without the app (the
/// banner's overlay): `None` for a glyph, a colour, or a picture still loading.
pub fn still(s: &App, icon: &Icon, side: f32, p: &Palette) -> Option<(rune::Image, Option<rune::Color>)> {
    match icon {
        Icon::Image(image) if p.appearance == Appearance::Dark && !image.dark.is_none() => still(s, &image.dark, side, p),
        Icon::Image(image) => loaded(s, &image.source, side).map(|img| (img, image.tint.map(|c| color(&c, p)))),
        Icon::File(path) => {
            let c = core(s);
            c.icons.get(path, &c.inbox).map(|img| (img, None))
        }
        _ => None,
    }
}

/// A square icon `side` points wide (rows, actions, accessories).
pub fn icon(s: &App, icon: &Icon, side: f32, selected: bool, p: &Palette) -> El {
    picture(s, icon, side, side, SurfaceFit::Fit, selected, p)
}

/// `icon` drawn into a `w` × `h` box (a grid cell's picture, a markdown image).
pub fn picture(s: &App, icon: &Icon, w: f32, h: f32, fit: SurfaceFit, selected: bool, p: &Palette) -> El {
    let slot = el().size(w, h).center();
    match icon {
        Icon::None => slot,
        Icon::Glyph(g) => glyph(slot, g, w.min(h), None, selected, p),
        Icon::File(path) => {
            let c = core(s);
            match c.icons.get(path, &c.inbox) {
                Some(img) => slot.pixels_fit(img.pixels(), fit),
                None => slot,
            }
        }
        Icon::Image(image) => styled(s, image, w, h, fit, selected, p),
    }
}

fn styled(s: &App, image: &Image, w: f32, h: f32, fit: SurfaceFit, selected: bool, p: &Palette) -> El {
    if p.appearance == Appearance::Dark && !image.dark.is_none() {
        return picture(s, &image.dark, w, h, fit, selected, p);
    }
    let side = w.min(h);
    let radius = match image.mask {
        None => 0.0,
        Some(Mask::Circle) => side / 2.0,
        Some(Mask::RoundedRectangle) => side * 0.22,
    };
    let slot = el().size(w, h).center().radius(radius).clip_rounded(radius);
    let tint = image.tint.map(|c| color(&c, p));
    // A masked picture covers its shape (an avatar fills its circle).
    let fit = if image.mask.is_some() { SurfaceFit::Fill } else { fit };
    match &image.source {
        Source::Glyph(g) => glyph(slot, g, side, tint, selected, p),
        Source::Symbol(name) => match symbol(name, side, tint, selected, p) {
            Some(drawn) => slot.child(drawn),
            None => picture(s, &image.fallback, w, h, fit, selected, p),
        },
        Source::Color(c) => slot.fill(color(c, p)),
        source => match loaded(s, source, w.max(h)) {
            Some(img) => {
                let drawn = slot.pixels_fit(img.pixels(), fit);
                match tint {
                    Some(t) => drawn.pixels_tint(t),
                    None => drawn,
                }
            }
            None => picture(s, &image.fallback, w, h, fit, selected, p),
        },
    }
}

/// A glyph on the quiet tile rows use, sized to the box.
fn glyph(slot: El, g: &str, side: f32, tint: Option<rune::Color>, selected: bool, p: &Palette) -> El {
    let ink = tint.unwrap_or(if selected { p.selection_text } else { p.text });
    let size = (side * 0.62).round().max(9.0);
    let style = rune::tok::TextStyle { size, ..type_::label() }.lh(side);
    slot.radius(5.0).fill(p.control).child(text(g).font(style).color(ink))
}

/// A Lucide icon in the text's ink (or `tint`), a little inside the box. `None` when Lucide has
/// no icon by that name.
fn symbol(name: &str, side: f32, tint: Option<rune::Color>, selected: bool, p: &Palette) -> Option<El> {
    let ink = tint.unwrap_or(if selected { p.selection_text } else { p.text });
    rycast_ui::lucide::draw(name, (side * rycast_ui::lucide::IN_BOX).round(), ink)
}

/// The picture for `source`, still decoding or decoded (it paints once it has, without the view
/// running again); `None` while a URL downloads and when it can't load. Starts loading it (once).
fn loaded(s: &App, source: &Source, box_pt: f32) -> Option<rune::Image> {
    let px = (box_pt * SCALE).ceil() as u32;
    let st = state(s);
    let key = (source.clone(), px);
    if let Some(img) = st.held.borrow().get(&key) {
        return img.error().is_none().then(|| img.clone());
    }
    let c = core(s);
    let cache = c.images.as_ref()?;
    let home = c.os.env.home.as_deref();
    let img = match source {
        Source::Url(url) => match st.downloads.get(url, &c.paths.cache, &c.inbox) {
            download::Fetch::Ready(path) => cache.file_scaled(path, box_pt, SCALE),
            download::Fetch::Running | download::Fetch::Failed => return None,
        },
        Source::File(path) => cache.file_scaled(expand(path, home), box_pt, SCALE),
        Source::FileIcon(path) => cache.app_icon_scaled(expand(path, home), box_pt, SCALE),
        Source::App(app) => cache.app_icon_scaled(app_path(s, app)?, box_pt, SCALE),
        Source::Asset { plugin, path } => match s.plugins.source(plugin)?.asset(path)? {
            Asset::Path(file) => cache.file_scaled(file, box_pt, SCALE),
            Asset::Bytes(bytes) => scaled_bytes(cache, bytes, box_pt),
        },
        Source::Glyph(_) | Source::Symbol(_) | Source::Color(_) => return None,
    };
    let mut held = st.held.borrow_mut();
    if held.len() >= HELD_LIMIT {
        held.clear();
    }
    held.insert(key, img.clone());
    img.error().is_none().then_some(img)
}

fn scaled_bytes(cache: &ImageCache, bytes: &'static [u8], box_pt: f32) -> rune::Image {
    cache.load_scaled(bytes, box_pt, SCALE)
}

/// `~/x` under the home folder.
fn expand(path: &Path, home: Option<&Path>) -> PathBuf {
    match (path.strip_prefix("~"), home) {
        (Ok(rest), Some(home)) => home.join(rest),
        _ => path.to_owned(),
    }
}

/// An app by bundle id (`com.apple.Safari`), name (`Safari`) or path.
fn app_path(s: &App, app: &str) -> Option<PathBuf> {
    if app.starts_with('/') {
        return Some(PathBuf::from(app));
    }
    let c = core(s);
    let key = format!("app:{app}");
    let found = c.catalog.get(&key).or_else(|| c.catalog.items().find(|it| it.kind == Kind::App && it.title.eq_ignore_ascii_case(app)))?;
    found.target.clone()
}

/// A Markdown paragraph: its text lines, with each line that is only an image
/// (`![alt](address)`) drawn as the picture.
pub fn paragraph(s: &App, para: &str, p: &Palette, mut area: El) -> El {
    let mut prose: Vec<&str> = Vec::new();
    let flush = |area: El, prose: &mut Vec<&str>| {
        if prose.is_empty() {
            return area;
        }
        let t = prose.join("\n");
        prose.clear();
        area.child(text(t).font(type_::body()).color(p.text).w_full().wrap())
    };
    for line in para.lines() {
        match markdown_image(line) {
            Some((icon, w, h)) => {
                area = flush(area, &mut prose);
                area = area.child(rune::row().w_full().my(8.0).child(picture(s, &icon, w, h, SurfaceFit::Fit, false, p).clip_rounded(8.0)));
            }
            None => prose.push(line),
        }
    }
    flush(area, &mut prose)
}

/// The default box a Markdown image fits into, in points.
const MARKDOWN_IMAGE: (f32, f32) = (320.0, 180.0);

/// `![alt](address)` alone on a line: an `http(s)://` URL, `asset:<plugin>/<path>` (qualified
/// where the data entered) or `file:<path>`; `?w=120&h=80` after the address sizes the box.
pub fn markdown_image(line: &str) -> Option<(Icon, f32, f32)> {
    let rest = line.trim().strip_prefix("![")?;
    let (_alt, rest) = rest.split_once("](")?;
    let address = rest.strip_suffix(')')?.trim();
    let (address, query) = match address.rsplit_once('?') {
        // Only our own size keys: a URL's own query stays part of it.
        Some((a, q)) if q.split('&').all(|kv| kv.starts_with("w=") || kv.starts_with("h=")) => (a, Some(q)),
        _ => (address, None),
    };
    let (mut w, mut h) = MARKDOWN_IMAGE;
    for kv in query.unwrap_or_default().split('&') {
        match kv.split_once('=') {
            Some(("w", v)) => w = v.parse().unwrap_or(w),
            Some(("h", v)) => h = v.parse().unwrap_or(h),
            _ => {}
        }
    }
    let source = if address.starts_with("https://") || address.starts_with("http://") {
        Source::Url(address.to_owned())
    } else if let Some(a) = address.strip_prefix("asset:") {
        let (plugin, path) = a.split_once('/')?;
        Source::Asset { plugin: plugin.to_owned(), path: path.to_owned() }
    } else {
        Source::File(PathBuf::from(address.strip_prefix("file:")?.trim_start_matches("//")))
    };
    Some((Icon::Image(Box::new(Image::plain(source))), w.clamp(8.0, 640.0), h.clamp(8.0, 640.0)))
}

/// A plugin colour in this appearance.
pub fn color(c: &Color, p: &Palette) -> rune::Color {
    let hex = |b: &[u8; 4]| rune::color::hex(&format!("#{:02x}{:02x}{:02x}{:02x}", b[0], b[1], b[2], b[3])).unwrap_or(p.text);
    match c {
        Color::Rgba(b) => hex(b),
        Color::Themed { light, dark } => hex(if p.appearance == Appearance::Dark { dark } else { light }),
        Color::Named(Hue::PrimaryText) => p.text,
        Color::Named(Hue::SecondaryText) => p.secondary_text,
        Color::Named(h) => p.hue(match h {
            Hue::Red => rycast_ui::Hue::Red,
            Hue::Orange => rycast_ui::Hue::Orange,
            Hue::Yellow => rycast_ui::Hue::Yellow,
            Hue::Green => rycast_ui::Hue::Green,
            Hue::Blue => rycast_ui::Hue::Blue,
            Hue::Purple => rycast_ui::Hue::Purple,
            Hue::Magenta | Hue::PrimaryText | Hue::SecondaryText => rycast_ui::Hue::Magenta,
        }),
    }
}
