//! Settings' building blocks, after macOS System Settings (Tinycast's and Raycast's settings
//! windows are the same shape): a sidebar of tabs with coloured icon tiles, a toolbar with back
//! and forward, and pages of grouped inset cards whose rows carry a title, a quieter subtitle
//! and a control at the right (a switch, a pop-up, a button, a segmented choice).
//! Colours come from the theme's [`Palette`]; only Settings' own sizes are chosen here.

use rune::{Color, El, col, el, row, spacer, text};
use rycast_ui::style::{self, CardEdges, CardFill, Shadow, Tiles};
use rycast_ui::widgets::{outlined, rounder};
use rycast_ui::{Palette, type_};

/// The sidebar's width, and its inset from the window's edges (it floats, as in macOS 26).
pub const SIDEBAR_W: f32 = 220.0;
pub const SIDEBAR_INSET: f32 = 8.0;
/// Where macOS draws the traffic lights (the close button's top-left): inside the sidebar.
pub const TRAFFIC_LIGHTS: (f32, f32) = (22.0, 22.0);
/// The band the traffic lights sit in, above the sidebar's search field and level with the
/// toolbar.
pub const TOP_H: f32 = 52.0;
/// The page's content column: as wide as the window allows, up to this.
pub const PAGE_MAX_W: f32 = 640.0;

/// The picked sidebar row's and an on switch's fill: the theme's accent, solid, as System
/// Settings fills them with the system accent (Rycast's is its violet).
pub fn accent_fill(p: &Palette) -> Color {
    p.accent.alpha(1.0)
}

/// A sidebar icon as the theme draws them: a white glyph on a tile of its colour, the glyph in
/// its colour, or in grey.
pub fn tile(icon: &'static rune::Icon, fill: Color, p: &Palette) -> El {
    let slot = row().size(22.0, 22.0).center();
    match style::with(|s| s.sidebar_tiles) {
        Tiles::Filled => slot.radius(style::with(|s| s.icon_radius + 1.0).min(11.0)).fill(fill).child(rune::icon(icon, 14.0).color(Color::WHITE)),
        Tiles::Glyph => slot.child(rune::icon(icon, 15.0).color(fill)),
        Tiles::Mono => slot.child(rune::icon(icon, 15.0).color(p.secondary_text)),
    }
}

/// A sidebar row: its icon tile and title; the picked one is filled with the accent (as macOS
/// fills it with the system accent), its text white.
pub fn side_row(key: String, icon: &'static rune::Icon, tint: Color, title: &str, picked: bool, p: &Palette) -> El {
    // The pick moves at once, as System Settings' sidebar does: a gliding highlight would
    // paint over the neighbouring rows' labels on its way (Rune has no z-order to put it under).
    let (accent, row_h, row_r) = style::with(|s| (s.sidebar_accent, s.row_height, s.row_radius));
    let (fill, ink) = match (picked, accent) {
        (true, true) => (accent_fill(p), Color::WHITE),
        (true, false) => (p.selection, p.selection_text),
        (false, _) => (Color::TRANSPARENT, p.text),
    };
    // As tall as the theme's rows, a little tighter, and as round (System Settings' 32 and 8 in
    // Rycast's own look).
    let r = row().key(key).h((row_h - 6.0).clamp(28.0, 44.0)).px(6.0).gap(9.0).radius(row_r.min(16.0)).center_y().fill(fill).child(tile(icon, tint, p)).child(text(title).font(type_::body()).color(ink));
    match (picked, accent) {
        (true, true) => r,
        // Marked as the launcher marks its pick (an outline, a bar, a glow).
        (true, false) => rycast_ui::widgets::mark_pick(r, p),
        (false, _) => r.hover_fill(p.control.alpha(p.control.a * 0.6)),
    }
}

/// The quiet heading over a group of sidebar rows.
pub fn side_heading(label: &str, p: &Palette) -> El {
    row().h(26.0).px(6.0).pt(8.0).items_end().child(text(style::with(|s| s.heading(label))).font(type_::group()).color(rycast_ui::widgets::heading_ink(p)))
}

/// A section: an optional title, then its rows in one inset card, divided by hairlines.
pub fn section(title: Option<&str>, rows: Vec<El>, p: &Palette) -> El {
    let mut c = col().w_full().min_w(0.0).gap(8.0);
    if let Some(t) = title {
        c = c.child(row().px(10.0).child(text(style::with(|s| s.heading(t))).font(type_::section()).color(p.text)));
    }
    c.child(group(rows, p))
}

