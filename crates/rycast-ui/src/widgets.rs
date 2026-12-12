//! Widgets shared by the shell, features and the plugin host.

use rune::{Color, El, Image, Span, SurfaceFit, col, el, rich, row, spacer, text};

use crate::{Palette, metrics, type_};

/// What sits at the start of a row.
pub enum RowIcon<'a> {
    None,
    /// Already drawn at [`metrics::ICON()`] (a plugin's image, with its mask and tint).
    Drawn(El),
    /// A decoded app icon.
    Image(&'a Image),
    /// A glyph or emoji drawn on a quiet tile (commands, plugin items).
    Glyph(&'a str),
}

/// The glyph Quick AI's rows name for their icon; [`icon`] draws it as the [`sparkle`].
pub const SPARKLE_GLYPH: &str = "✦";

static SPARKLE: rune::Icon = rune::Icon {
    name: "rycast-sparkle",
    view: 24.0,
    body: r#"<path d="M12 2.5C12.6 7.6 14.4 9.4 19.5 10C14.4 10.6 12.6 12.4 12 17.5C11.4 12.4 9.6 10.6 4.5 10C9.6 9.4 11.4 7.6 12 2.5Z" fill="currentColor"/><path d="M18.5 15C18.75 17 19.5 17.75 21.5 18C19.5 18.25 18.75 19 18.5 21C18.25 19 17.5 18.25 15.5 18C17.5 17.75 18.25 17 18.5 15Z" fill="currentColor" opacity="0.6"/>"#,
};

/// Quick AI's sparkle, in the accent.
pub fn sparkle(size: f32, p: &Palette) -> El {
    rune::icon(&SPARKLE, size).color(p.accent)
}

/// The leading icon slot, always the same size so titles line up.
pub fn icon(icon: RowIcon<'_>, selected: bool, p: &Palette) -> El {
    let kk = crate::look::k();
    let slot = el().size(metrics::ICON(), metrics::ICON()).center().radius(kk.icon_r);
    if !kk.icons {
        // No tiles: the terminal marks the pick with a caret, the others leave nothing.
        return match (kk.look, selected) {
            (crate::look::Look::Terminal, true) => el().size(metrics::ICON(), metrics::ICON()).center().child(text(">").font(type_::ROW()).color(p.selection_text)),
            (crate::look::Look::Terminal, false) => el().size(metrics::ICON(), metrics::ICON()),
            _ => el().w(0.0).h(metrics::ICON()),
        };
    }
    match icon {
        RowIcon::None => slot,
        RowIcon::Drawn(el) => el,
        RowIcon::Image(img) => slot.pixels_fit(img.pixels(), SurfaceFit::Fit),
        // Quick AI's rows: the sparkle on an accent-tinted tile.
        RowIcon::Glyph(SPARKLE_GLYPH) => slot.fill(p.accent.alpha(0.16)).child(sparkle(15.0, p)),
        RowIcon::Glyph(g) => {
            let ink = if selected { p.selection_text } else { p.text };
            slot.fill(p.control).child(text(g).font(type_::LABEL()).color(ink))
        }
    }
}

/// One row of results (after Raycast's root search): icon, title, a quieter subtitle, and an
/// optional chip (an alias or hotkey). Callers add accessories, then [`kind`] at the end.
pub fn result_row(key: impl Into<String>, lead: RowIcon<'_>, title: &str, detail: &str, badge: Option<&str>, selected: bool, p: &Palette) -> El {
    let (ink, quiet) = if selected { (p.selection_text, if p.selection.a > 0.9 { p.selection_text.alpha(0.7) } else { p.secondary_text }) } else { (p.text, p.secondary_text) };
    let kk = crate::look::k();
    let gap = if kk.icons { 12.0 } else if kk.look == crate::look::Look::Terminal { 6.0 } else { 0.0 };
    let px = match kk.pick { crate::look::Pick::Bar(w) => 8.0 + w + 8.0, _ => 8.0 };
    let r = row().key(key.into()).h(metrics::ROW_H()).px(px).gap(gap).radius(metrics::ROW_RADIUS()).center_y().hover_fill(hovered(p));
    let r = if kk.row_rules && !selected { r.border_sides([0.0, 0.0, 1.0, 0.0], p.separator) } else { r };
    let mut r = r
        .child(pick_slot("pick", selected, metrics::ROW_RADIUS(), p))
        .child(icon(lead, selected, p))
        .child(text(title).font(type_::ROW()).color(ink).truncate());
    if !kk.icons && kk.look != crate::look::Look::Terminal {
        r = r.gap(14.0);
    }
    if !detail.is_empty() {
        r = r.child(text(detail).font(type_::ROW_DETAIL()).color(quiet).truncate());
    }
    if let Some(b) = badge {
        r = r.child(chip(b, p));
    }
    r.child(spacer())
}

/// The picked row's highlight, laid behind its content. There is one per list (`id`), and
/// it glides from the row it left to the one picked rather than jumping, so the eye follows
/// the pick; typing, which reorders the rows, lands it at once.
pub fn pick(id: &str, radius: f32, p: &Palette) -> El {
    let e = el().key("pick").matched(id).motion(crate::motion::GLIDE).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).radius(radius).fill(p.selection);
    match crate::look::k().pick {
        crate::look::Pick::Fill => e,
        crate::look::Pick::Boxed(w) => e.border(w, if w < 2.0 { p.accent } else { p.text }),
        crate::look::Pick::Bar(w) => e.child(el().pin(Some(0.0), Some(6.0), None, Some(6.0)).w(w).fill(p.accent)),
        crate::look::Pick::Glow => e.box_shadow(rune::Shadow { x: 0.0, y: 0.0, blur: 18.0, spread: 1.0, color: p.selection.alpha(0.7), inset: false }),
        crate::look::Pick::Pillow => e.box_shadow(rune::Shadow { x: 0.0, y: 6.0, blur: 18.0, spread: 0.0, color: p.shadow, inset: false }),
    }
}

