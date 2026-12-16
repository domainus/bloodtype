//! A detail's metadata (the contract's `MetadataItem`, after Raycast's `Detail.Metadata`): labels
//! with an icon and a colour, links, tag lists and separators, beside a detail view's markdown or
//! under a list row's side panel.

use rune::{El, Tx, col, el, row, text};
use rycast_catalog::{Color, Icon};
use rycast_ui::{Palette, type_};
use serde::Deserialize;

use crate::App;

/// One metadata line, parsed from its `type`; each carries only what that kind uses.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(from = "MetaSpec")]
pub enum Meta {
    Label { title: String, text: String, icon: Icon, color: Option<Color> },
    Link { title: String, text: String, url: String },
    Tags { title: String, tags: Vec<Tag> },
    Separator,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Tag {
    pub text: String,
    pub color: Option<Color>,
    pub icon: Icon,
}

/// A metadata line as plugins write it.
#[derive(Default, Deserialize)]
#[serde(default)]
struct MetaSpec {
    #[serde(rename = "type")]
    kind: String,
    title: String,
    text: Option<String>,
    icon: Icon,
    color: Option<Color>,
    url: String,
    tags: Vec<Tag>,
}

impl From<MetaSpec> for Meta {
    fn from(m: MetaSpec) -> Self {
        match m.kind.as_str() {
            "link" => Meta::Link { title: m.title, text: m.text.unwrap_or_else(|| m.url.clone()), url: m.url },
            "tags" => Meta::Tags { title: m.title, tags: m.tags },
            "separator" => Meta::Separator,
            _ => Meta::Label { title: m.title, text: m.text.unwrap_or_default(), icon: m.icon, color: m.color },
        }
    }
}

/// A line's title: small and quiet; its value: the size of a row's title (Raycast's metadata).
const TITLE: rune::tok::TextStyle = rune::tok::TextStyle::new(12.0, 450.0);
const VALUE: rune::tok::TextStyle = rune::tok::TextStyle::new(14.0, 450.0);

/// The lines, one under another, each a quiet title and its value.
pub fn panel(s: &App, items: &[Meta], p: &Palette, mut area: El) -> El {
    for (i, m) in items.iter().enumerate() {
        let key = format!("meta-{i}");
        let (title, value) = match m {
            Meta::Separator => {
                area = area.child(el().key(key).h(1.0).w_full().fill(p.separator));
                continue;
            }
            Meta::Label { title, text: t, icon, color } => {
                let ink = color.as_ref().map_or(p.text, |c| crate::images::color(c, p));
                let mut value = row().gap(6.0).center_y().min_w(0.0);
                if *icon != Icon::None {
                    value = value.child(crate::images::icon(s, icon, 16.0, false, p));
                }
                (title, value.child(text(t.as_str()).font(VALUE).color(ink).wrap().min_w(0.0)))
            }
            Meta::Link { title, text: t, url } => {
                let url = url.clone();
                let link = text(format!("{t} ↗")).role("link").label(t.as_str()).font(VALUE).color(p.accent).focusable(true).wrap().on_press(
                    move |_s: &mut App, tx: &mut Tx| {
                        crate::shell::opens::url(tx, &url).ok();
                    },
                );
                (title, row().min_w(0.0).child(link))
            }
            Meta::Tags { title, tags } => {
                let mut chips = row().gap(6.0).flex_wrap().min_w(0.0);
                for tag in tags {
                    let tint = tag.color.as_ref().map(|c| crate::images::color(c, p));
                    let mut chip = row().h(22.0).px(8.0).gap(4.0).center_y().radius(11.0).fill(tint.map_or(p.control, |c| c.alpha(0.18)));
                    if tag.icon != Icon::None {
                        chip = chip.child(crate::images::icon(s, &tag.icon, 12.0, false, p));
                    }
                    chips = chips.child(chip.child(text(tag.text.as_str()).font(type_::label()).color(tint.unwrap_or(p.text))));
                }
                (title, chips)
            }
        };
        area = area.child(
            col().key(key).w_full().gap(5.0).child(text(title.as_str()).font(TITLE).color(p.secondary_text)).child(value.w_full()),
        );
    }
    area
}

/// The lines as text, for `rycast launcher`.
pub fn describe(items: &[Meta]) -> String {
    items
        .iter()
        .map(|m| match m {
            Meta::Label { title, text, .. } => format!("\n  {title}: {text}"),
            Meta::Link { title, text, url } => format!("\n  {title}: {text} <{url}>"),
            Meta::Tags { title, tags } => format!("\n  {title}: {}", tags.iter().map(|t| format!("[{}]", t.text)).collect::<Vec<_>>().join(" ")),
            Meta::Separator => "\n  —".to_owned(),
        })
        .collect()
}