/// A section whose heading row carries more than a title (a plugin's origin and count).
pub fn section_with(head: El, rows: Vec<El>, p: &Palette) -> El {
    col().w_full().min_w(0.0).gap(8.0).child(row().w_full().px(10.0).gap(8.0).center_y().child(head)).child(group(rows, p))
}

/// Rows in an inset card, a hairline between each two.
pub fn group(rows: Vec<El>, p: &Palette) -> El {
    let mut g = card(p);
    for (i, r) in rows.into_iter().enumerate() {
        if i > 0 {
            g = g.child(row().w_full().px(12.0).child(el().h(1.0).grow(1.0).fill(p.separator)));
        }
        g = g.child(r);
    }
    g
}

/// A card as the theme draws them: its fill, its outline (a box or rules) and its shadow.
pub fn card(p: &Palette) -> El {
    let s = style::current();
    let fill = match s.card_fill {
        CardFill::Wash => p.control.alpha(p.control.a * 0.55),
        CardFill::Raised => p.raised,
        CardFill::None => Color::TRANSPARENT,
    };
    let mut g = col().w_full().min_w(0.0).radius(s.card_radius).fill(fill);
    if s.card_border > 0.0 {
        g = match s.card_edges {
            CardEdges::Box => g.border(s.card_border, p.separator),
            CardEdges::Rules => g.border_sides([s.card_border, 0.0, s.card_border, 0.0], p.separator),
        };
        if s.card_dashed {
            g = g.border_dash(4.0, 3.0);
        }
    }
    match s.card_shadow {
        Shadow::None => g,
        Shadow::Hard => match s.hard(0.6, p.shadow) {
            Some(h) => g.box_shadow(h),
            None => g,
        },
        Shadow::Soft => g.box_shadow(rune::Shadow { x: 0.0, y: 6.0, blur: 20.0, spread: 0.0, color: p.shadow.alpha(p.shadow.a * 0.45), inset: false }),
    }
}

/// A settings row: a title and an optional grey subtitle at the left, the control at the right.
pub fn setting(title: &str, subtitle: Option<&str>, control: El, p: &Palette) -> El {
    setting_noted(title, subtitle, None, control, p)
}

/// The words of a row never narrow past this, however wide its control: a long control
/// squeezed the subtitle into a column one word wide.
const WORDS_MIN_W: f32 = 220.0;

/// [`setting`] with a status line under the subtitle, in its own colour (why a switch is off
/// or waiting), so the control at the right stays just the control.
pub fn setting_noted(title: &str, subtitle: Option<&str>, note: Option<(&str, Color)>, control: El, p: &Palette) -> El {
    let mut words = col().grow(1.0).min_w(WORDS_MIN_W).gap(2.0).child(text(title).font(type_::body()).color(p.text).wrap().w_full());
    if let Some(s) = subtitle {
        words = words.child(text(s).font(type_::caption()).color(p.secondary_text).wrap().w_full());
    }
    if let Some((n, ink)) = note {
        words = words.child(text(n).font(type_::caption()).color(ink).wrap().w_full());
    }
    // Wraps: a control wider than the room beside the words (the appearance segments at the
    // window's narrowest) drops under them instead of running off the card.
    row().w_full().min_h(44.0).px(12.0).py(8.0).gap(16.0).flex_wrap().center_y().child(words).child(control)
}

/// A settings row whose control is too wide to sit beside its title (a grid of choices): the
/// title on its own line, the control under it at the row's full width.
pub fn setting_stacked(title: &str, control: El, p: &Palette) -> El {
    col().w_full().min_w(0.0).px(12.0).pt(10.0).pb(12.0).gap(10.0).child(text(title).font(type_::body()).color(p.text).wrap().w_full()).child(control)
}

/// A row of anything (lists: hotkeys, aliases), padded like [`setting`].
pub fn plain(content: El) -> El {
    row().w_full().min_h(40.0).px(12.0).py(6.0).gap(8.0).center_y().child(content)
}

/// A line of quiet text in a card (an empty list, an explanation).
pub fn note(label: &str, p: &Palette) -> El {
    row().w_full().min_h(40.0).px(12.0).py(8.0).center_y().child(text(label).font(type_::body()).color(p.secondary_text).wrap().w_full())
}

/// Explanatory text between sections, inset to line up with the cards' titles.
pub fn caption(label: &str, p: &Palette) -> El {
    row().w_full().px(10.0).child(text(label).font(type_::caption()).color(p.secondary_text).wrap().w_full())
}