/// A row's fill under the pointer: a faint neutral wash, untinted, so the pick still reads as
/// the pick.
pub fn hovered(p: &Palette) -> Color {
    p.control.alpha(p.control.a * 0.5)
}

/// Something clickable that isn't a row (a back button, a hint, a tile): a quiet fill under the
/// pointer and a slight press.
pub fn clickable(el: El, p: &Palette) -> El {
    el.hover_fill(p.control).press_scale(0.96)
}

/// [`pick`] on the picked row, and an empty stand-in on the others, so a row's other children
/// keep their places whether it is picked or not.
pub fn pick_slot(id: &str, selected: bool, radius: f32, p: &Palette) -> El {
    if selected { pick(id, radius, p) } else { el().key("unpicked").pin(Some(0.0), Some(0.0), None, None) }
}

/// What a row is ("Command", "Application"), quiet at its right end, picked or not.
pub fn kind(label: &str, p: &Palette) -> El {
    if !crate::look::k().kinds {
        return el();
    }
    text(crate::look::kind_text(label)).font(type_::KIND()).color(p.secondary_text)
}

/// A small rounded label beside a title: an alias, a hotkey.
pub fn chip(label: &str, p: &Palette) -> El {
    row().px(7.0).h(22.0).center_y().radius(crate::look::k().ctl_r).fill(p.control).child(text(label).font(type_::CAP()).color(p.secondary_text))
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
    row().px(7.0).h(22.0).center_y().radius(crate::look::k().ctl_r).fill(fill).child(text(label).font(type_::LABEL()).color(ink))
}

/// A shortcut as Raycast's action bar shows it: one small square cap per key (`⌘` `K`,
/// `Ctrl` `↵`). Return is always the ↵ glyph, whatever spelled it ("Enter" from Rune's chord
/// labels off macOS), so every hint draws it alike.
pub fn keys(chord: &str, p: &Palette) -> El {
    let mut caps = row().gap(3.0).center_y();
    for part in chord.split(['+', ' ']).filter(|k| !k.is_empty()) {
        let key = part.trim_start_matches(['⌘', '⌥', '⇧', '⌃']);
        for m in part[..part.len() - key.len()].chars() {
            caps = caps.child(cap(modifier_label(m), p));
        }
        let key = match key {
            "Enter" | "Return" | "↩" => "↵",
            k => k,
        };
        if !key.is_empty() {
            caps = caps.child(cap(key, p));
        }
    }
    caps
}

/// A chord written inside running text ("⌘K"), as this platform spells it: "⌘K" on macOS,
/// "Ctrl+K" elsewhere, matching the caps [`keys`] draws.
pub fn chord_text(chord: &str) -> String {
    if cfg!(target_os = "macos") {
        return chord.to_owned();
    }
    let key = chord.trim_start_matches(['⌘', '⌥', '⇧', '⌃']);
    let mut words: Vec<&str> = chord[..chord.len() - key.len()].chars().map(modifier_label).collect();
    words.dedup();
    if !key.is_empty() {
        words.push(key);
    }
    words.join("+")
}

