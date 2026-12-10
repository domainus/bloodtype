//! Widgets shared by the shell, features and the plugin host.

use rune::{Color, El, Image, Span, SurfaceFit, col, el, rich, row, spacer, text};

use crate::{Palette, metrics, type_};

/// What sits at the start of a row.
pub enum RowIcon<'a> {
    None,
    /// Already drawn at [`metrics::ICON`] (a plugin's image, with its mask and tint).
    Drawn(El),
    /// A decoded app icon.
    Image(&'a Image),
    /// A glyph or emoji drawn on a quiet tile (commands, plugin items).
    Glyph(&'a str),
}

/// The leading icon slot, always the same size so titles line up.
pub fn icon(icon: RowIcon<'_>, selected: bool, p: &Palette) -> El {
    let slot = el().size(metrics::ICON, metrics::ICON).center().radius(5.0);
    match icon {
        RowIcon::None => slot,
        RowIcon::Drawn(el) => el,
        RowIcon::Image(img) => slot.pixels_fit(img.pixels(), SurfaceFit::Fit),
        RowIcon::Glyph(g) => {
            let ink = if selected { p.selection_text } else { p.text };
            slot.fill(p.control).child(text(g).font(type_::LABEL).color(ink))
        }
    }
}

/// One row of results (after Raycast's root search): icon, title, a quieter subtitle, and an
/// optional chip (an alias or hotkey). Callers add accessories, then [`kind`] at the end.
pub fn result_row(key: impl Into<String>, lead: RowIcon<'_>, title: &str, detail: &str, badge: Option<&str>, selected: bool, p: &Palette) -> El {
    let (fill, ink, quiet) = if selected { (p.selection, p.selection_text, p.selection_text.mix(p.secondary_text, 0.45)) } else { (Color::TRANSPARENT, p.text, p.secondary_text) };
    let mut r = row()
        .key(key.into())
        .h(metrics::ROW_H)
        .px(8.0)
        .gap(12.0)
        .radius(metrics::ROW_RADIUS)
        .center_y()
        .fill(fill)
        .child(icon(lead, selected, p))
        .child(text(title).font(type_::ROW).color(ink).truncate());
    if !detail.is_empty() {
        r = r.child(text(detail).font(type_::ROW_DETAIL).color(quiet).truncate());
    }
    if let Some(b) = badge {
        r = r.child(chip(b, p));
    }
    r.child(spacer())
}

/// What a row is ("Command", "Application"), quiet at its right end.
pub fn kind(label: &str, selected: bool, p: &Palette) -> El {
    let ink = if selected { p.selection_text.mix(p.secondary_text, 0.45) } else { p.secondary_text };
    text(label).font(type_::ROW_DETAIL).color(ink)
}

/// A small rounded label beside a title: an alias, a hotkey.
pub fn chip(label: &str, p: &Palette) -> El {
    row().px(7.0).h(22.0).center_y().radius(5.0).fill(p.control).child(text(label).font(type_::ROW_DETAIL).color(p.secondary_text))
}

/// A small rounded label: a shortcut (`⌥ Space`), an alias, a kind.
pub fn keycap(label: &str, p: &Palette) -> El {
    keycap_in(label, p.control, p.secondary_text)
}

/// A keycap that stands out: waiting for a chord, or on a picked row.
pub fn keycap_highlighted(label: &str, p: &Palette) -> El {
    keycap_in(label, p.accent.alpha(0.22), p.text)
}

fn keycap_in(label: &str, fill: Color, ink: Color) -> El {
    row().px(7.0).h(22.0).center_y().radius(5.0).fill(fill).child(text(label).font(type_::LABEL).color(ink))
}

/// A shortcut as Raycast's action bar shows it: one small square cap per key (`⌘` `K`,
/// `Ctrl` `Enter`).
pub fn keys(chord: &str, p: &Palette) -> El {
    let mut caps = row().gap(3.0).center_y();
    for part in chord.split(['+', ' ']).filter(|k| !k.is_empty()) {
        let key = part.trim_start_matches(['⌘', '⌥', '⇧', '⌃']);
        for m in part[..part.len() - key.len()].chars() {
            caps = caps.child(cap(&m.to_string(), p));
        }
        if !key.is_empty() {
            caps = caps.child(cap(key, p));
        }
    }
    caps
}

fn cap(label: &str, p: &Palette) -> El {
    row().min_w(22.0).h(22.0).px(5.0).center().radius(5.0).fill(p.control).child(text(label).font(type_::CAP).color(p.secondary_text))
}

/// The floating bar at the launcher's bottom-right (after Raycast's): the primary action and its
/// keys, then the others quieter (`Actions ⌘K`).
pub fn action_bar(hints: &[(&str, &str)], p: &Palette) -> El {
    let mut bar = row()
        .key("action-bar")
        .h(metrics::BAR_H)
        .pl(14.0)
        .pr(6.0)
        .gap(14.0)
        .center_y()
        .radius(metrics::BAR_H / 2.0)
        .fill(p.raised)
        .border(1.0, p.border)
        .shadow(4.0, 16.0, p.shadow.alpha(p.shadow.a * 0.5));
    for (n, (label, chord)) in hints.iter().enumerate() {
        let ink = if n == 0 { p.text } else { p.secondary_text };
        bar = bar.child(row().gap(8.0).center_y().child(text(*label).font(type_::LABEL).color(ink)).child(keys(chord, p)));
    }
    bar
}

/// A round button on the same band as the action bar (bottom-left).
pub fn round_button(key: impl Into<String>, glyph: &str, p: &Palette) -> El {
    row().key(key.into()).size(metrics::BAR_H, metrics::BAR_H).center().radius(metrics::BAR_H / 2.0).fill(p.raised).border(1.0, p.border).child(text(glyph).font(type_::BODY).color(p.secondary_text))
}

/// A pill of quiet text on the action bar's band (a toast, the view's title).
pub fn status_pill(label: &str, p: &Palette) -> El {
    row().key("status").h(metrics::BAR_H).px(14.0).center_y().radius(metrics::BAR_H / 2.0).fill(p.raised).border(1.0, p.border).child(text(label).font(type_::LABEL).color(p.secondary_text).truncate())
}

/// Fades rows out where they slide under the action bar: from clear to the panel's surface.
pub fn fade(p: &Palette) -> El {
    let bg = p.background;
    el().key("fade").w_full().h(metrics::FOOT_H + 12.0).linear_gradient(std::f32::consts::PI, [(0.0, bg.alpha(0.0)), (0.5, bg.alpha(bg.a * 0.8)), (1.0, bg)])
}

/// The calculator's answer as Raycast draws it: the question on the left and the answer on the
/// right, large, an arrow between, and a caption pill under each (when it has one).
pub fn answer_card(question: &str, answer: &str, captions: (Option<&str>, Option<&str>), selected: bool, p: &Palette) -> El {
    let half = |big: El, caption: Option<&str>| {
        let c = col().w_frac(0.5).min_w(0.0).h_full().center().gap(14.0).px(16.0).child(big);
        match caption {
            Some(t) => c.child(row().h(26.0).px(10.0).center_y().radius(6.0).fill(p.control).child(text(t).font(type_::LABEL).color(p.text).truncate())),
            // An empty slot of the pill's height, so both halves line up.
            None => c.child(el().h(26.0)),
        }
    };
    let fill = if selected { p.selection } else { p.control.alpha(p.control.a * 0.5) };
    let divider = || el().w(1.0).grow(1.0).fill(p.separator);
    row()
        .key("answer")
        .w_full()
        .h(metrics::CARD_H)
        .radius(10.0)
        .fill(fill)
        .child(half(dimmed(question, p).font(type_::HERO).truncate(), captions.0))
        .child(col().w(28.0).h_full().center().child(divider()).child(text("→").font(type_::TITLE.lh(28.0)).color(p.secondary_text)).child(divider()))
        .child(half(text(answer).font(type_::HERO).color(p.text).truncate(), captions.1))
}

/// `text` with its operators and joining words dimmed (`2 + 2`, `now in utc`), as Raycast's
/// calculator shows the question.
fn dimmed(text: &str, p: &Palette) -> El {
    const WORDS: &[&str] = &["in", "to", "as", "of", "at", "into", "on", "plus", "minus", "times"];
    let mut spans = Vec::new();
    let mut at = 0;
    for word in text.split_inclusive(|c: char| !c.is_alphanumeric() && c != '.') {
        let end = at + word.len();
        let body = word.trim_end_matches(|c: char| !c.is_alphanumeric() && c != '.');
        if WORDS.contains(&body.to_lowercase().as_str()) {
            spans.push(Span::new(at, at + body.len()).color(p.secondary_text));
        }
        for (i, ch) in word.char_indices().skip(body.len()) {
            if "+-*/×÷^%=()".contains(ch) {
                spans.push(Span::new(at + i, at + i + ch.len_utf8()).color(p.secondary_text));
            }
        }
        at = end;
    }
    rich(text, spans).color(p.text)
}

/// How a button looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonStyle {
    /// The accent color: the action Enter takes, or one in progress.
    Primary,
    Plain,
    /// Red: an action that deletes, or can't be undone.
    Danger,
}

