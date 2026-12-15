//! Settings → Appearance: light or dark and each one's theme (the host's card), a preview of the
//! launcher in the theme showing, and an editor for every colour a theme file sets. A change draws
//! at once, in the preview, in Settings and in the launcher; Save (in the toolbar) keeps it,
//! Revert drops it. Changes are laid over the theme, as Quick AI's are (`rycast theme change`):
//! the rest of the theme stays as it is, and Reset brings the theme back as it comes.
//!
//! One colour at a time opens in a picker under its row ([`Picker`], [`step`]): a
//! saturation-brightness square, a hue strip and a hex field (Rune Kit's `ColorPicker`), and an
//! opacity slider, since theme colours carry alpha. Under the colours, the theme's style and type
//! ([`crate::style_editor`]): a font name or a text setting opens a field the same way, a text
//! style its size, weight and font.

use rune::{Color, El, TextEdit, Tx, col, el, row, spacer, text};
use rune_kit::{ColorPicker, Hsv, Kit, Slider};
use rycast_ui::widgets::{RowIcon, action_bar, button, keys, kind, magnifier, result_row, tag, ButtonStyle};
use rycast_ui::style::{Knob, TypeToken};
use rycast_ui::{Palette, Style, Token, metrics, type_};

use crate::SettingsHost;
use crate::ui::{self, caption, section, setting};

/// The theme the editor changes, as the host sees it.
pub struct Editing {
    pub name: String,
    pub status: Status,
    /// Its resolved colours, edits included.
    pub palette: Palette,
    /// Its resolved style and type, edits included.
    pub style: Style,
}

/// Where the theme being edited stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// As it comes: no changes.
    Original,
    /// With the user's saved changes (from here or Quick AI).
    Changed,
    /// Changed here and not saved yet.
    Unsaved,
}

/// The colour picker: shut, or open under one token's row.
#[derive(Clone, Debug, Default)]
pub enum Picker {
    #[default]
    Closed,
    /// Picking `token`'s colour. The picker works in HSV (so dragging through greys keeps the
    /// hue); `hex` is its hex field.
    Open { token: Token, hsv: Hsv, hex: Box<TextEdit> },
    /// Typing a text setting (a font's name, a heading's prefix); ↵ sets it.
    Text { knob: Knob, edit: Box<TextEdit> },
    /// Changing one text style's size, weight and font.
    Type { token: TypeToken },
}

#[derive(Clone, Copy, Debug)]
pub enum PickEvent {
    /// A token's swatch was pressed (`now` is its colour): open it, or shut it if it's open.
    Toggle { token: Token, now: Color },
    /// The picker moved to `hsv`.
    Moved(Hsv),
    /// A text setting's row was pressed (`now` is its text): open its field, or shut it.
    ToggleText { knob: Knob, now: &'static str },
    /// A text style's row was pressed: open its editor, or shut it.
    ToggleType(TypeToken),
    /// Saved, reverted or left: the colour under the picker may have changed.
    Close,
}

/// The picker's transition. Its only effect, setting a colour, is the caller's (it needs the
/// host), so nothing is returned.
pub fn step(p: &mut Picker, ev: PickEvent) {
    *p = match (std::mem::take(p), ev) {
        (Picker::Open { token, .. }, PickEvent::Toggle { token: t, .. }) if token == t => Picker::Closed,
        (Picker::Text { knob, .. }, PickEvent::ToggleText { knob: k, .. }) if knob == k => Picker::Closed,
        (Picker::Type { token }, PickEvent::ToggleType(t)) if token == t => Picker::Closed,
        (_, PickEvent::ToggleText { knob, now }) => Picker::Text { knob, edit: Box::new(TextEdit::new(now)) },
        (_, PickEvent::ToggleType(token)) => Picker::Type { token },
        (_, PickEvent::Toggle { token, now }) => {
            let hsv = Hsv::from_color(now);
            Picker::Open { token, hsv, hex: Box::new(TextEdit::new(hsv.hex())) }
        }
        (Picker::Open { token, mut hex, .. }, PickEvent::Moved(hsv)) => {
            ColorPicker::sync_hex(&mut hex, hsv);
            Picker::Open { token, hsv, hex }
        }
        (open @ (Picker::Text { .. } | Picker::Type { .. }), PickEvent::Moved(_)) => open,
        (Picker::Closed, PickEvent::Moved(_)) | (_, PickEvent::Close) => Picker::Closed,
    };
}

/// The tokens in the editor's sections, in the order a person looks for them.
const SECTIONS: &[(&str, &[Token])] = &[
    ("Surfaces", &[Token::Background, Token::Raised, Token::Border, Token::Separator, Token::Shadow, Token::Dim]),
    ("Text", &[Token::Text, Token::SecondaryText, Token::TertiaryText]),
    ("Selection and Controls", &[Token::Selection, Token::SelectionText, Token::Control, Token::Accent, Token::Focus, Token::Danger]),
    ("Plugin Colors", &[Token::Red, Token::Orange, Token::Yellow, Token::Green, Token::Blue, Token::Purple, Token::Magenta]),
];

/// A token's name as a row title: `secondary_text` → "Secondary text".
fn title(t: Token) -> String {
    let words = t.key().replace('_', " ");
    let mut c = words.chars();
    c.next().map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}

/// The page under the preview: the host's card, then the editor.
pub fn page<H: SettingsHost + 'static>(s: &H, p: &Palette, mut page: El) -> El {
    page = page.child(s.appearance_card(p));
    let Some(ed) = s.theme_editing() else { return page };
    let n = &ed.name;
    let about = match ed.status {
        Status::Original => format!("{n} as it comes. Your changes show at once and stay on top of {n}; Reset brings back the original."),
        Status::Changed => format!("{n} with your changes. Everything you haven't changed is still {n}; Reset to {n} brings back the original."),
        Status::Unsaved => format!("Unsaved changes to {n}: Save keeps them, Revert drops them."),
    };
    page = page.child(caption(&about, p));
    let picker = &s.settings().picker;
    for (name, tokens) in SECTIONS {
        let rows = tokens.iter().map(|&t| token_row::<H>(t, &ed.palette, picker, p)).collect();
        page = page.child(section(Some(name), rows, p));
    }
    crate::style_editor::sections::<H>(page, &ed.style, picker, p)
}