/// A modifier symbol as this platform's keyboard names it: the symbol on macOS; elsewhere the
/// key's word, with ⌘ (Rycast's primary modifier) as Ctrl, as `keycaps` writes chords there.
fn modifier_label(m: char) -> &'static str {
    match (cfg!(target_os = "macos"), m) {
        (true, '⌘') => "⌘",
        (true, '⌥') => "⌥",
        (true, '⇧') => "⇧",
        (true, '⌃') => "⌃",
        (false, '⌘' | '⌃') => "Ctrl",
        (false, '⌥') => "Alt",
        (false, '⇧') => "Shift",
        _ => "",
    }
}

/// Keys already split into caps (`["⇧", "⌘", "⌫"]`), drawn as [`keys`] draws a chord: a menu
/// item's shortcut at the right of its row, as Raycast's Search Menu Bar Items shows it.
pub fn shortcut(caps: &[String], p: &Palette) -> El {
    caps.iter().fold(row().gap(3.0).center_y(), |r, k| r.child(cap(k, p)))
}

fn cap(label: &str, p: &Palette) -> El {
    let c = row().min_w(20.0).h(20.0).px(5.0).center().radius(crate::look::k().ctl_r.min(6.0)).fill(p.control).child(text(label).font(type_::CAP()).color(p.secondary_text));
    if crate::look::look() == crate::look::Look::Brutal { c.border(1.5, p.text) } else { c }
}

/// The floating bar at the launcher's bottom-right (after Raycast's): the primary action and its
/// keys, then the others quieter (`Actions ⌘K`).
pub fn action_bar(hints: &[(&str, &str)], p: &Palette) -> El {
    action_bar_with(hints, p, |_, hint| hint)
}

/// [`action_bar`] with each hint (its index, its label and keys) passed through `wrap`, so the
/// caller can make it clickable.
pub fn action_bar_with(hints: &[(&str, &str)], p: &Palette, wrap: impl Fn(usize, El) -> El) -> El {
    let bar = row()
        .key("action-bar")
        .h(metrics::BAR_H())
        .pl(14.0)
        .pr(6.0)
        .gap(14.0)
        .center_y()
        .radius(crate::look::k().pill_r)
        .fill(p.raised)
        .border(crate::look::k().border_w.min(2.0), p.border)
        .shadow(4.0, 16.0, p.shadow.alpha(p.shadow.a * 0.5));
    let bar = if crate::look::look() == crate::look::Look::Brutal { bar.box_shadow(rune::Shadow { x: 4.0, y: 4.0, blur: 0.0, spread: 0.0, color: p.shadow, inset: false }) } else { bar };
    let mut bar = bar;
    for (n, (label, chord)) in hints.iter().enumerate() {
        let ink = if n == 0 { p.text } else { p.secondary_text };
        bar = bar.child(wrap(n, row().key(format!("hint-{n}")).h(metrics::BAR_H() - 8.0).px(6.0).mx(-6.0).radius(crate::look::k().pill_r.min((metrics::BAR_H() - 8.0) / 2.0)).hover_fill(p.control).press_scale(0.96).gap(8.0).center_y().child(text(*label).font(type_::BAR()).color(ink)).child(keys(chord, p))));
    }
    bar
}

/// A pill of quiet text on the action bar's band (a toast, the view's title).
pub fn status_pill(label: &str, p: &Palette) -> El {
    status_pill_with(None, label, p)
}

/// A status pill led by an icon (already drawn small): the view's command and its title, as
/// Raycast's foot shows them.
pub fn status_pill_with(icon: Option<El>, label: &str, p: &Palette) -> El {
    let mut pill = row().key("status").h(metrics::BAR_H()).pl(if icon.is_some() { 8.0 } else { 14.0 }).pr(14.0).gap(8.0).center_y().radius(crate::look::k().pill_r).fill(p.raised).border(crate::look::k().border_w.min(2.0), p.border).min_w(0.0);
    if let Some(i) = icon {
        pill = pill.child(i);
    }
    pill.child(text(label).font(type_::BAR()).color(p.secondary_text).truncate())
}