/// A push button.
pub fn button(key: impl Into<String>, label: &str, style: ButtonStyle, p: &Palette) -> El {
    let (fill, ink) = match style {
        ButtonStyle::Primary => (p.accent, Color::WHITE),
        ButtonStyle::Plain => (p.control, p.text),
        ButtonStyle::Danger => (p.danger, Color::WHITE),
    };
    row().key(key.into()).h(30.0).px(14.0).center_y().radius(7.0).fill(fill).child(text(label).font(type_::LABEL).color(ink))
}

/// A section heading over a group of rows.
pub fn heading(label: &str, p: &Palette) -> El {
    row().h(metrics::SECTION_H).px(8.0).pb(4.0).items_end().child(text(label).font(type_::HEADING).color(p.secondary_text))
}

/// A card that groups settings or a question: rounded, bordered, padded.
pub fn card(p: &Palette) -> El {
    col().w_full().min_w(0.0).padding(14.0).gap(10.0).radius(10.0).fill(p.control.alpha(p.control.a * 0.4)).border(1.0, p.border)
}

/// A list or grid section's heading: its title, and a quieter subtitle beside it (a count).
pub fn section_heading(title: &str, subtitle: Option<&str>, p: &Palette) -> El {
    let mut r = row().h(metrics::SECTION_H).px(8.0).pb(4.0).gap(8.0).items_end().child(text(title).font(type_::HEADING).color(p.secondary_text));
    if let Some(s) = subtitle {
        r = r.child(text(s).font(type_::HEADING).color(p.tertiary_text));
    }
    r
}

