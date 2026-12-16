//! Draws a parsed outline with the theme's palette, type and corners: frames like the launcher's
//! cards, items with a status dot, facts ruled like a detail view's metadata, chat lines as
//! Quick AI's bubbles, and Settings-style toggles and buttons. Nothing in it is pressable: it is a
//! picture of a UI, not one.

use rune::{Color, El, col, el, row, spacer, text};

use super::{Part, Tone};
use crate::widgets::{ButtonStyle, button, card, chip, outlined, rounder};
use crate::{Palette, type_};

/// The outline, drawn: its top-level parts stacked.
pub fn view(parts: &[Part], p: &Palette) -> El {
    let mut out = col().w_full().min_w(0.0).gap(10.0).py(4.0);
    for (i, part) in parts.iter().enumerate() {
        out = out.child(draw(part, &format!("ui{i}"), p));
    }
    out
}

fn tone_color(t: Option<Tone>, p: &Palette) -> Color {
    match t {
        Some(Tone::Done) => p.green,
        Some(Tone::Risk) => p.danger,
        Some(Tone::Proposal) => p.orange,
        Some(Tone::Working) => p.blue,
        Some(Tone::Accent) => p.accent,
        None => p.tertiary_text,
    }
}

fn kids(parts: &[Part], key: &str, mut into: El, p: &Palette) -> El {
    for (i, k) in parts.iter().enumerate() {
        into = into.child(draw(k, &format!("{key}.{i}"), p));
    }
    into
}

fn words(s: &str, p: &Palette) -> El {
    text(s).font(type_::body()).color(p.text).w_full().wrap()
}

fn quiet(s: &str, p: &Palette) -> El {
    text(s).font(type_::caption()).color(p.secondary_text)
}

fn dot(c: Color) -> El {
    el().size(8.0, 8.0).radius(4.0).fill(c)
}

fn draw(part: &Part, key: &str, p: &Palette) -> El {
    match part {
        Part::Row(k) => {
            let mut r = row().key(key).w_full().min_w(0.0).gap(10.0).items_center();
            for (i, kid) in k.iter().enumerate() {
                let drawn = draw(kid, &format!("{key}.{i}"), p);
                // Columns and frames share the row's width; arrows and buttons keep their own.
                r = r.child(if matches!(kid, Part::Arrow | Part::Button { .. } | Part::Toggle { .. }) { drawn } else { drawn.grow(1.0).min_w(0.0) });
            }
            r
        }
        Part::Col(k) => kids(k, key, col().key(key).min_w(0.0).gap(8.0), p),
        Part::Frame { title, kids: k } => {
            let mut c = card(p).key(key).gap(8.0);
            if let Some(t) = title {
                c = c.child(text(t).font(type_::caption()).color(p.tertiary_text));
            }
            kids(k, key, c, p)
        }
        Part::Screen { title, kids: k } => {
            let lights = row().gap(6.0).children([p.red, p.yellow, p.green].map(|c| dot(c.alpha(0.85)).size(10.0, 10.0).radius(5.0)));
            let mut bar = row().h(30.0).px(10.0).gap(10.0).items_center().fill(p.control.alpha(p.control.a * 0.6)).child(lights);
            if let Some(t) = title {
                bar = bar.child(spacer()).child(text(t).font(type_::caption()).color(p.secondary_text)).child(spacer()).child(el().w(46.0));
            }
            let body = kids(k, key, col().w_full().min_w(0.0).padding(14.0).gap(10.0), p);
            outlined(col().key(key).w_full().min_w(0.0).radius(rounder(30.0, 6.0)).clip_rounded(rounder(30.0, 6.0)).fill(p.raised).shadow(4.0, 14.0, p.shadow.alpha(p.shadow.a * 0.5)), p).child(bar).child(body)
        }
        Part::Arrow => row().key(key).w(24.0).center().child(text("→").font(type_::title()).color(p.secondary_text)),
        Part::Title(t) => text(t).font(type_::title()).color(p.text),
        Part::Text(t) => words(t, p),
        Part::Item { tone, label, detail } => {
            let mut r = row().key(key).w_full().min_w(0.0).gap(8.0).items_center().child(dot(tone_color(*tone, p))).child(text(label).font(type_::row()).color(p.text).truncate());
            if let Some(d) = detail {
                r = r.child(quiet(d, p).truncate());
            }
            r
        }
        Part::Fact { label, tone, value, detail } => {
            let mut v = row().gap(6.0).items_center().min_w(0.0);
            if tone.is_some() {
                v = v.child(dot(tone_color(*tone, p)));
            }
            v = v.child(text(value).font(type_::row()).color(p.text).truncate());
            if let Some(d) = detail {
                v = v.child(quiet(d, p).truncate());
            }
            col().key(key).w_full().min_w(0.0).gap(6.0).child(row().w_full().min_w(0.0).gap(12.0).items_center().child(quiet(label, p).w(110.0)).child(v)).child(el().w_full().h(1.0).fill(p.separator))
        }
        Part::Say { who, how, words: said, tools } => {
            let mine = matches!(who.to_lowercase().as_str(), "you" | "me" | "user");
            let mut head = row().gap(6.0).child(text(who).font(type_::caption()).color(p.secondary_text));
            if let Some(h) = how {
                head = head.child(text(h).font(type_::caption()).color(p.tertiary_text));
            }
            let bubble = col().max_w(420.0).px(12.0).py(8.0).radius(12.0).fill(if mine { p.accent.alpha(0.22) } else { p.control }).child(words(said, p));
            let mut c = col().gap(4.0).min_w(0.0).child(head).child(bubble);
            if !tools.is_empty() {
                let mut t = row().gap(6.0).flex_wrap();
                for name in tools {
                    t = t.child(chip(name, p));
                }
                c = c.child(t);
            }
            let line = row().key(key).w_full().min_w(0.0);
            if mine { line.child(spacer()).child(c.items_end()) } else { line.child(c).child(spacer()) }
        }
        Part::Toggle { on, label } => {
            let knob = el().size(18.0, 18.0).radius(9.0).fill(Color::WHITE);
            let track = row().w(38.0).h(22.0).padding(2.0).radius(11.0).center_y().fill(if *on { p.accent } else { p.control });
            let track = if *on { track.child(spacer()).child(knob) } else { track.child(knob).child(spacer()) };
            row().key(key).w_full().min_w(0.0).gap(10.0).items_center().child(text(label).font(type_::row()).color(p.text).truncate()).child(spacer()).child(track)
        }
        Part::Button { primary, label } => row().child(button(key, label, if *primary { ButtonStyle::Primary } else { ButtonStyle::Plain }, p)),
        Part::Field(placeholder) => outlined(row().key(key).w_full().h(30.0).px(10.0).items_center().radius(rounder(30.0, 2.0)).fill(p.control.alpha(p.control.a * 0.6)), p).child(text(placeholder).font(type_::row()).color(p.tertiary_text).truncate()),
        Part::Chips(names) => {
            let mut r = row().key(key).gap(6.0).flex_wrap();
            for n in names {
                r = r.child(chip(n, p));
            }
            r
        }
        Part::Rule => el().key(key).w_full().h(1.0).fill(p.separator),
    }
}