/// Fades rows out where they slide under the action bar: from clear to the panel's surface.
pub fn fade(p: &Palette) -> El {
    let bg = p.background;
    // The launcher also masks the rows out under the band (`clip_fade`), so this veil stays
    // light: a heavier one shows as a darker band on a translucent panel.
    el().key("fade").w_full().h(metrics::FOOT_H() + 12.0).linear_gradient(std::f32::consts::PI, [(0.0, bg.alpha(0.0)), (0.5, bg.alpha(bg.a * 0.8)), (1.0, bg)])
}

/// The calculator's answer as Raycast draws it: the question on the left and the answer on the
/// right, large, an arrow between, and a caption pill under each (when it has one).
pub fn answer_card(question: &str, answer: &str, captions: (Option<&str>, Option<&str>), selected: bool, p: &Palette) -> El {
    let any = captions.0.is_some() || captions.1.is_some();
    let half = |big: El, caption: Option<&str>| {
        let c = col().w_frac(0.5).min_w(0.0).h_full().center().gap(14.0).px(16.0).child(big);
        match caption {
            Some(t) => c.child(row().h(24.0).px(10.0).center_y().radius(12.0).fill(p.control).child(text(t).font(type_::LABEL()).color(p.secondary_text).truncate())),
            // An empty slot of the pill's height, so both halves line up; with no captions
            // at all, none, so the numbers sit in the middle.
            None if any => c.child(el().h(24.0)),
            None => c,
        }
    };
    let fill = if selected { p.selection } else { p.control.alpha(p.control.a * 0.5) };
    // One hairline down the middle, broken by the arrow in a small round badge.
    let divider = || el().w(1.0).grow(1.0).fill(p.separator);
    let arrow = row().size(26.0, 26.0).center().radius(13.0).fill(p.raised).border(1.0, p.border).child(rune::icon(&ARROW_RIGHT, 14.0).color(p.secondary_text));
    row()
        .key("answer")
        .w_full()
        .h(metrics::CARD_H())
        .radius(10.0)
        .fill(fill)
        .child(half(dimmed(question, p).font(type_::HERO()).truncate(), captions.0))
        .child(col().w(26.0).h_full().py(14.0).center().gap(6.0).child(divider()).child(arrow).child(divider()))
        .child(half(text(answer).font(type_::HERO()).color(p.text).truncate(), captions.1))
}

static ARROW_RIGHT: rune::Icon = rune::Icon {
    name: "rycast-arrow-right",
    view: 16.0,
    body: r#"<path d="M3.5 8H12.5M8.5 4L12.5 8L8.5 12" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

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
        // Raycast's destructive button: red text on a dark red tint, not a solid red.
        ButtonStyle::Danger => (p.danger.alpha(0.24), p.danger),
    };
    row().key(key.into()).h(30.0).px(14.0).center().radius(crate::look::k().ctl_r.min(15.0) + 2.0).fill(fill).hover_brightness(if p.is_dark() { 1.15 } else { 0.95 }).press_scale(0.97).child(text(label).font(type_::LABEL()).color(ink))
}

/// A section heading over a group of rows.
pub fn heading(label: &str, p: &Palette) -> El {
    let ink = if matches!(crate::look::look(), crate::look::Look::Cyber | crate::look::Look::Luxe | crate::look::Look::Editorial) { p.accent } else { p.secondary_text };
    row().h(metrics::SECTION_H()).px(8.0).pb(4.0).items_end().child(text(crate::look::heading_text(label)).font(type_::HEADING()).color(ink))
}

/// A card that groups settings or a question: rounded, bordered, padded.
pub fn card(p: &Palette) -> El {
    col().w_full().min_w(0.0).padding(14.0).gap(10.0).radius(10.0).fill(p.control.alpha(p.control.a * 0.4)).border(1.0, p.border)
}

/// A list or grid section's heading: its title, and a quieter subtitle beside it (a count).
pub fn section_heading(title: &str, subtitle: Option<&str>, p: &Palette) -> El {
    let mut r = row().h(metrics::SECTION_H()).px(8.0).pb(4.0).gap(8.0).items_end().child(text(crate::look::heading_text(title)).font(type_::HEADING()).color(p.secondary_text));
    if let Some(s) = subtitle {
        r = r.child(text(s).font(type_::HEADING()).color(p.tertiary_text));
    }
    r
}

