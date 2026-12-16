//! Markdown as the panel draws it, for detail views, list details and Quick AI's answers:
//! Rune Kit's renderer (`rune_kit::Markdown`, CommonMark plus GFM tables and task lists, code
//! fences coloured by language), with Rycast's palette. Partial text while an answer streams in
//! is fine: an unclosed fence is a code block that keeps growing, and a table's columns only move
//! once a row is finished.
//!
//! An image alone on a line (`![alt](address)`) is drawn by `crate::images`, which knows plugin
//! assets, files and the download cache; the text around it goes to the renderer. A ```` ```ui ````
//! fence is drawn as a UI outline (`rycast_ui::outline`); one that doesn't parse stays code.

use rune::{Color, El, Tx, col, row};
use rune_kit::{CodeFrame, Markdown, MarkdownStyle};
use rycast_ui::widgets::copy_glyph;
use rune::tok::TextStyle;
use rycast_ui::{Appearance, Palette};

use crate::App;

/// Whether the text is all there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    Whole,
    /// Still arriving (an answer streaming in): the last table row isn't laid out yet.
    Streaming,
}

/// The renderer's look, from the palette, so a theme reaches Markdown too. After Raycast's
/// detail Markdown: large bold headings, roomy paragraphs, links, bullets and task boxes in the
/// accent colour, and tables in a hairline frame with a tinted header row.
fn style(p: &Palette) -> MarkdownStyle {
    MarkdownStyle::neutral(p.appearance == Appearance::Dark)
        .text(p.text)
        // Rune Kit draws list markers (and a code block's language label) in `muted`: Raycast's
        // bullets are the accent.
        .muted(p.accent)
        .heading_color(p.text)
        .link(p.accent)
        .link_underline(p.accent.alpha(0.0))
        .inline_code_bg(p.control)
        .code_block(p.control, p.separator)
        // Rune Kit derives a shell word's (`Variable`) ink from its own neutral greys, which in
        // light mode read as disabled text: the theme's text colour instead.
        .syntax(rune_kit::syntax::Syntax::Variable, p.text)
        // Rune Kit leaves twice the room under a code block as above it; even it out so the
        // block sits with the paragraph it belongs to.
        .code_margin(4.0, 14.0)
        .quote_rule(p.separator)
        .rule(p.separator)
        .body_font(BODY)
        .heading_font(1, TextStyle::new(26.0, 700.0).lh(32.0))
        .heading_font(2, TextStyle::new(20.0, 700.0).lh(26.0))
        .heading_font(3, TextStyle::new(17.0, 650.0).lh(22.0))
        .heading_font(4, TextStyle::new(15.0, 650.0).lh(21.0))
        .heading_margin(1, 4.0, 10.0)
        .heading_margin(2, 22.0, 10.0)
        .heading_margin(3, 18.0, 8.0)
        .heading_margin(4, 14.0, 6.0)
        .paragraph_margin(0.0, 12.0)
        .list(26.0, 10.0)
        .list_margin(4.0, 12.0)
        .strong_weight(650.0)
        .task_checkbox(16.0, 5.0, 2.0, None, p.accent, p.raised.alpha(1.0), rune::Color::TRANSPARENT, p.accent)
        .table(p.border, p.control)
        .table_outline(Some(p.border))
        .table_column_rules(Some(p.border))
        .table_header_text(p.text)
        .table_header_weight(600.0)
        .table_cell_padding(10.0, 10.0)
        .table_full_width(true)
        .table_margin(8.0, 12.0)
}

/// A code block with a copy button at its top right (Tinycast's Quick AI and Raycast's both
/// have one), once its fence has closed.
fn code_frame(card: El, c: &CodeFrame<'_>, ink: Color) -> El {
    let frame = col().key(format!("code-{}", c.index)).w_full().min_w(0.0).child(card);
    if c.open {
        return frame;
    }
    let source = c.source.to_owned();
    let copy = row().key("copy-code").size(26.0, 26.0).center().radius(6.0).help("Copy Code").child(copy_glyph(ink)).on_press(move |s: &mut App| {
        crate::shell::copy(s, source.clone());
        crate::plugin_host::toast(s, "Code copied".into());
    });
    frame.child(copy.pin(None, Some(10.0), Some(8.0), None))
}

/// Markdown's body text: larger than a row's, as Raycast's detail text is.
const BODY: TextStyle = TextStyle::new(15.0, 400.0).lh(21.0);

/// Appends `md`, drawn, to `area`. `key` names it among other Markdown on screen.
pub fn render(s: &App, key: &str, md: &str, flow: Flow, p: &Palette, mut area: El) -> El {
    let look = style(p);
    let ink = p.secondary_text;
    let pal = *p;
    let mut chunk = String::new();
    let mut fenced = false;
    let mut part = 0usize;
    let flush = |area: El, chunk: &mut String, part: &mut usize| {
        if chunk.trim().is_empty() {
            chunk.clear();
            return area;
        }
        let built = Markdown::new(std::mem::take(chunk))
            .streaming(flow == Flow::Streaming)
            .selectable(true)
            .on_link_tx(|_: &mut App, url: &str, tx: &mut Tx| {
                crate::shell::opens::url(tx, url).ok();
            })
            .code_frame(move |card, c| code_frame(card, c, ink))
            .fence_renderer("ui", move |src, c| rycast_ui::outline::parse(src, c.open).ok().map(|parts| rycast_ui::outline::view(&parts, &pal)))
            .code_frame_key([ink.r, ink.g, ink.b, ink.a].map(f32::to_bits));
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