/// One colour: its name and what it colours, its code, and its swatch; the picker under it
/// when open.
fn token_row<H: SettingsHost + 'static>(t: Token, theme: &Palette, picker: &Picker, p: &Palette) -> El {
    let c = theme.get(t);
    let open = matches!(picker, Picker::Open { token, .. } if *token == t);
    let code = text(c.hex()).font(type_::mono_caption().family(rune::tok::Family::Mono)).color(p.secondary_text);
    let chip = swatch(c, open, p).key(format!("color-{}", t.key())).on_press(move |s: &mut H| {
        let now = s.theme_editing().map_or(c, |ed| ed.palette.get(t));
        crate::appearance::step(&mut s.settings_mut().picker, PickEvent::Toggle { token: t, now });
    });
    let line = setting(&title(t), Some(t.doc()), row().gap(10.0).center_y().child(code).child(chip), p);
    match picker {
        Picker::Open { token, hsv, hex } if *token == t => col().w_full().child(line).child(editor::<H>(t, *hsv, hex, c.a, p)),
        _ => line,
    }
}

/// A colour's swatch: the colour over a checkerboard (so its opacity shows), ringed when its
/// picker is open.
fn swatch(c: Color, open: bool, p: &Palette) -> El {
    let checks = |dark: bool| if dark { Color::WHITE.brightness(0.6) } else { Color::WHITE };
    let board = row()
        .size(36.0, 22.0)
        .radius(6.0)
        .clip_rounded(6.0)
        .child(col().grow(1.0).h_full().child(el().w_full().grow(1.0).fill(checks(false))).child(el().w_full().grow(1.0).fill(checks(true))))
        .child(col().grow(1.0).h_full().child(el().w_full().grow(1.0).fill(checks(true))).child(el().w_full().grow(1.0).fill(checks(false))))
        .child(col().grow(1.0).h_full().child(el().w_full().grow(1.0).fill(checks(false))).child(el().w_full().grow(1.0).fill(checks(true))));
    let face = el().size(36.0, 22.0).radius(6.0).fill(c).border(1.0, p.separator.alpha((p.separator.a * 2.0).min(1.0)));
    let ring = if open { ui::accent_fill(p) } else { Color::TRANSPARENT };
    col().padding(2.0).radius(8.0).border(2.0, ring).child(board.child(face.pin(Some(0.0), Some(0.0), None, None)))
}

/// The open picker: square, hue strip and hex field, then opacity.
fn editor<H: SettingsHost + 'static>(t: Token, hsv: Hsv, hex: &TextEdit, alpha: f32, p: &Palette) -> El {
    let kit = Kit::neutral(p.is_dark());
    let set = move |s: &mut H, hsv: Hsv| {
        crate::appearance::step(&mut s.settings_mut().picker, PickEvent::Moved(hsv));
        let a = s.theme_editing().map_or(1.0, |ed| ed.palette.get(t).a);
        let notice = s.set_theme_color(t, Color { a, ..hsv.to_color() }).err();
        if notice.is_some() {
            s.settings_mut().notice = notice;
        }
    };
    let pick = ColorPicker::new(hsv)
        .label(title(t))
        .size(260.0, 140.0)
        .on_change(move |s: &mut H, hsv, _tx: &mut Tx| set(s, hsv))
        .hex_field(hex, |s: &mut H| {
            let st = s.settings_mut();
            match &mut st.picker {
                Picker::Open { hex, .. } => &mut **hex,
                Picker::Closed | Picker::Text { .. } | Picker::Type { .. } => &mut st.scratch,
            }
        })
        .build(&kit);
    let opacity = Slider::new(format!("opacity-{}", t.key()), alpha)
        .range(0.0..=1.0)
        .step(0.01)
        .label("Opacity")
        .hide_label()
        .value_text(format!("{:.0}%", alpha * 100.0))
        .width(200.0)
        .on_change(move |s: &mut H, a, _done| {
            let Some(ed) = s.theme_editing() else { return };
            let c = ed.palette.get(t);
            let notice = s.set_theme_color(t, Color { a, ..c }).err();
            if notice.is_some() {
                s.settings_mut().notice = notice;
            }
        })
        .build(&kit);
    let side = col()
        .w(200.0)
        .items_start()
        .gap(6.0)
        .child(text("Opacity").font(type_::body()).color(p.text))
        .child(opacity)
        .child(text(format!("{:.0}%", alpha * 100.0)).font(type_::caption()).color(p.secondary_text))
        .child(spacer())
        .child(ui::push(format!("close-{}", t.key()), "Done", p).on_press(|s: &mut H| crate::appearance::step(&mut s.settings_mut().picker, PickEvent::Close)));
    row().key(format!("picker-{}", t.key())).w_full().px(12.0).pb(12.0).gap(24.0).child(pick).child(side)
}

