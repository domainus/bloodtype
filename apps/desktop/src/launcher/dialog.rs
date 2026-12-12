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
            format!("Allow “{name}” to use {permission}?"),
            Some(format!("{doc} Your answer is remembered; Settings → Extensions changes it.")),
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
    card = card.child(el().h(6.0)).child(text(title).font(rune::tok::TextStyle { weight: 600.0, ..type_::BODY }).color(p.text).w_full().wrap().align(rune::Align::Center));
    if let Some(m) = message {
        card = card.child(text(m).font(type_::LABEL).color(p.secondary_text).w_full().wrap().align(rune::Align::Center));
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