/// Quiet text at a row's right end (a count, a date). `tint` colours it.
pub fn accessory_text(label: &str, tint: Option<Color>, _selected: bool, p: &Palette) -> El {
    text(label).font(type_::ROW_DETAIL()).color(tint.unwrap_or(p.secondary_text))
}

/// A tag at a row's right end (Raycast's "Pro"): its text on a pale fill of its colour.
pub fn tag(label: &str, tint: Option<Color>, _selected: bool, p: &Palette) -> El {
    let base = tint.unwrap_or(p.secondary_text);
    row().px(8.0).h(22.0).center_y().radius(11.0).fill(base.alpha(0.16)).child(text(label).font(type_::LABEL()).color(base))
}

/// A thin line under the search field while a view is still loading: a short streak of the
/// accent sweeping across it, as macOS's indeterminate bars do.
pub fn loading_bar(p: &Palette) -> El {
    let streak = el()
        .w_frac(0.3)
        .h_full()
        .linear_gradient(std::f32::consts::FRAC_PI_2, [(0.0, p.accent.alpha(0.0)), (0.5, p.accent), (1.0, p.accent.alpha(0.0))])
        .looping(rune::LoopSpec::slide(1.1, [-1.0, 0.0], [3.4, 0.0]).easing(rune::Easing::EASE_IN_OUT));
    row().key("loading").h(2.0).w_full().clip_rounded(0.0).child(streak)
}

/// What a list or grid shows with no rows: an icon, a title and a quiet description, centred.
pub fn empty_state(icon: Option<El>, title: &str, description: Option<&str>, p: &Palette) -> El {
    // Centred in what shows above the floating action bar, not under it.
    let mut c = col().key("empty").w_full().grow(1.0).center().gap(6.0).pb(metrics::FOOT_H() * 0.5);
    if let Some(i) = icon {
        c = c.child(i.mb(8.0));
    }
    c = c.child(text(title).font(type_::TITLE()).color(p.text).align(rune::Align::Center));
    if let Some(d) = description {
        c = c.child(text(d).font(type_::LABEL()).color(p.secondary_text).wrap().max_w(420.0).align(rune::Align::Center));
    }
    c
}

/// The soft rounded tile an empty state's icon sits on.
pub fn empty_tile(content: El, p: &Palette) -> El {
    el().size(56.0, 56.0).radius(16.0).fill(p.control.alpha(p.control.a * 0.6)).center().child(content)
}

/// The empty state a list or grid falls back on when its plugin gave none: a quiet glass on a
/// soft tile, and what was searched for (Raycast and Finder both name the query), or a plain
/// word when nothing was typed.
pub fn no_results(query: &str, p: &Palette) -> El {
    let q = query.trim();
    let tile = empty_tile(rune::icon(&MAGNIFIER, 26.0).color(p.secondary_text.alpha(p.secondary_text.a * 0.8)), p);
    if q.is_empty() {
        return empty_state(Some(tile), "Nothing Here Yet", None, p);
    }
    let shown: String = if q.chars().count() > 40 { q.chars().take(39).chain(std::iter::once('…')).collect() } else { q.to_owned() };
    empty_state(Some(tile), "No Results", Some(&format!("Nothing matches \u{201c}{shown}\u{201d}")), p)
}

/// Rycast's mark: its app icon (`apps/desktop/assets/icon/icon.svg`) in miniature, a little
/// brighter so it reads at 20 points: a glass search bar on violet casting a ray to a spark. It
/// names the app where Raycast shows its own logo, at the foot of root search.
static MARK: rune::Icon = rune::Icon::svg(
    "rycast-mark",
    r##"<svg viewBox="0 0 32 32"><defs><linearGradient id="rycast-mark-bg" x1="0.2" y1="0" x2="0.6" y2="1"><stop offset="0" stop-color="#6a4dff"/><stop offset="0.6" stop-color="#3a2a9a"/><stop offset="1" stop-color="#1d1560"/></linearGradient><linearGradient id="rycast-mark-ray" x1="18.5" y1="18" x2="24.5" y2="8.5" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="#ff8fd0" stop-opacity="0"/><stop offset="1" stop-color="#ffffff"/></linearGradient></defs><rect x="1" y="1" width="30" height="30" rx="8" fill="url(#rycast-mark-bg)"/><path d="M18.5 18L24.5 8.5" stroke="url(#rycast-mark-ray)" stroke-width="1.8" stroke-linecap="round"/><path d="M24.5 5.4C24.7 7.6 25.3 8.2 27.5 8.5C25.3 8.8 24.7 9.4 24.5 11.6C24.3 9.4 23.7 8.8 21.5 8.5C23.7 8.2 24.3 7.6 24.5 5.4Z" fill="#ffffff"/><rect x="4.5" y="17" width="20" height="8.5" rx="4.25" fill="#ffffff" fill-opacity="0.28" stroke="#ffffff" stroke-opacity="0.55" stroke-width="0.6"/><path d="M8 19.3L10.1 21.25L8 23.2" stroke="#ffffff" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" fill="none"/><path d="M12.5 19.1V23.4" stroke="#d6c9ff" stroke-width="1.4" stroke-linecap="round"/></svg>"##,
);

