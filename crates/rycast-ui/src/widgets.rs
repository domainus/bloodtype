//! Widgets shared by the shell, features and the plugin host.

use rune::{Color, El, Image, Span, SurfaceFit, col, el, rich, row, spacer, text};

use crate::looks::{self, Surface};
use crate::style::{self, Icons, Pick, Shadow};
use crate::{Palette, metrics, type_};

/// What sits at the start of a row.
pub enum RowIcon<'a> {
    None,
    /// Already drawn at [`metrics::icon_size()`] (a plugin's image, with its mask and tint).
    Drawn(El),
    /// A decoded app icon.
    Image(&'a Image),
    /// A glyph or emoji drawn on a quiet tile (plugin items).
    Glyph(&'a str),
    /// A [Lucide](crate::lucide) icon by name, in the row's ink (built-in commands).
    Symbol(&'a str),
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
    let (side, radius, icons) = style::with(|s| (s.icon_size, s.icon_radius, s.icons));
    let slot = el().size(side, side).center().radius(radius);
    match icons {
        Icons::Tiles => {}
        // No icons: the title starts at the row's edge.
        Icons::None => return el().w(0.0).h(side),
        // A shell's prompt on the picked row, a blank of its width on the others.
        Icons::Caret if selected => return slot.child(text(">").font(type_::row()).color(p.selection_text)),
        Icons::Caret => return slot,
    }
    match icon {
        RowIcon::None => slot,
        RowIcon::Drawn(el) => el,
        RowIcon::Image(img) => slot.pixels_fit(img.pixels(), SurfaceFit::Fit),
        // Quick AI's rows: the sparkle on an accent-tinted tile.
        RowIcon::Glyph(SPARKLE_GLYPH) => slot.fill(p.accent.alpha(0.16)).child(sparkle(15.0, p)),
        RowIcon::Glyph(g) => {
            let ink = if selected { p.selection_text } else { p.text };
            slot.fill(p.control).child(text(g).font(type_::label()).color(ink))
        }
        RowIcon::Symbol(name) => {
            let ink = if selected { p.selection_text } else { p.text };
            slot.children(crate::lucide::draw(name, (side * crate::lucide::IN_BOX).round(), ink))
        }
    }
}

/// One row of results (after Raycast's root search): icon, title, a quieter subtitle, and an
/// optional chip (an alias or hotkey). Callers add accessories, then [`kind`] at the end.
pub fn result_row(key: impl Into<String>, lead: RowIcon<'_>, title: &str, detail: &str, badge: Option<&str>, selected: bool, p: &Palette) -> El {
    let ink = if selected { p.selection_text } else { p.text };
    let quiet = quiet_on(selected, p);
    let (icons, pick, pick_width, rules) = style::with(|s| (s.icons, s.pick, s.pick_width, s.row_rules));
    let gap = match icons {
        Icons::Tiles => 12.0,
        Icons::Caret => 6.0,
        Icons::None => 0.0,
    };
    // A bar pick sits in the row's leading padding: the content moves over for it.
    let px = if pick == Pick::Bar { 16.0 + pick_width } else { 8.0 };
    let r = row().key(key.into()).h(metrics::row_height()).px(px).gap(gap).radius(metrics::row_radius()).center_y().hover_fill(hovered(p));
    let r = if rules && !selected { r.border_sides([0.0, 0.0, 1.0, 0.0], p.separator) } else { r };
    let mut r = r
        .child(pick_slot("pick", selected, metrics::row_radius(), p))
        .child(icon(lead, selected, p))
        .child(text(title).font(type_::row()).color(ink).truncate());
    if icons == Icons::None {
        r = r.gap(14.0);
    }
    if !detail.is_empty() {
        r = r.child(text(detail).font(type_::row_detail()).color(quiet).truncate());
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
    looks::dress(mark_pick(e, p), Surface::Picked)
}

/// The theme's mark on a picked row's (or tab's) fill: an outline, a bar, a glow or a raise.
pub fn mark_pick(e: El, p: &Palette) -> El {
    let (pick, w) = style::with(|s| (s.pick, s.pick_width));
    match pick {
        Pick::Fill => e,
        // A heavy outline in the ink, a hairline in the accent.
        Pick::Boxed => e.border(w, if w >= 2.0 { p.text } else { p.accent }),
        Pick::Bar => e.child(el().pin(Some(0.0), Some(6.0), None, Some(6.0)).w(w).fill(p.accent)),
        Pick::Glow => e.box_shadow(rune::Shadow { x: 0.0, y: 0.0, blur: 18.0, spread: 1.0, color: p.selection.alpha(p.selection.a * 0.7), inset: false }),
        Pick::Pillow => e.box_shadow(rune::Shadow { x: 0.0, y: 6.0, blur: 18.0, spread: 0.0, color: p.shadow, inset: false }),
    }
}

/// Quiet text's colour on a row: on an opaque pick (a solid block of colour) the secondary grey
/// can vanish, so it is the pick's ink, faded.
pub fn quiet_on(selected: bool, p: &Palette) -> Color {
    if selected && p.selection.a > 0.9 { p.selection_text.alpha(0.7) } else { p.secondary_text }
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

/// What a row is ("Command", "Application"), quiet at its right end (nothing when the theme
/// hides kinds).
pub fn kind(label: &str, p: &Palette) -> El {
    kind_on(label, false, p)
}

/// [`kind`] on a row that may be picked.
pub fn kind_on(label: &str, selected: bool, p: &Palette) -> El {
    let (shown, case) = style::with(|s| (s.kinds, s.kind_case));
    if !shown {
        return el();
    }
    text(case.apply(label)).font(type_::kind()).color(quiet_on(selected, p))
}

/// A small rounded label beside a title: an alias, a hotkey.
pub fn chip(label: &str, p: &Palette) -> El {
    outlined(row().px(7.0).h(22.0).center_y().radius(control_radius(22.0)).fill(p.control).child(text(label).font(type_::row_detail()).color(p.secondary_text)), p)
}

/// A small rounded label: a shortcut (`⌥ Space`), an alias, a kind.
pub fn keycap(label: &str, p: &Palette) -> El {
    keycap_in(label, p.control, p.secondary_text, p)
}

/// A keycap that stands out: waiting for a chord, or on a picked row.
pub fn keycap_highlighted(label: &str, p: &Palette) -> El {
    keycap_in(label, p.accent.alpha(0.22), p.text, p)
}

/// The theme's control corner for a control `h` tall.
pub fn control_radius(h: f32) -> f32 {
    style::with(|s| s.control_radius).min(h / 2.0)
}

/// A control's corner `extra` rounder than the theme's (buttons a touch rounder than keycaps),
/// unless the theme is square.
pub fn rounder(h: f32, extra: f32) -> f32 {
    let r = style::with(|s| s.control_radius);
    if r == 0.0 { 0.0 } else { (r + extra).min(h / 2.0) }
}

/// `e` outlined as the theme outlines its controls (keycaps, buttons, segments), if it does.
pub fn outlined(e: El, p: &Palette) -> El {
    let w = style::with(|s| s.control_border);
    if w > 0.0 { e.border(w, p.border) } else { e }
}

fn keycap_in(label: &str, fill: Color, ink: Color, p: &Palette) -> El {
    outlined(row().px(7.0).h(22.0).center_y().radius(control_radius(22.0)).fill(fill).child(text(label).font(type_::label()).color(ink)), p)
}

/// A shortcut as Raycast's action bar shows it: one small square cap per key (`⌘` `K`,
/// `Ctrl` `↵`). Return is always the ↵ glyph, whatever spelled it ("Enter" from Rune's chord
/// labels off macOS), so every hint draws it alike.
pub fn keys(chord: &str, p: &Palette) -> El {
    let mut labels = Vec::new();
    for part in chord.split(['+', ' ']).filter(|k| !k.is_empty()) {
        let key = part.trim_start_matches(['⌘', '⌥', '⇧', '⌃', '✦']);
        for m in part[..part.len() - key.len()].chars() {
            labels.push(modifier_label(m).to_owned());
        }
        let key = match key {
            "Enter" | "Return" | "↩" => "↵",
            k => k,
        };
        if !key.is_empty() {
            labels.push(key.to_owned());
        }
    }
    crate::collapse_hyper(labels).iter().fold(row().gap(3.0).center_y(), |r, k| r.child(cap(k, p)))
}

/// A chord written inside running text ("⌘K"), as this platform spells it: "⌘K" on macOS,
/// "Ctrl+K" elsewhere, matching the caps [`keys`] draws.
pub fn chord_text(chord: &str) -> String {
    if cfg!(target_os = "macos") {
        return chord.to_owned();
    }
    let key = chord.trim_start_matches(['⌘', '⌥', '⇧', '⌃', '✦']);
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
        (_, '✦') => crate::HYPER,
        (false, '⌘' | '⌃') => "Ctrl",
        (false, '⌥') => "Alt",
        (false, '⇧') => "Shift",
        _ => "",
    }
}

/// Keys already split into caps (`["⇧", "⌘", "⌫"]`), drawn as [`keys`] draws a chord: a menu
/// item's shortcut at the right of its row, as Raycast's Search Menu Bar Items shows it.
pub fn shortcut(caps: &[String], p: &Palette) -> El {
    crate::collapse_hyper(caps.to_vec()).iter().fold(row().gap(3.0).center_y(), |r, k| r.child(cap(k, p)))
}

fn cap(label: &str, p: &Palette) -> El {
    outlined(row().min_w(20.0).h(20.0).px(5.0).center().radius(control_radius(20.0).min(4.0)).fill(p.control).child(text(label).font(type_::cap()).color(p.secondary_text)), p)
}

/// The floating bar at the launcher's bottom-right (after Raycast's): the primary action and its
/// keys, then the others quieter (`Actions ⌘K`).
pub fn action_bar(hints: &[(&str, &str)], p: &Palette) -> El {
    action_bar_with(hints, p, |_, hint| hint)
}

/// [`action_bar`] with each hint (its index, its label and keys) passed through `wrap`, so the
/// caller can make it clickable.
pub fn action_bar_with(hints: &[(&str, &str)], p: &Palette, wrap: impl Fn(usize, El) -> El) -> El {
    let mut bar = row()
        .key("action-bar")
        .h(metrics::bar_height())
        .pl(14.0)
        .pr(6.0)
        .gap(14.0)
        .center_y()
        .radius(pill_radius())
        .fill(p.raised)
        .border(style::with(|s| s.border_width).min(2.0), p.border)
        .shadow(4.0, 16.0, p.shadow.alpha(p.shadow.a * 0.5));
    if let Some(hard) = style::with(|s| s.hard(0.4, p.shadow)) {
        bar = bar.box_shadow(hard);
    }
    for (n, (label, chord)) in hints.iter().enumerate() {
        let ink = if n == 0 { p.text } else { p.secondary_text };
        bar = bar.child(wrap(n, row().key(format!("hint-{n}")).h(metrics::bar_height() - 8.0).px(6.0).mx(-6.0).radius(pill_radius().min((metrics::bar_height() - 8.0) / 2.0)).hover_fill(p.control).press_scale(0.96).gap(8.0).center_y().child(text(*label).font(type_::bar()).color(ink)).child(keys(chord, p))));
    }
    looks::dress(bar, Surface::Bar)
}

/// The action bar's and status pills' corner.
fn pill_radius() -> f32 {
    style::with(|s| s.pill_radius).min(metrics::bar_height() / 2.0)
}

/// A pill of quiet text on the action bar's band (a toast, the view's title).
pub fn status_pill(label: &str, p: &Palette) -> El {
    status_pill_with(None, label, p)
}

/// A status pill led by an icon (already drawn small): the view's command and its title, as
/// Raycast's foot shows them.
pub fn status_pill_with(icon: Option<El>, label: &str, p: &Palette) -> El {
    let mut pill = row().key("status").h(metrics::bar_height()).pl(if icon.is_some() { 8.0 } else { 14.0 }).pr(14.0).gap(8.0).center_y().radius(pill_radius()).fill(p.raised).border(style::with(|s| s.border_width).min(2.0), p.border).min_w(0.0);
    if let Some(i) = icon {
        pill = pill.child(i);
    }
    pill.child(text(label).font(type_::bar()).color(p.secondary_text).truncate())
}

/// Fades rows out where they slide under the action bar: from clear to the panel's surface.
pub fn fade(p: &Palette) -> El {
    let bg = p.background;
    // The launcher also masks the rows out under the band (`clip_fade`), so this veil stays
    // light: a heavier one shows as a darker band on a translucent panel.
    el().key("fade").w_full().h(metrics::foot_height() + 12.0).linear_gradient(std::f32::consts::PI, [(0.0, bg.alpha(0.0)), (0.5, bg.alpha(bg.a * 0.8)), (1.0, bg)])
}

/// The calculator's answer as Raycast draws it: the question on the left and the answer on the
/// right, large, an arrow between, and a caption pill under each (when it has one).
pub fn answer_card(question: &str, answer: &str, captions: (Option<&str>, Option<&str>), selected: bool, p: &Palette) -> El {
    let any = captions.0.is_some() || captions.1.is_some();
    let half = |big: El, caption: Option<&str>| {
        let c = col().w_frac(0.5).min_w(0.0).h_full().center().gap(14.0).px(16.0).child(big);
        match caption {
            Some(t) => c.child(row().h(24.0).px(10.0).center_y().radius(12.0).fill(p.control).child(text(t).font(type_::label()).color(p.secondary_text).truncate())),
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
    let card = row()
        .key("answer")
        .w_full()
        .h(metrics::card_height())
        .radius(style::with(|s| s.card_radius))
        .fill(fill)
        .child(half(dimmed(question, p).font(type_::hero()).truncate(), captions.0))
        .child(col().w(26.0).h_full().py(14.0).center().gap(6.0).child(divider()).child(arrow).child(divider()))
        .child(half(text(answer).font(type_::hero()).color(p.text).truncate(), captions.1));
    looks::dress(card, Surface::Card)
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
    outlined(row().key(key.into()).h(30.0).px(14.0).center().radius(rounder(30.0, 3.0)).fill(fill), p).hover_brightness(if p.is_dark() { 1.15 } else { 0.95 }).press_scale(0.97).child(text(label).font(type_::label()).color(ink))
}

/// A section heading over a group of rows, cased and decorated as the theme writes headings.
pub fn heading(label: &str, p: &Palette) -> El {
    row().h(metrics::section_height()).px(8.0).pb(4.0).items_end().child(text(style::with(|s| s.heading(label))).font(type_::heading()).color(heading_ink(p)))
}

/// A heading's colour: the accent in themes that colour headings, else quiet.
pub fn heading_ink(p: &Palette) -> Color {
    if style::with(|s| s.heading_accent) { p.accent } else { p.secondary_text }
}

/// A card that groups settings or a question: rounded, bordered, padded.
pub fn card(p: &Palette) -> El {
    col().w_full().min_w(0.0).padding(14.0).gap(10.0).radius(10.0).fill(p.control.alpha(p.control.a * 0.4)).border(1.0, p.border)
}

/// A list or grid section's heading: its title, and a quieter subtitle beside it (a count).
pub fn section_heading(title: &str, subtitle: Option<&str>, p: &Palette) -> El {
    let mut r = row().h(metrics::section_height()).px(8.0).pb(4.0).gap(8.0).items_end().child(text(style::with(|s| s.heading(title))).font(type_::heading()).color(heading_ink(p)));
    if let Some(s) = subtitle {
        r = r.child(text(s).font(type_::heading()).color(p.tertiary_text));
    }
    r
}

/// Quiet text at a row's right end (a count, a date). `tint` colours it.
pub fn accessory_text(label: &str, tint: Option<Color>, _selected: bool, p: &Palette) -> El {
    text(label).font(type_::row_detail()).color(tint.unwrap_or(p.secondary_text))
}

/// A tag at a row's right end (Raycast's "Pro"): its text on a pale fill of its colour.
pub fn tag(label: &str, tint: Option<Color>, _selected: bool, p: &Palette) -> El {
    let base = tint.unwrap_or(p.secondary_text);
    row().px(8.0).h(22.0).center_y().radius(11.0).fill(base.alpha(0.16)).child(text(label).font(type_::label()).color(base))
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
    let mut c = col().key("empty").w_full().grow(1.0).center().gap(6.0).pb(metrics::foot_height() * 0.5);
    if let Some(i) = icon {
        c = c.child(i.mb(8.0));
    }
    c = c.child(text(title).font(type_::title()).color(p.text).align(rune::Align::Center));
    if let Some(d) = description {
        c = c.child(text(d).font(type_::label()).color(p.secondary_text).wrap().max_w(420.0).align(rune::Align::Center));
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

/// Rycast's mark: its app icon (`apps/desktop/assets/icon/icon.svg`) in miniature: the mascot, a
/// one-eyed blob whose black eye holds a glowing text cursor, on an Iris tile. Drawn on the icon's 100-unit grid
/// and scaled in, without the icon's soft shadows, which blur away at 20 points.
static MARK: rune::Icon = rune::Icon::svg(
    "rycast-mark",
    r##"<svg viewBox="0 0 32 32"><defs><linearGradient id="rycast-mark-bg" x1="0.1" y1="0" x2="0.45" y2="1"><stop offset="0" stop-color="#7f89ec"/><stop offset="0.5" stop-color="#5e6ad2"/><stop offset="1" stop-color="#343a8f"/></linearGradient><linearGradient id="rycast-mark-body" x1="20" y1="8" x2="80" y2="96" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="#c9cdfc"/></linearGradient></defs><rect x="1" y="1" width="30" height="30" rx="8" fill="url(#rycast-mark-bg)"/><g transform="translate(3.1 2.6) scale(0.26)"><path d="M50 8 C74 6 92 22 91 44 C90 60 96 76 83 87 C70 97 57 87 44 92 C28 98 8 88 9 68 C10 54 3 40 13 26 C21 14 34 9 50 8 Z" fill="url(#rycast-mark-body)"/><circle cx="53" cy="48.5" r="26.5" fill="#a4abf2" opacity="0.6"/><circle cx="53" cy="48.5" r="25" fill="#0e1030"/><rect x="52.4" y="33" width="8.8" height="31" rx="4.4" fill="#e9ecff"/></g></svg>"##,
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
    row().key("back").size(26.0, 26.0).center().radius(rounder(26.0, 2.0)).fill(p.control).hover_fill(p.control.alpha((p.control.a * 2.0).min(1.0))).press_scale(0.94).child(rune::icon(&CHEVRON_LEFT, 14.0).color(p.secondary_text)).help("Back").label("Back").role("button")
}

/// A magnifying glass (Tinycast's and Raycast's search field lead with one).
static MAGNIFIER: rune::Icon = rune::Icon {
    name: "rycast-magnifier",
    view: 16.0,
    body: r#"<path d="M14 14L10.35 10.35M6.9 11.8C9.6 11.8 11.8 9.6 11.8 6.9C11.8 4.2 9.6 2 6.9 2C4.2 2 2 4.2 2 6.9C2 9.6 4.2 11.8 6.9 11.8Z" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"/>"#,
};

/// What leads the search field: a magnifying glass, or the theme's text (a prompt, an arrow),
/// or nothing.
pub fn magnifier(p: &Palette) -> El {
    match style::with(|s| s.search_icon).as_str() {
        "magnifier" => rune::icon(&MAGNIFIER, 22.0).color(p.secondary_text),
        // Nothing: the field starts where the glass would (the bar's gap is taken back).
        "" => el().w(0.0).mr(-12.0),
        lead => text(lead).font(type_::search().tracking(0.0)).color(p.accent),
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
    let (r, border, hard) = style::with(|s| (s.panel_radius * 0.75, s.border_width.max(1.0), if s.card_shadow == Shadow::Hard { s.hard(0.6, p.shadow) } else { None }));
    let pop = col().key(key).w(width).radius(r).clip_rounded(r).fill(p.raised).border(border, p.border).shadow(8.0, 28.0, p.shadow).preserve_focus_on_press(true);
    match hard {
        Some(h) => pop.box_shadow(h),
        None => pop,
    }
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
    r.child(text(label).font(type_::heading()).color(p.secondary_text).truncate())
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

/// The launcher's and Settings' surface: the theme's corners, fill (fading to `background_end`)
/// and outline. `el` is the panel.
pub fn panel_surface(el: El, p: &Palette) -> El {
    let (r, border) = style::with(|s| (s.panel_radius, s.border_width));
    let mut el = el.radius(r).clip_rounded(r).fill(p.background);
    if p.background_end != p.background {
        el = el.gradient(p.background, p.background_end);
    }
    if border > 0.0 { el.border(border, p.border) } else { el }
}

/// The window around the panel: room for the theme's panel shadow, and the shadow itself under
/// it (a hard one is a solid copy of the panel, offset, glowing when the theme says). `surface`
/// is which window's panel it is ([`Surface::Panel`] or [`Surface::Settings`]): the theme's shader
/// and effects for it go on here.
pub fn panel_backing(panel: El, p: &Palette, surface: Surface) -> El {
    let (shadow, offset, glow, r) = style::with(|s| (s.panel_shadow, s.shadow_offset, s.glow, s.panel_radius));
    let panel = looks::dress(panel, surface);
    let mut outer = col().w_full().h_full().fill(Color::TRANSPARENT);
    // Effects under the panel (a glow, fire) sit where it does, before it.
    let inset = match shadow {
        Shadow::None => [0.0; 4],
        Shadow::Hard => [0.0, 0.0, offset, offset],
        Shadow::Soft => [10.0; 4],
    };
    for slot in looks::under(surface, inset) {
        outer = outer.child(slot);
    }
    match shadow {
        Shadow::None => outer.child(panel),
        Shadow::Hard => {
            let ghost = el().pin(Some(offset), Some(offset), Some(0.0), Some(0.0)).radius(r).fill(p.shadow);
            let ghost = if glow { ghost.box_shadow(rune::Shadow { x: 0.0, y: 0.0, blur: 18.0, spread: 0.0, color: p.shadow.alpha(p.shadow.a * 0.5), inset: false }) } else { ghost };
            outer.pr(offset).pb(offset).child(ghost).child(panel)
        }
        Shadow::Soft => outer.padding(10.0).child(panel.box_shadow(rune::Shadow { x: 0.0, y: 8.0, blur: 24.0, spread: 0.0, color: p.shadow, inset: false })),
    }
}
