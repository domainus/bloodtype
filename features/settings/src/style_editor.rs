//! Settings → Appearance's editor for everything a theme sets besides colours: its fonts, sizes,
//! corners, borders, shadows and pick ([`Knob`]), then each text style ([`TypeToken`]). Each
//! setting is a row whose control suits it: a slider for a number, a switch, a segmented choice,
//! or a field for a font's name; a text style opens its size, weight and font under its row. A
//! change draws at once, as a colour does, and Save writes it to the theme's file.

use rune::{El, Tx, col, row, spacer, text, text_input};
use rune_kit::{Kit, Slider};
use rycast_ui::style::{FontRole, Knob, Style, Type, TypeToken, Value};
use rycast_ui::{Palette, type_};

use crate::SettingsHost;
use crate::appearance::{PickEvent, Picker, step};
use crate::ui::{self, section, setting};

/// The settings in the editor's sections, in the order a person looks for them. A setting left
/// out of every section shows under "More".
const SECTIONS: &[(&str, &[Knob])] = &[
    ("Fonts", &[Knob::Font, Knob::MonoFont, Knob::DisplayFont]),
    ("Launcher", &[Knob::PanelRadius, Knob::BorderWidth, Knob::PanelShadow, Knob::ShadowOffset, Knob::Glow, Knob::SearchHeight, Knob::SearchRule, Knob::SearchIcon, Knob::ListInset]),
    ("Rows", &[Knob::RowHeight, Knob::RowRadius, Knob::RowRules, Knob::Icons, Knob::IconSize, Knob::IconRadius, Knob::Pick, Knob::PickWidth, Knob::Kinds, Knob::KindCase]),
    ("Headings", &[Knob::SectionHeight, Knob::HeadingCase, Knob::HeadingPrefix, Knob::HeadingSuffix, Knob::HeadingAccent]),
    ("Action Bar and Controls", &[Knob::BarHeight, Knob::BarInset, Knob::PillRadius, Knob::CardHeight, Knob::ControlRadius, Knob::ControlBorder]),
    ("Settings Window", &[Knob::CardRadius, Knob::CardFill, Knob::CardEdges, Knob::CardBorder, Knob::CardDashed, Knob::CardShadow, Knob::SidebarTiles, Knob::SidebarAccent, Knob::SwitchRadius, Knob::ButtonCase, Knob::ButtonShadow]),
];

/// A key as a row title: `panel_radius` → "Panel radius".
fn title(key: &str) -> String {
    let words = key.replace('_', " ");
    let mut c = words.chars();
    c.next().map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}

/// The style and type sections, after the colours.
pub fn sections<H: SettingsHost + 'static>(mut page: El, style: &Style, picker: &Picker, p: &Palette) -> El {
    for (name, knobs) in SECTIONS {
        let rows = knobs.iter().map(|&k| knob_row::<H>(k, style, picker, p)).collect();
        page = page.child(section(Some(name), rows, p));
    }
    let more: Vec<El> = Knob::ALL.iter().filter(|k| !SECTIONS.iter().any(|(_, ks)| ks.contains(k))).map(|&k| knob_row::<H>(k, style, picker, p)).collect();
    if !more.is_empty() {
        page = page.child(section(Some("More"), more, p));
    }
    let rows = TypeToken::ALL.iter().map(|&t| type_row::<H>(t, style.types.get(t), picker, p)).collect();
    page.child(section(Some("Type"), rows, p))
}

/// Shows `notice` in Settings when a change was refused.
fn report<H: SettingsHost>(s: &mut H, r: Result<(), String>) {
    if let Err(e) = r {
        s.settings_mut().notice = Some(e);
    }
}

/// One setting, with the control its value calls for.
fn knob_row<H: SettingsHost + 'static>(k: Knob, style: &Style, picker: &Picker, p: &Palette) -> El {
    let key = k.key();
    let control = match style.get(k) {
        Value::Number(n, (min, max, step)) => number::<H>(format!("knob-{key}"), n, (min, max, step), p, move |s: &mut H, v| {
            let r = s.set_theme_style(k, &Value::Number(v, (min, max, step)));
            report(s, r);
        }),
        Value::Flag(on) => ui::switch(format!("knob-{key}"), on, true, p).on_press(move |s: &mut H| {
            let r = s.set_theme_style(k, &Value::Flag(!on));
            report(s, r);
        }),
        Value::Choice(now, options) => {
            let mut seg = ui::segments(p);
            for &o in options {
                seg = seg.child(ui::segment(format!("knob-{key}-{o}"), &title(o), o == now, p).on_press(move |s: &mut H| {
                    let r = s.set_theme_style(k, &Value::Choice(o, options));
                    report(s, r);
                }));
            }
            seg
        }
        Value::Text(now) => {
            let shown = if now.is_empty() { "None".to_owned() } else { now.to_owned() };
            ui::push(format!("knob-{key}"), &shown, p).on_press(move |s: &mut H| step(&mut s.settings_mut().picker, PickEvent::ToggleText { knob: k, now }))
        }
    };
    let line = setting(&title(key), Some(k.doc()), control, p);
    match picker {
        Picker::Text { knob, edit } if *knob == k => col().w_full().child(line).child(text_field::<H>(k, edit, p)),
        _ => line,
    }
}

