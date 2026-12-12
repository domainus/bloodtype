//! SCRATCH: experimental whole-app looks, picked at launch by `RYCAST_LOOK` (unset: Iris, the
//! default). Each look sets type, geometry, decoration and its own palette. Screenshots only.

use std::sync::OnceLock;

use rune::Color;
use rune::tok::{Family, TextStyle};

use crate::{Appearance, Palette};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Iris,
    Brutal,
    Minimal,
    Luxe,
    Cyber,
    Terminal,
    Candy,
    Editorial,
}

/// How the picked row is marked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pick {
    Fill,
    /// Fill and a hard border of this width in the text colour.
    Boxed(f32),
    /// A bar of the accent at the row's start over a faint wash.
    Bar(f32),
    /// The selection's fill with a glow of the accent.
    Glow,
    /// A white raised pill with a soft shadow.
    Pillow,
}

/// What leads the search field.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lead {
    Magnifier,
    Text(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Case {
    As,
    Upper,
    Lower,
}

impl Case {
    pub fn apply(self, s: &str) -> String {
        match self {
            Case::As => s.to_owned(),
            Case::Upper => s.to_uppercase(),
            Case::Lower => s.to_lowercase(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Knobs {
    pub look: Look,
    pub sans: &'static str,
    pub mono: &'static str,
    // Type.
    pub search: TextStyle,
    pub row: TextStyle,
    pub row_detail: TextStyle,
    pub heading: TextStyle,
    pub hero: TextStyle,
    pub cap: TextStyle,
    pub bar: TextStyle,
    pub body: TextStyle,
    pub label: TextStyle,
    pub title: TextStyle,
    pub kind: TextStyle,
    pub toolbar_title: TextStyle,
    pub section: TextStyle,
    pub caption: TextStyle,
    pub heading_case: Case,
    pub heading_wrap: (&'static str, &'static str),
    pub kind_case: Case,
    // Geometry.
    pub panel: (f32, f32),
    pub panel_open_h: f32,
    pub panel_r: f32,
    pub search_h: f32,
    pub row_h: f32,
    pub row_r: f32,
    pub section_h: f32,
    pub list_inset: f32,
    pub icon: f32,
    pub icon_r: f32,
    pub bar_h: f32,
    pub bar_inset: f32,
    pub card_h: f32,
    pub card_r: f32,
    pub ctl_r: f32,
    pub pill_r: f32,
    // Decoration.
    pub border_w: f32,
    /// A hard shadow's offset (no blur) in `shadow`.
    pub hard_shadow: f32,
    /// A coloured glow of the accent around the panel.
    pub glow: bool,
    pub pick: Pick,
    pub lead: Lead,
    pub icons: bool,
    pub kinds: bool,
    /// A two-stop gradient over the panel's surface (top, bottom).
    pub gradient: Option<(&'static str, &'static str)>,
    /// Hairlines between rows.
    pub row_rules: bool,
}

const fn t(size: f32, weight: f32) -> TextStyle {
    TextStyle::new(size, weight)
}

const fn named(s: TextStyle, family: &'static str) -> TextStyle {
    s.family(Family::Named(family))
}

const IRIS: Knobs = Knobs {
    look: Look::Iris,
    sans: "Inter",
    mono: "ui-monospace",
    search: t(19.0, 400.0).lh(26.0),
    row: t(14.0, 400.0),
    row_detail: t(14.0, 400.0),
    heading: t(12.5, 450.0),
    hero: t(28.0, 500.0),
    cap: t(12.0, 450.0),
    bar: t(12.5, 450.0),
    body: t(13.0, 400.0),
    label: t(12.0, 500.0),
    title: t(13.0, 600.0),
    kind: t(14.0, 400.0),
    toolbar_title: t(15.0, 650.0),
    section: t(13.0, 600.0),
    caption: t(11.5, 400.0),
    heading_case: Case::As,
    heading_wrap: ("", ""),
    kind_case: Case::As,
    panel: (750.0, 64.0),
    panel_open_h: 475.0,
    panel_r: 16.0,
    search_h: 58.0,
    row_h: 38.0,
    row_r: 8.0,
    section_h: 28.0,
    list_inset: 8.0,
    icon: 22.0,
    icon_r: 5.0,
    bar_h: 34.0,
    bar_inset: 10.0,
    card_h: 124.0,
    card_r: 10.0,
    ctl_r: 5.0,
    pill_r: 17.0,
    border_w: 1.0,
    hard_shadow: 0.0,
    glow: false,
    pick: Pick::Fill,
    lead: Lead::Magnifier,
    icons: true,
    kinds: true,
    gradient: None,
    row_rules: false,
};

/// Concrete, black ink, square everything, a hard offset shadow, mono shouting.
const BRUTAL: Knobs = Knobs {
    look: Look::Brutal,
    sans: "Space Grotesk",
    mono: "Space Mono",
    search: named(t(28.0, 400.0).lh(34.0), "Archivo Black"),
    row: t(16.0, 700.0),
    row_detail: t(14.0, 400.0).mono(),
    heading: t(12.0, 700.0).mono().tracking(1.5),
    hero: named(t(34.0, 400.0), "Archivo Black"),
    cap: t(11.0, 700.0).mono(),
    bar: t(12.0, 700.0).mono(),
    body: t(13.5, 500.0),
    label: t(12.0, 700.0),
    title: t(14.0, 700.0),
    kind: t(11.0, 700.0).mono().tracking(1.0),
    toolbar_title: named(t(22.0, 400.0), "Archivo Black"),
    section: t(12.0, 700.0).mono().tracking(1.5),
    caption: t(11.5, 400.0).mono(),
    heading_case: Case::Upper,
    heading_wrap: ("■ ", ""),
    kind_case: Case::Upper,
    panel: (750.0, 80.0),
    panel_open_h: 490.0,
    panel_r: 0.0,
    search_h: 78.0,
    row_h: 44.0,
    row_r: 0.0,
    section_h: 34.0,
    list_inset: 10.0,
    icon: 26.0,
    icon_r: 0.0,
    bar_h: 36.0,
    bar_inset: 12.0,
    card_h: 130.0,
    card_r: 0.0,
    ctl_r: 0.0,
    pill_r: 0.0,
    border_w: 3.0,
    hard_shadow: 10.0,
    glow: false,
    pick: Pick::Boxed(3.0),
    lead: Lead::Text("→"),
    icons: true,
    kinds: true,
    gradient: None,
    row_rules: false,
};

/// Paper white, nothing but type and space: no tiles, no kinds, one thin bar for the pick.
const MINIMAL: Knobs = Knobs {
    look: Look::Minimal,
    sans: "Inter",
    mono: "JetBrains Mono",
    search: t(26.0, 300.0).lh(34.0).tracking(-0.6),
    row: t(15.0, 400.0),
    row_detail: t(15.0, 300.0),
    heading: t(10.5, 500.0).tracking(2.4),
    hero: t(40.0, 200.0),
    cap: t(11.0, 400.0),
    bar: t(12.0, 400.0),
    body: t(13.0, 400.0),
    label: t(12.0, 400.0),
    title: t(14.0, 500.0),
    kind: t(12.0, 300.0),
    toolbar_title: t(24.0, 300.0).tracking(-0.5),
    section: t(10.5, 500.0).tracking(2.4),
    caption: t(11.5, 300.0),
    heading_case: Case::Upper,
    heading_wrap: ("", ""),
    kind_case: Case::Lower,
    panel: (720.0, 88.0),
    panel_open_h: 500.0,
    panel_r: 28.0,
    search_h: 92.0,
    row_h: 42.0,
    row_r: 0.0,
    section_h: 44.0,
    list_inset: 36.0,
    icon: 0.0,
    icon_r: 0.0,
    bar_h: 30.0,
    bar_inset: 22.0,
    card_h: 140.0,
    card_r: 0.0,
    ctl_r: 3.0,
    pill_r: 15.0,
    border_w: 0.0,
    hard_shadow: 0.0,
    glow: false,
    pick: Pick::Bar(2.0),
    lead: Lead::Text(""),
    icons: false,
    kinds: false,
    gradient: None,
    row_rules: false,
};

/// Black lacquer and gold leaf, serif display type, letter-spaced small caps, a gold hairline.
const LUXE: Knobs = Knobs {
    look: Look::Luxe,
    sans: "Inter",
    mono: "JetBrains Mono",
    search: named(t(26.0, 400.0).lh(34.0), "Playfair Display").italic(),
    row: named(t(17.0, 400.0), "Playfair Display"),
    row_detail: t(12.5, 300.0).tracking(0.4),
    heading: t(10.5, 500.0).tracking(3.2),
    hero: named(t(38.0, 400.0), "Playfair Display"),
    cap: t(10.5, 500.0).tracking(1.0),
    bar: t(11.0, 500.0).tracking(1.6),
    body: t(13.0, 300.0),
    label: t(11.5, 400.0).tracking(0.6),
    title: named(t(16.0, 500.0), "Playfair Display"),
    kind: t(10.0, 500.0).tracking(2.4),
    toolbar_title: named(t(24.0, 400.0), "Playfair Display").italic(),
    section: named(t(17.0, 500.0), "Playfair Display"),
    caption: t(11.5, 300.0).tracking(0.3),
    heading_case: Case::Upper,
    heading_wrap: ("— ", " —"),
    kind_case: Case::Upper,
    panel: (760.0, 84.0),
    panel_open_h: 500.0,
    panel_r: 6.0,
    search_h: 84.0,
    row_h: 48.0,
    row_r: 2.0,
    section_h: 40.0,
    list_inset: 18.0,
    icon: 24.0,
    icon_r: 12.0,
    bar_h: 34.0,
    bar_inset: 14.0,
    card_h: 140.0,
    card_r: 4.0,
    ctl_r: 2.0,
    pill_r: 2.0,
    border_w: 1.0,
    hard_shadow: 0.0,
    glow: false,
    pick: Pick::Boxed(1.0),
    lead: Lead::Text("✦"),
    icons: true,
    kinds: true,
    gradient: Some(("#141b17", "#070a09")),
    row_rules: true,
};

/// Neon on black: a cyan frame, a magenta ghost knocked off it, glowing picks, slashes.
const CYBER: Knobs = Knobs {
    look: Look::Cyber,
    sans: "Space Grotesk",
    mono: "JetBrains Mono",
    search: t(24.0, 500.0).lh(30.0).tracking(0.5),
    row: t(15.0, 500.0),
    row_detail: t(12.0, 400.0).mono(),
    heading: t(11.0, 700.0).mono().tracking(2.0),
    hero: t(34.0, 700.0),
    cap: t(11.0, 600.0).mono(),
    bar: t(11.5, 600.0).mono().tracking(0.8),
    body: t(13.0, 400.0),
    label: t(12.0, 600.0),
    title: t(14.0, 700.0),
    kind: t(10.5, 700.0).mono().tracking(1.6),
    toolbar_title: t(20.0, 700.0).tracking(3.0),
    section: t(11.0, 700.0).mono().tracking(2.0),
    caption: t(11.0, 400.0).mono(),
    heading_case: Case::Upper,
    heading_wrap: ("// ", ""),
    kind_case: Case::Upper,
    panel: (750.0, 70.0),
    panel_open_h: 480.0,
    panel_r: 0.0,
    search_h: 68.0,
    row_h: 40.0,
    row_r: 0.0,
    section_h: 32.0,
    list_inset: 12.0,
    icon: 22.0,
    icon_r: 0.0,
    bar_h: 32.0,
    bar_inset: 12.0,
    card_h: 124.0,
    card_r: 0.0,
    ctl_r: 0.0,
    pill_r: 0.0,
    border_w: 1.5,
    hard_shadow: 7.0,
    glow: true,
    pick: Pick::Glow,
    lead: Lead::Text("▲"),
    icons: true,
    kinds: true,
    gradient: Some(("#120a1c", "#04040a")),
    row_rules: false,
};

/// A phosphor terminal: all mono, a shell prompt, inverted picks, dense rows.
const TERMINAL: Knobs = Knobs {
    look: Look::Terminal,
    sans: "JetBrains Mono",
    mono: "JetBrains Mono",
    search: t(17.0, 400.0).lh(24.0),
    row: t(13.5, 400.0),
    row_detail: t(13.5, 300.0),
    heading: t(12.0, 700.0),
    hero: t(26.0, 700.0),
    cap: t(11.0, 400.0),
    bar: t(12.0, 400.0),
    body: t(12.5, 400.0),
    label: t(12.0, 400.0),
    title: t(13.0, 700.0),
    kind: t(12.0, 300.0),
    toolbar_title: t(15.0, 700.0),
    section: t(12.0, 700.0),
    caption: t(11.0, 300.0),
    heading_case: Case::Lower,
    heading_wrap: ("## ", ""),
    kind_case: Case::Lower,
    panel: (760.0, 56.0),
    panel_open_h: 470.0,
    panel_r: 2.0,
    search_h: 52.0,
    row_h: 28.0,
    row_r: 0.0,
    section_h: 30.0,
    list_inset: 10.0,
    icon: 14.0,
    icon_r: 0.0,
    bar_h: 26.0,
    bar_inset: 8.0,
    card_h: 110.0,
    card_r: 0.0,
    ctl_r: 0.0,
    pill_r: 0.0,
    border_w: 1.0,
    hard_shadow: 0.0,
    glow: false,
    pick: Pick::Fill,
    lead: Lead::Text("rycast:~$"),
    icons: false,
    kinds: true,
    gradient: None,
    row_rules: false,
};

/// Soft clay: a pastel gradient, huge radii, pills everywhere, a raised white pick.
const CANDY: Knobs = Knobs {
    look: Look::Candy,
    sans: "Space Grotesk",
    mono: "Space Mono",
    search: t(24.0, 700.0).lh(30.0),
    row: t(16.0, 600.0),
    row_detail: t(14.0, 400.0),
    heading: t(13.0, 700.0),
    hero: t(36.0, 700.0),
    cap: t(12.0, 700.0),
    bar: t(13.0, 700.0),
    body: t(13.5, 500.0),
    label: t(12.5, 600.0),
    title: t(14.5, 700.0),
    kind: t(12.0, 700.0),
    toolbar_title: t(22.0, 700.0),
    section: t(14.0, 700.0),
    caption: t(12.0, 400.0),
    heading_case: Case::As,
    heading_wrap: ("", ""),
    kind_case: Case::Lower,
    panel: (760.0, 84.0),
    panel_open_h: 500.0,
    panel_r: 36.0,
    search_h: 80.0,
    row_h: 50.0,
    row_r: 25.0,
    section_h: 36.0,
    list_inset: 16.0,
    icon: 32.0,
    icon_r: 16.0,
    bar_h: 40.0,
    bar_inset: 14.0,
    card_h: 140.0,
    card_r: 26.0,
    ctl_r: 12.0,
    pill_r: 20.0,
    border_w: 0.0,
    hard_shadow: 0.0,
    glow: false,
    pick: Pick::Pillow,
    lead: Lead::Text("✿"),
    icons: true,
    kinds: true,
    gradient: Some(("#ffe3f1", "#dcd6ff")),
    row_rules: false,
};

/// A broadsheet: cream newsprint, a giant serif, black rules between rows, a rule for the pick.
const EDITORIAL: Knobs = Knobs {
    look: Look::Editorial,
    sans: "Inter",
    mono: "JetBrains Mono",
    search: named(t(36.0, 400.0).lh(42.0), "Instrument Serif"),
    row: named(t(21.0, 400.0).lh(24.0), "Instrument Serif"),
    row_detail: named(t(16.0, 400.0), "Instrument Serif").italic(),
    heading: t(10.0, 700.0).tracking(2.6),
    hero: named(t(46.0, 400.0), "Instrument Serif"),
    cap: t(10.5, 600.0),
    bar: t(11.0, 600.0).tracking(1.2),
    body: t(13.0, 400.0),
    label: t(11.5, 500.0),
    title: named(t(18.0, 400.0), "Instrument Serif"),
    kind: t(9.5, 700.0).tracking(2.0),
    toolbar_title: named(t(34.0, 400.0), "Instrument Serif"),
    section: t(10.0, 700.0).tracking(2.6),
    caption: t(11.5, 400.0),
    heading_case: Case::Upper,
    heading_wrap: ("", ""),
    kind_case: Case::Upper,
    panel: (760.0, 96.0),
    panel_open_h: 510.0,
    panel_r: 0.0,
    search_h: 94.0,
    row_h: 44.0,
    row_r: 0.0,
    section_h: 40.0,
    list_inset: 28.0,
    icon: 0.0,
    icon_r: 0.0,
    bar_h: 30.0,
    bar_inset: 18.0,
    card_h: 150.0,
    card_r: 0.0,
    ctl_r: 0.0,
    pill_r: 0.0,
    border_w: 1.0,
    hard_shadow: 0.0,
    glow: false,
    pick: Pick::Bar(4.0),
    lead: Lead::Text("№"),
    icons: false,
    kinds: true,
    gradient: None,
    row_rules: true,
};

pub fn look() -> Look {
    k().look
}

/// The look's knobs.
pub fn k() -> &'static Knobs {
    static K: OnceLock<Knobs> = OnceLock::new();
    K.get_or_init(|| match std::env::var("RYCAST_LOOK").unwrap_or_default().as_str() {
        "brutal" => BRUTAL,
        "minimal" => MINIMAL,
        "luxe" => LUXE,
        "cyber" => CYBER,
        "terminal" => TERMINAL,
        "candy" => CANDY,
        "editorial" => EDITORIAL,
        _ => IRIS,
    })
}

fn c(s: &str) -> Color {
    rune::color::hex(s).unwrap_or(Color::TRANSPARENT)
}

/// The look's own palette (None for Iris: the theme decides).
pub fn palette() -> Option<Palette> {
    #[allow(clippy::type_complexity)]
    let (appearance, [background, border, shadow, raised, dim, text, secondary_text, tertiary_text, separator, selection, selection_text, control, accent, focus, danger]): (Appearance, [&str; 15]) = match look() {
        Look::Iris => return None,
        Look::Brutal => (Appearance::Light, ["#f1eee4", "#000000", "#000000", "#ffffff", "#00000040", "#000000", "#3a3a3a", "#8a8678", "#000000", "#ffe500", "#000000", "#e4dfcf", "#ff3d00", "#000000", "#ff2a00"]),
        Look::Minimal => (Appearance::Light, ["#ffffff", "#00000010", "#0000001c", "#ffffff", "#00000020", "#111111", "#9a9a9a", "#c4c4c4", "#0000000d", "#00000008", "#000000", "#0000000a", "#111111", "#00000040", "#d70015"]),
        Look::Luxe => (Appearance::Dark, ["#0b0f0d", "#c9a96e80", "#000000c0", "#121815", "#00000080", "#f3ead8", "#b59c6e", "#6f6553", "#c9a96e33", "#c9a96e1f", "#f6e7c4", "#c9a96e1a", "#d4b47a", "#d4b47a", "#e0695a"]),
        Look::Cyber => (Appearance::Dark, ["#06050b", "#00f0ff", "#ff2bd6", "#0d0a18", "#000000a0", "#eafcff", "#7fd8e6", "#5a5f86", "#00f0ff30", "#ff2bd6", "#05030a", "#00f0ff1c", "#00f0ff", "#ff2bd6", "#ff3864"]),
        Look::Terminal => (Appearance::Dark, ["#050a06", "#33ff6680", "#000000", "#08120a", "#000000a0", "#7dffa0", "#3fbf63", "#2a7a40", "#33ff6630", "#33ff66", "#031006", "#33ff661c", "#33ff66", "#33ff66", "#ff5555"]),
        Look::Candy => (Appearance::Light, ["#ffeef7", "#ffffff00", "#7a5cff40", "#ffffff", "#5b3fb030", "#2b1a4f", "#7a6a9c", "#b0a3cc", "#5b3fb014", "#ffffff", "#2b1a4f", "#ffffffa0", "#7a5cff", "#7a5cff", "#ff4f7b"]),
        Look::Editorial => (Appearance::Light, ["#f4efe4", "#111111", "#00000030", "#fbf8f1", "#00000030", "#111111", "#5c564b", "#9b9384", "#11111140", "#e9e1cf", "#111111", "#1111110f", "#b3261e", "#111111", "#b3261e"]),
    };
    let base = Palette::base(appearance);
    Some(Palette {
        background: c(background),
        border: c(border),
        shadow: c(shadow),
        raised: c(raised),
        dim: c(dim),
        text: c(text),
        secondary_text: c(secondary_text),
        tertiary_text: c(tertiary_text),
        separator: c(separator),
        selection: c(selection),
        selection_text: c(selection_text),
        control: c(control),
        accent: c(accent),
        focus: c(focus),
        danger: c(danger),
        ..base
    })
}

/// A heading's words as the look writes them.
pub fn heading_text(label: &str) -> String {
    let k = k();
    format!("{}{}{}", k.heading_wrap.0, k.heading_case.apply(label), k.heading_wrap.1)
}

/// A kind label as the look writes it.
pub fn kind_text(label: &str) -> String {
    let k = k();
    match (k.look, label) {
        (Look::Terminal, "Command") => "cmd".into(),
        (Look::Terminal, "Application") => "app".into(),
        _ => k.kind_case.apply(label),
    }
}

/// The panel's frame: radius, fill, border, shadows and gradient. `el` is the panel.
pub fn frame(el: rune::El, p: &Palette) -> rune::El {
    let k = k();
    let mut el = el.radius(k.panel_r).clip_rounded(k.panel_r).fill(p.background);
    if let Some((top, bottom)) = k.gradient {
        el = el.gradient(c(top), c(bottom));
    }
    if k.border_w > 0.0 {
        el = el.border(k.border_w, p.border);
    }
    el
}

/// Room around the panel for its hard shadow or glow, and the shadow itself laid under it.
pub fn backing(panel: rune::El, p: &Palette) -> rune::El {
    let k = k();
    let outer = rune::col().w_full().h_full().fill(Color::TRANSPARENT);
    if k.hard_shadow > 0.0 {
        let o = k.hard_shadow;
        let ghost = rune::el().pin(Some(o), Some(o), Some(0.0), Some(0.0)).radius(k.panel_r).fill(p.shadow);
        let ghost = if k.glow { ghost.box_shadow(rune::Shadow { x: 0.0, y: 0.0, blur: 18.0, spread: 0.0, color: p.shadow.alpha(0.5), inset: false }) } else { ghost };
        return outer.pr(o).pb(o).child(ghost).child(panel);
    }
    match k.look {
        Look::Candy => outer.padding(10.0).child(panel.box_shadow(rune::Shadow { x: 0.0, y: 8.0, blur: 24.0, spread: 0.0, color: p.shadow, inset: false })),
        _ => outer.child(panel),
    }
}
