//! The question covering the launcher (`Phase::Asking`): a plugin's `Alert.Confirm` or a
//! permission prompt, drawn as Raycast's confirm alert: a small card centred over the dimmed
//! launcher, the asking extension's icon, a bold title and its message, then two buttons side by
//! side, the dismiss one plain and a destructive one in red.

use rune::{El, Tx, col, el, row, text};
use rycast_catalog::Icon;
use rycast_ui::widgets::{ButtonStyle, button};
use rycast_ui::{Palette, type_};

use crate::App;
use crate::plugin_host::alert::{Button, Question, Tone, answer};

/// The card's width and its icon's side.
const WIDTH: f32 = 280.0;
const ICON: f32 = 52.0;

/// `panel` with the veil and the question's card laid over it.
pub fn over(s: &App, panel: El, p: &Palette) -> El {
    let Some(q) = crate::plugin_host::alert::question(s) else { return panel };
    let (icon, title, message, no, yes) = match q {
        Question::Permission { name, icon, permission, doc } => (
            icon,
            format!("“{name}” would like to {}.", wish(&permission, &doc)),
            Some(format!("{}Your answer is remembered; change it in Settings → Extensions.", aside(&doc))),
            button("deny", "Don't Allow", ButtonStyle::Plain, p),
            button("allow", "Allow", ButtonStyle::Primary, p),
        ),
        Question::Confirm(a) => (
            a.icon.clone(),
            a.title.clone(),
            a.message.clone(),
            button("dismiss", &a.dismiss.title, style(&a.dismiss, ButtonStyle::Plain), p),
            button("confirm", &a.primary.title, style(&a.primary, ButtonStyle::Primary), p),
        ),
    };
    let reply = |yes: bool| move |s: &mut App, tx: &mut Tx| answer(s, yes, tx);
    // Centred, as macOS's own alerts and Raycast's are: the icon, a bold title, the message
    // under it in quieter type, then the two buttons side by side.
    let mut card = col().key("alert").w(WIDTH).px(18.0).pt(20.0).pb(16.0).gap(6.0).items_center().radius(14.0).fill(p.raised).border(1.0, p.border).shadow(12.0, 40.0, p.shadow);
    card = match icon {
        Icon::None => card.child(rycast_ui::widgets::mark(ICON)),
        icon => card.child(crate::images::icon(s, &icon, ICON, false, p)),
    };
    card = card.child(el().h(6.0)).child(text(title).font(rune::tok::TextStyle { weight: 600.0, ..type_::BODY() }).color(p.text).w_full().wrap().align(rune::Align::Center));
    if let Some(m) = message {
        card = card.child(text(m).font(type_::LABEL()).color(p.secondary_text).w_full().wrap().align(rune::Align::Center));
    }
    card = card.child(el().h(10.0)).child(row().w_full().gap(8.0).child(no.grow(1.0).h(30.0).on_press_tx(reply(false))).child(yes.grow(1.0).h(30.0).on_press_tx(reply(true))));
    let card = rycast_ui::motion::dialog(card);
    let veil = rycast_ui::motion::veil(row().key("veil")).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).fill(p.dim).center().preserve_focus_on_press(true).on_press(|_s: &mut App| {}).child(card);
    panel.child(veil)
}

fn style(b: &Button, plain: ButtonStyle) -> ButtonStyle {
    match b.tone {
        Tone::Destructive => ButtonStyle::Danger,
        Tone::Default => plain,
    }
}

/// What a permission lets a plugin do, as the end of macOS's "“App” would like to …" sentence:
/// its doc's first clause, lower-cased, with a `net:` permission's host named.
fn wish(permission: &str, doc: &str) -> String {
    if let Some(host) = permission.strip_prefix("net:") {
        return format!("send requests to {host}");
    }
    let clause = doc.split([':', '(']).next().unwrap_or(doc).trim().trim_end_matches('.');
    let mut c = clause.chars();
    c.next().map_or_else(String::new, |f| f.to_lowercase().chain(c).collect())
}

/// The rest of a permission's doc past [`wish`]'s clause ("password managers' entries
/// excluded"), as a sentence to lead the message, or nothing.
fn aside(doc: &str) -> String {
    let Some((_, rest)) = doc.split_once(['(', ':']) else { return String::new() };
    let rest = rest.trim().trim_end_matches(['.', ')']).trim();
    let mut c = rest.chars();
    c.next().map_or_else(String::new, |f| format!("{}{}. ", f.to_uppercase(), c.as_str()))
}