/// Rycast's mark, `size` points square.
pub fn mark(size: f32) -> El {
    rune::icon(&MARK, size)
}

static TICK: rune::Icon = rune::Icon {
    name: "rycast-tick",
    view: 16.0,
    body: r#"<path d="M4.5 8.3L7 10.8L11.5 5.6" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

static CROSS: rune::Icon = rune::Icon {
    name: "rycast-cross",
    view: 16.0,
    body: r#"<path d="M5.2 5.2L10.8 10.8M10.8 5.2L5.2 10.8" stroke="currentColor" stroke-width="2" stroke-linecap="round" fill="none"/>"#,
};

fn badge(icon: &'static rune::Icon, color: Color) -> El {
    row().size(16.0, 16.0).radius(8.0).center().fill(color).child(rune::icon(icon, 12.0).color(Color::WHITE))
}

/// A round tick on `color`: something finished (a toast's success).
pub fn done_mark(color: Color) -> El {
    badge(&TICK, color)
}

/// An empty state's tile for a failure: a large cross on a soft wash of the danger hue.
pub fn failure_tile(p: &Palette) -> El {
    el().size(56.0, 56.0).radius(16.0).fill(p.danger.alpha(p.danger.a * 0.14)).center().child(rune::icon(&CROSS, 30.0).color(p.danger))
}

/// A round cross on `color`: something failed.
pub fn failed_mark(color: Color) -> El {
    badge(&CROSS, color)
}

static CHEVRON_LEFT: rune::Icon = rune::Icon {
    name: "rycast-chevron-left",
    view: 16.0,
    body: r#"<path d="M10 3.5L5.5 8L10 12.5" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

/// The way back out of a pushed view, at the search bar's start: a chevron on a quiet tile, as
/// Raycast's and Tinycast's back buttons.
pub fn back_button(p: &Palette) -> El {
    row().key("back").size(26.0, 26.0).center().radius(crate::look::k().ctl_r.min(13.0)).fill(p.control).hover_fill(p.control.alpha((p.control.a * 2.0).min(1.0))).press_scale(0.94).child(rune::icon(&CHEVRON_LEFT, 14.0).color(p.secondary_text)).help("Back").label("Back").role("button")
}

/// A magnifying glass (Tinycast's and Raycast's search field lead with one).
static MAGNIFIER: rune::Icon = rune::Icon {
    name: "rycast-magnifier",
    view: 16.0,
    body: r#"<path d="M14 14L10.35 10.35M6.9 11.8C9.6 11.8 11.8 9.6 11.8 6.9C11.8 4.2 9.6 2 6.9 2C4.2 2 2 4.2 2 6.9C2 9.6 4.2 11.8 6.9 11.8Z" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"/>"#,
};

/// The search field's leading magnifying glass.
pub fn magnifier(p: &Palette) -> El {
    match crate::look::k().lead {
        crate::look::Lead::Magnifier => rune::icon(&MAGNIFIER, 22.0).color(p.secondary_text),
        crate::look::Lead::Text("") => el().w(0.0).mr(-12.0),
        crate::look::Lead::Text(t) => text(t).font(type_::SEARCH().tracking(0.0)).color(p.accent).mr(if crate::look::look() == crate::look::Look::Terminal { -4.0 } else { 0.0 }),
    }
}

static CHEVRON_DOWN: rune::Icon = rune::Icon {
    name: "rycast-chevron-down",
    view: 16.0,
    body: r#"<path d="M4.5 6.5L8 10L11.5 6.5" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

static CHEVRON_UP: rune::Icon = rune::Icon {
    name: "rycast-chevron-up",
    view: 16.0,
    body: r#"<path d="M4.5 9.5L8 6L11.5 9.5" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

static CHECK: rune::Icon = rune::Icon {
    name: "rycast-check",
    view: 16.0,
    body: r#"<path d="M3.5 8.5L6.5 11.5L12.5 4.5" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

static INFO: rune::Icon = rune::Icon {
    name: "rycast-info",
    view: 16.0,
    body: r#"<circle cx="8" cy="8" r="6.25" stroke="currentColor" stroke-width="1.3" fill="none"/><path d="M8 7.2V11" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"/><circle cx="8" cy="5" r="0.9" fill="currentColor"/>"#,
};

/// A small chevron: down beside a closed dropdown's value, up while it is open.
pub fn chevron(open: bool, p: &Palette) -> El {
    rune::icon(if open { &CHEVRON_UP } else { &CHEVRON_DOWN }, 14.0).color(p.secondary_text)
}

/// An ⓘ beside a form field's label: its `info` shows on hover.
pub fn info_mark(p: &Palette) -> El {
    rune::icon(&INFO, 13.0).color(p.secondary_text)
}

/// A one-of-many menu's mark: a tick in the accent beside the chosen option, an empty slot of
/// the same width beside the rest (as a macOS pop-up menu marks its current item).
pub fn chosen_mark(on: bool, p: &Palette) -> El {
    let slot = row().size(14.0, 14.0).center();
    if on { slot.child(rune::icon(&CHECK, 13.0).color(p.accent.alpha(1.0))) } else { slot }
}

/// A checkbox (form checkboxes): an outlined square, filled with a tick when on.
pub fn checkbox(on: bool, p: &Palette) -> El {
    let b = row().size(14.0, 14.0).center().radius(3.5);
    if on {
        // On: filled with the accent and a white tick, as macOS draws a checked box.
        b.fill(p.accent.alpha(1.0)).child(rune::icon(&CHECK, 11.0).color(Color::WHITE))
    } else {
        b.border(1.0, p.secondary_text.alpha(p.secondary_text.a * 0.8))
    }
}

/// A menu floating over the launcher (⌘K's actions, ⌘P's choices), as Raycast's: rounded, a
/// hairline border and a soft shadow. Callers pin it and fill it.
pub fn popover(key: &str, width: f32, p: &Palette) -> El {
    let r = crate::look::k().panel_r.min(12.0);
    let pop = col().key(key).w(width).radius(r).clip_rounded(r).fill(p.raised).border(crate::look::k().border_w.max(1.0), p.border).shadow(8.0, 28.0, p.shadow).preserve_focus_on_press(true);
    let o = crate::look::k().hard_shadow;
    if o > 0.0 { pop.box_shadow(rune::Shadow { x: o * 0.6, y: o * 0.6, blur: 0.0, spread: 0.0, color: p.shadow, inset: false }) } else { pop }
}

/// A line across a popover, edge to edge, between its sections.
pub fn popover_rule(p: &Palette) -> El {
    el().h(1.0).w_full().my(4.0).fill(p.separator)
}

/// A small ‹ in the quiet ink: a submenu's heading leads with it (Esc goes back).
pub fn back_chevron(p: &Palette) -> El {
    rune::icon(&CHEVRON_LEFT, 11.0).color(p.secondary_text)
}

/// A popover's small heading (the row the actions are for, a dropdown section).
pub fn popover_heading(label: &str, lead: Option<El>, p: &Palette) -> El {
    let mut r = row().h(26.0).px(12.0).gap(6.0).center_y();
    if let Some(l) = lead {
        r = r.child(l);
    }
    r.child(text(label).font(type_::HEADING()).color(p.secondary_text).truncate())
}

/// Two overlapping pages, the usual copy mark (the UI font has no glyph for it): the back
/// page's visible edges, then the front page's outline.
pub fn copy_glyph(ink: Color) -> El {
    const W: f32 = 1.25;
    let edge = |l: f32, t: f32, w: f32, h: f32| el().size(w, h).fill(ink).pin(Some(l), Some(t), None, None);
    el().size(13.0, 13.0)
        .child(edge(0.0, 0.0, 9.0, W))
        .child(edge(0.0, 0.0, W, 9.0))
        .child(edge(9.0 - W, 0.0, W, 4.0))
        .child(edge(0.0, 9.0 - W, 4.0, W))
        .child(el().size(9.0, 9.0).radius(1.5).border(W, ink).pin(Some(4.0), Some(4.0), None, None))
}
