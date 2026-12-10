//! Markdown as the panel draws it, for detail views, list details and Quick AI's answers:
//! Rune Kit's renderer (`rune_kit::Markdown`, CommonMark plus GFM tables and task lists, code
//! fences coloured by language), with Rycast's palette. Partial text while an answer streams in
//! is fine: an unclosed fence is a code block that keeps growing, and a table's columns only move
//! once a row is finished.
//!
//! An image alone on a line (`![alt](address)`) is drawn by `crate::images`, which knows plugin
//! assets, files and the download cache; the text around it goes to the renderer.

use rune::{El, Tx, col};
use rune_kit::{Markdown, MarkdownStyle};
use rycast_ui::{Appearance, Palette, type_};

use crate::App;

/// Whether the text is all there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    Whole,
    /// Still arriving (an answer streaming in): the last table row isn't laid out yet.
    Streaming,
}

/// The renderer's look, from the palette, so a theme reaches Markdown too.
fn style(p: &Palette) -> MarkdownStyle {
    MarkdownStyle::neutral(p.appearance == Appearance::Dark)
        .text(p.text_strong)
        .muted(p.text_weak)
        .heading_color(p.text_strong)
        .link(p.row_selected)
        .link_underline(p.row_selected)
        .inline_code_bg(p.tile)
        .code_block(p.tile, p.separator)
        .quote_rule(p.separator)
        .rule(p.separator)
        .body_font(type_::BODY)
}

/// Appends `md`, drawn, to `area`. `key` names it among other Markdown on screen.
pub fn render(s: &App, key: &str, md: &str, flow: Flow, p: &Palette, mut area: El) -> El {
    let look = style(p);
    let mut chunk = String::new();
    let mut fenced = false;
    let mut part = 0usize;
    let flush = |area: El, chunk: &mut String, part: &mut usize| {
        if chunk.trim().is_empty() {
            chunk.clear();
            return area;
        }
        let built = Markdown::new(std::mem::take(chunk)).streaming(flow == Flow::Streaming).selectable(true).on_link_tx(|_: &mut App, url: &str, tx: &mut Tx| {
            tx.open_url(url).ok();
        });
        *part += 1;
        area.child(col().key(format!("{key}-md{part}")).w_full().min_w(0.0).child(built.render(&look)))
    };
    for line in md.split_inclusive('\n') {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        }
        if !fenced && crate::images::markdown_image(line).is_some() {
            area = flush(area, &mut chunk, &mut part);
            area = crate::images::paragraph(s, line.trim_end(), p, area);
            continue;
        }
        chunk.push_str(line);
    }
    flush(area, &mut chunk, &mut part)
}