/// A switch: blue and to the right when on.
pub fn switch(key: impl Into<String>, on: bool, enabled: bool, p: &Palette) -> El {
    let r = style::with(|s| s.switch_radius);
    let knob = el().size(18.0, 18.0).radius((r - 2.0).max(0.0)).fill(Color::WHITE).shadow(1.0, 2.0, p.shadow.alpha(p.shadow.a * 0.5));
    let track = outlined(row().key(key.into()).w(38.0).h(22.0).padding(2.0).radius(r).center_y().fill(if on { accent_fill(p) } else { p.control.alpha((p.control.a * 2.0).min(1.0)) }), p);
    let track = if on { track.child(spacer()).child(knob) } else { track.child(knob).child(spacer()) };
    if enabled { track } else { track.opacity(0.45) }
}

/// A pop-up button: the current choice and the up/down chevrons, as macOS draws one in a form.
pub fn popup(key: impl Into<String>, label: &str, p: &Palette) -> El {
    row()
        .key(key.into())
        .h(26.0)
        .pl(10.0)
        .pr(4.0)
        .gap(8.0)
        .radius(rounder(26.0, 2.0))
        .center_y()
        .hover_fill(p.control.alpha(p.control.a * 0.6))
        .child(text(label).font(type_::body()).color(p.text))
        .child(row().size(18.0, 18.0).radius(rycast_ui::widgets::control_radius(18.0)).center().fill(p.control).child(rune::icon(&UP_DOWN, 12.0).color(p.text)))
}

/// A control's fill under the pointer: a step stronger than [`Palette::control`].
fn pressed(p: &Palette) -> Color {
    p.control.alpha((p.control.a * 1.7).min(1.0))
}

/// A push button, as System Settings draws one in a row.
pub fn push(key: impl Into<String>, label: &str, p: &Palette) -> El {
    push_inked(key, label, p.text, p)
}

/// A push button that deletes something for good: its label in the danger colour.
pub fn push_destructive(key: impl Into<String>, label: &str, p: &Palette) -> El {
    push_inked(key, label, p.danger, p)
}

fn push_inked(key: impl Into<String>, label: &str, ink: Color, p: &Palette) -> El {
    let (case, raised) = style::with(|s| (s.button_case, s.button_shadow));
    let b = row().key(key.into()).h(26.0).px(12.0).radius(rounder(26.0, 2.0)).center_y().fill(p.control).hover_fill(pressed(p)).press_scale(0.97).child(text(case.apply(label)).font(type_::button()).color(ink));
    // Standing on the raised colour with a small hard shadow, in themes that build that way.
    let b = match style::with(|s| s.hard(0.3, p.shadow)) {
        Some(h) if raised => b.fill(p.raised).box_shadow(h),
        _ => b,
    };
    outlined(b, p)
}

/// A shortcut field, as macOS's Keyboard Shortcuts draw one: the chord as keycaps, "Record
/// Shortcut" when there is none, or a ringed "Press keys…" while it listens. Pressing it records.
pub fn shortcut_field(key: impl Into<String>, chord: Option<&str>, recording: bool, p: &Palette) -> El {
    let f = row().key(key.into()).w(150.0).h(26.0).px(6.0).radius(rounder(26.0, 2.0)).center();
    let f = if recording {
        f.fill(p.accent.alpha(p.accent.a * 0.14)).border(1.5, p.focus).child(text("Press keys…").font(type_::label()).color(p.text))
    } else {
        let inner = match chord {
            Some(c) => rycast_ui::widgets::keys(&rycast_ui::keycaps(c), p),
            None => text("Record Shortcut").font(type_::label()).color(p.secondary_text),
        };
        f.fill(p.control.alpha(p.control.a * 0.5)).border(1.0, p.border).hover_fill(p.control).press_scale(0.97).child(inner)
    };
    f.help(if recording { "Press the shortcut, or Esc to stop" } else { "Click to record a shortcut" })
}

/// A small round button with an ✕, to clear what sits beside it.
pub fn clear_button(key: impl Into<String>, p: &Palette) -> El {
    row().key(key.into()).size(20.0, 20.0).radius(10.0).center().fill(p.control).hover_fill(p.secondary_text.alpha(p.secondary_text.a * 0.35)).press_scale(0.9).help("Clear").child(rune::icon(&CLEAR, 10.0).color(p.secondary_text))
}