/// The preview: the launcher drawn in the theme showing (search field, a picked row and a plain
/// one, the action bar), and a strip of the colours it doesn't show (a primary
/// button, a focused field, an error, plugin colours).
pub fn preview(p: &Palette) -> El {
    let search = row()
        .h(metrics::search_height())
        .px(18.0)
        .gap(12.0)
        .center_y()
        .child(magnifier(p))
        .child(text("Search for apps and commands…").font(type_::search()).color(p.tertiary_text).truncate().grow(1.0).min_w(0.0))
        .child(row().gap(8.0).center_y().child(text("Quick AI").font(type_::body()).color(p.tertiary_text)).child(keys("⇥", p)));
    let rows = col()
        .w_full()
        .px(metrics::list_inset())
        .py(6.0)
        .child(result_row("preview-1", RowIcon::Symbol("settings"), "Open Settings", "Rycast", Some("set"), true, p).child(kind("Command", p)))
        .child(result_row("preview-2", RowIcon::Symbol("camera"), "Open Camera", "Camera", None, false, p).child(tag("New", Some(p.green), false, p)).child(kind("Command", p)));
    let foot = row()
        .w_full()
        .h(metrics::foot_height())
        .px(metrics::bar_inset())
        .center_y()
        .child(row().size(metrics::bar_height(), metrics::bar_height()).center().child(rycast_ui::widgets::mark(20.0)))
        .child(spacer())
        .child(action_bar(&[("Open Command", "↵"), ("Actions", "⌘K")], p));
    let panel = rycast_ui::widgets::panel_surface(col().key("theme-preview").w_full(), p)
        .shadow(6.0, 24.0, p.shadow.alpha(p.shadow.a * 0.6))
        .child(search)
        .child(el().h(1.0).w_full().fill(p.separator))
        .child(rows)
        .child(foot);
    let field = row()
        .h(26.0)
        .w(150.0)
        .px(8.0)
        .radius(6.0)
        .center_y()
        .fill(p.control)
        .border(2.0, p.focus)
        .child(text("Focused field").font(type_::body()).color(p.text));
    let mut hues = row().gap(4.0).center_y();
    for c in [p.red, p.orange, p.yellow, p.green, p.blue, p.purple, p.magenta] {
        hues = hues.child(el().size(12.0, 12.0).radius(6.0).fill(c));
    }
    // Wraps: at Settings' narrowest the hues ran off the right edge.
    let strip = row()
        .w_full()
        .px(4.0)
        .gap(14.0)
        .flex_wrap()
        .center_y()
        .child(button("preview-primary", "Primary", ButtonStyle::Primary, p).h(26.0))
        .child(field)
        .child(text("Something went wrong").font(type_::body()).color(p.danger))
        .child(spacer())
        .child(hues);
    col().w_full().gap(10.0).child(panel).child(strip)
}

/// Save and Revert, or Reset once changes are kept, for the toolbar's right end while
/// Appearance shows.
pub fn toolbar_buttons<H: SettingsHost + 'static>(s: &H, p: &Palette) -> El {
    let Some(ed) = s.theme_editing() else { return row() };
    let revert = ui::push("theme-revert", "Revert", p);
    let save = button("theme-save", "Save", ButtonStyle::Primary, p).h(26.0);
    match ed.status {
        Status::Original => return row().gap(8.0).center_y().child(revert.opacity(0.45)).child(save.opacity(0.45)),
        Status::Changed => {
            let reset = ui::push("theme-reset", &format!("Reset to {}", ed.name), p).on_press(|s: &mut H| {
                s.reset_theme();
                let st = s.settings_mut();
                step(&mut st.picker, PickEvent::Close);
                st.notice = None;
            });
            return row().gap(8.0).center_y().child(reset);
        }
        Status::Unsaved => {}
    }
    let revert = revert.on_press(|s: &mut H| {
        s.revert_theme();
        let st = s.settings_mut();
        step(&mut st.picker, PickEvent::Close);
        st.notice = None;
    });
    let save = save.on_press(|s: &mut H| {
        s.save_theme();
        s.settings_mut().notice = None;
    });
    row().gap(8.0).center_y().child(text("Unsaved changes").font(type_::caption()).color(p.secondary_text)).child(revert).child(save)
}