/// Quiet text at a row's right end (a count, a date). `tint` colours it; untinted, it follows
/// the row's ink.
pub fn accessory_text(label: &str, tint: Option<Color>, selected: bool, p: &Palette) -> El {
    let ink = match (selected, tint) {
        (_, Some(c)) => c,
        (true, None) => p.selection_text.mix(p.secondary_text, 0.45),
        (false, None) => p.secondary_text,
    };
    text(label).font(type_::ROW_DETAIL).color(ink)
}

/// A tag at a row's right end (Raycast's "Pro"): its text on a pale fill of its colour.
pub fn tag(label: &str, tint: Option<Color>, _selected: bool, p: &Palette) -> El {
    let base = tint.unwrap_or(p.secondary_text);
    row().px(8.0).h(22.0).center_y().radius(11.0).fill(base.alpha(0.16)).child(text(label).font(type_::LABEL).color(base))
}

/// A thin bar under the search field that pulses while a view is still loading.
pub fn loading_bar(p: &Palette) -> El {
    static PULSE: &[(f32, f32)] = &[(0.0, 0.2), (0.5, 1.0), (1.0, 0.2)];
    el().key("loading").h(2.0).w_full().fill(p.accent).cycle(rune::Cycle { period: 1.2, phase: 0.0, stops: PULSE, still: 0.7, fps: rune::Cycle::DISPLAY_RATE })
}

/// What a list or grid shows with no rows: an icon, a title and a quiet description, centred.
pub fn empty_state(icon: Option<El>, title: &str, description: Option<&str>, p: &Palette) -> El {
    let mut c = col().key("empty").w_full().grow(1.0).center().gap(8.0);
    if let Some(i) = icon {
        c = c.child(i);
    }
    c = c.child(text(title).font(type_::TITLE).color(p.text));
    if let Some(d) = description {
        c = c.child(text(d).font(type_::LABEL).color(p.secondary_text).wrap().max_w(420.0));
    }
    c
}

/// A magnifying glass (Tinycast's and Raycast's search field lead with one).
static MAGNIFIER: rune::Icon = rune::Icon {
    name: "rycast-magnifier",
    view: 16.0,
    body: r#"<path d="M14 14L10.35 10.35M6.9 11.8C9.6 11.8 11.8 9.6 11.8 6.9C11.8 4.2 9.6 2 6.9 2C4.2 2 2 4.2 2 6.9C2 9.6 4.2 11.8 6.9 11.8Z" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"/>"#,
};

/// The search field's leading magnifying glass.
pub fn magnifier(p: &Palette) -> El {
    rune::icon(&MAGNIFIER, 22.0).color(p.secondary_text)
}