/// A segmented control's segment (the caller puts them in [`segments`]).
pub fn segment(key: String, label: &str, on: bool, p: &Palette) -> El {
    row()
        .key(key)
        .h(24.0)
        .px(12.0)
        .center_y()
        .radius(rounder(24.0, 1.0))
        .fill(if on { p.raised } else { Color::TRANSPARENT })
        .hover_fill(if on { p.raised } else { p.control })
        .child(text(label).font(type_::body()).color(if on { p.text } else { p.secondary_text }))
}

/// The track that holds a segmented control's segments.
pub fn segments(p: &Palette) -> El {
    outlined(row().gap(2.0).padding(2.0).radius(rounder(28.0, 3.0)).fill(p.control), p)
}

/// The toolbar's back or forward button (dim when there's nowhere to go).
pub fn nav_button(key: &str, icon: &'static rune::Icon, enabled: bool, p: &Palette) -> El {
    row().key(key).size(30.0, 28.0).center().child(rune::icon(icon, 14.0).color(if enabled { p.text } else { p.tertiary_text }))
}

/// The capsule that holds back and forward.
pub fn nav_pill(back: El, forward: El, p: &Palette) -> El {
    outlined(row().h(28.0).radius(rounder(28.0, 9.0)).px(3.0).center_y().fill(p.control), p).child(back).child(el().w(1.0).h(16.0).fill(p.separator)).child(forward)
}

macro_rules! icons {
    ($($id:ident $name:literal $body:literal;)*) => {$(
        pub static $id: rune::Icon = rune::Icon { name: $name, view: 16.0, body: $body };
    )*};
}

icons! {
    BACK "rycast-settings-back" r#"<path d="M10 3L5 8L10 13" stroke="currentColor" stroke-width="1.6" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"#;
    FORWARD "rycast-settings-forward" r#"<path d="M6 3L11 8L6 13" stroke="currentColor" stroke-width="1.6" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"#;
    UP_DOWN "rycast-settings-up-down" r#"<path d="M5 6.5L8 3.5L11 6.5M5 9.5L8 12.5L11 9.5" stroke="currentColor" stroke-width="1.6" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"#;
    SEARCH "rycast-settings-search" r#"<path d="M14 14L10.35 10.35M6.9 11.8C9.6 11.8 11.8 9.6 11.8 6.9C11.8 4.2 9.6 2 6.9 2C4.2 2 2 4.2 2 6.9C2 9.6 4.2 11.8 6.9 11.8Z" stroke="currentColor" stroke-width="1.5" fill="none" stroke-linecap="round"/>"#;
    GEAR "rycast-settings-gear" r#"<path d="M8 1.5l1.2 1.6 2-.4.6 1.9 1.9.6-.4 2L14.5 8l-1.6 1.2.4 2-1.9.6-.6 1.9-2-.4L8 14.5l-1.2-1.6-2 .4-.6-1.9-1.9-.6.4-2L1.5 8l1.6-1.2-.4-2 1.9-.6.6-1.9 2 .4zM10.4 8a2.4 2.4 0 1 0-4.8 0 2.4 2.4 0 1 0 4.8 0z" fill="currentColor" fill-rule="evenodd"/>"#;
    COMMAND "rycast-settings-command" r#"<path d="M6 6V4.5A1.5 1.5 0 1 0 4.5 6H11.5A1.5 1.5 0 1 0 10 4.5V11.5A1.5 1.5 0 1 0 11.5 10H4.5A1.5 1.5 0 1 0 6 11.5Z" stroke="currentColor" stroke-width="1.4" fill="none" stroke-linejoin="round"/>"#;
    ALIAS "rycast-settings-alias" r#"<path d="M2.5 12L5.5 4L8.5 12M3.6 9.3H7.4" stroke="currentColor" stroke-width="1.5" fill="none" stroke-linecap="round" stroke-linejoin="round"/><path d="M10 8H14M12.5 6.5L14 8L12.5 9.5" stroke="currentColor" stroke-width="1.4" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"#;
    APPEARANCE "rycast-settings-appearance" r#"<circle cx="8" cy="8" r="5.6" stroke="currentColor" stroke-width="1.5" fill="none"/><path d="M8 2.4a5.6 5.6 0 0 1 0 11.2z" fill="currentColor"/>"#;
    CLEAR "rycast-settings-clear" r#"<path d="M4 4L12 12M12 4L4 12" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>"#;
    PUZZLE "rycast-settings-puzzle" r#"<path d="M3 5h2.5a1.5 1.5 0 1 1 3 0H11v2.5a1.5 1.5 0 1 1 0 3V13H8.5a1.5 1.5 0 1 0-3 0H3v-2.5a1.5 1.5 0 1 0 0-3z" fill="currentColor"/>"#;
}