/// A number's slider and its value.
fn number<H: SettingsHost + 'static>(key: String, n: f32, (min, max, step): (f32, f32, f32), p: &Palette, set: impl Fn(&mut H, f32) + 'static) -> El {
    let kit = Kit::neutral(p.is_dark());
    let shown = if step < 1.0 { format!("{n:.1}") } else { format!("{n:.0}") };
    let slider = Slider::new(key, n).range(min..=max).step(step).label("Value").hide_label().value_text(shown.clone()).width(150.0).on_change(move |s: &mut H, v, _done| set(s, v)).build(&kit);
    row().gap(10.0).center_y().child(slider).child(text(shown).font(type_::mono_caption()).color(p.secondary_text).w(34.0))
}

/// The field under a text setting's row: ↵ sets what it holds.
fn text_field<H: SettingsHost + 'static>(k: Knob, edit: &rune::TextEdit, p: &Palette) -> El {
    let field = text_input(edit, type_::body().lh(18.0))
        .key(format!("knob-field-{}", k.key()))
        .label(title(k.key()))
        .single_line()
        .grow(1.0)
        .min_w(0.0)
        .color(p.text)
        .placeholder("Empty", p.tertiary_text)
        .on_edit(|s: &mut H| {
            let st = s.settings_mut();
            match &mut st.picker {
                Picker::Text { edit, .. } => &mut **edit,
                _ => &mut st.scratch,
            }
        })
        .on_submit(move |s: &mut H, _tx: &mut Tx| {
            let typed = match &s.settings().picker {
                Picker::Text { edit, .. } => edit.text.trim_end().to_owned(),
                _ => return,
            };
            let r = s.set_theme_style(k, &Value::Text(rycast_ui::style::Name::new(&typed).as_str()));
            report(s, r);
            step(&mut s.settings_mut().picker, PickEvent::Close);
        });
    let boxed = row().h(28.0).px(8.0).grow(1.0).radius(rycast_ui::widgets::rounder(28.0, 3.0)).center_y().fill(p.control).border(1.0, p.focus).child(field);
    let hint = text("↵ to set").font(type_::caption()).color(p.secondary_text);
    row().w_full().px(12.0).pb(12.0).gap(12.0).center_y().child(boxed).child(hint)
}

/// One text style: its name and what it's for, a sample in it, and its size, weight and font
/// under it when open.
fn type_row<H: SettingsHost + 'static>(t: TypeToken, ty: Type, picker: &Picker, p: &Palette) -> El {
    let summary = format!("{} · {} · {}{}", trim(ty.size), trim(ty.weight), ty.font.word(), if ty.italic { " · italic" } else { "" });
    let open = matches!(picker, Picker::Type { token } if *token == t);
    let sample = rycast_ui::style::with(|s| s.text(ty));
    let face = text("Aa").font(rune::tok::TextStyle { size: sample.size.min(22.0), ..sample }).color(p.text);
    let chip = ui::push(format!("type-{}", t.key()), &summary, p).on_press(move |s: &mut H| step(&mut s.settings_mut().picker, PickEvent::ToggleType(t)));
    let line = setting(&title(t.key()), Some(t.doc()), row().gap(12.0).center_y().child(face).child(chip), p);
    // Keyed so the line keeps its identity when the editor opens under it.
    let block = col().key(format!("type-row-{}", t.key())).w_full().child(line);
    if !open {
        return block;
    }
    let set = move |s: &mut H, f: &dyn Fn(Type) -> Type| {
        let now = s.theme_editing().map_or(ty, |ed| ed.style.types.get(t));
        let r = s.set_theme_type(t, f(now));
        report(s, r);
    };
    let mut fonts = ui::segments(p);
    for &f in FontRole::ALL {
        fonts = fonts.child(ui::segment(format!("type-{}-{}", t.key(), f.word()), &title(f.word()), f == ty.font, p).on_press(move |s: &mut H| set(s, &|x| Type { font: f, ..x })));
    }
    let italic = ui::switch(format!("type-{}-italic", t.key()), ty.italic, true, p).on_press(move |s: &mut H| set(s, &|x| Type { italic: !x.italic, ..x }));
    let k = t.key();
    let rows = [
        ("Size", number::<H>(format!("type-{k}-size"), ty.size, (8.0, 64.0, 0.5), p, move |s: &mut H, v| set(s, &|x| Type { size: v, ..x }))),
        ("Weight", number::<H>(format!("type-{k}-weight"), ty.weight, (100.0, 900.0, 50.0), p, move |s: &mut H, v| set(s, &|x| Type { weight: v, ..x }))),
        ("Font", fonts),
        ("Italic", italic),
        ("Tracking", number::<H>(format!("type-{k}-tracking"), ty.tracking, (-2.0, 6.0, 0.1), p, move |s: &mut H, v| set(s, &|x| Type { tracking: v, ..x }))),
        ("Line height", number::<H>(format!("type-{k}-lh"), ty.line_height, (0.0, 64.0, 1.0), p, move |s: &mut H, v| set(s, &|x| Type { line_height: v, ..x }))),
    ];
    let mut editor = col().key(format!("type-editor-{k}")).w_full().px(24.0).pb(12.0).gap(6.0);
    for (name, control) in rows {
        editor = editor.child(row().w_full().h(30.0).center_y().child(text(name).font(type_::body()).color(p.secondary_text)).child(spacer()).child(control));
    }
    block.child(editor.child(row().w_full().child(spacer()).child(done::<H>(format!("type-{k}-done"), p))))
}

fn done<H: SettingsHost + 'static>(key: String, p: &Palette) -> El {
    ui::push(key, "Done", p).on_press(|s: &mut H| step(&mut s.settings_mut().picker, PickEvent::Close))
}

/// A number as a person writes it: `14` rather than `14.0`.
fn trim(n: f32) -> String {
    if n.fract() == 0.0 { format!("{n:.0}") } else { format!("{n}") }
}

