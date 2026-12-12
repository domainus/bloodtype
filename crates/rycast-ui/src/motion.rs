//! How things arrive, leave and move. A launcher answers keys, so motion here is quick and
//! quiet: entrances settle in about a sixth of a second and never hold input, exits are shorter
//! still or cut, and nothing bounces. Typing commits land at once (Rune makes them instant), so
//! none of this plays while the query changes.

use rune::{Anim, Curve, Easing, El, Spring, Transition, Vec2};

/// An entrance: fast out of the gate, easing to rest.
pub const ENTER: Curve = Curve::tween(0.16, Easing::ENTER);
/// An exit: brief, accelerating away.
pub const EXIT: Curve = Curve::tween(0.1, Easing::EXIT);
/// The pick (a row's highlight) gliding to the next row: quick enough to keep up with a held
/// arrow key, slow enough to see where it went.
pub const GLIDE: Spring = Spring::new(0.16, 0.0);
/// Sizes that follow their content (the action bar when its primary action's name changes).
pub const RESIZE: Spring = Spring::new(0.22, 0.0);

/// A whole view (a pushed list, form or detail, or root search again) replacing another: the
/// new one settles in from a hair smaller while the old one is gone at once, so the two never
/// show through each other.
pub fn view(el: El) -> El {
    el.transition(Transition::scale(0.985)).transition_motion(ENTER, Anim::INSTANT)
}

/// A menu or popover growing out of the corner it is pinned to (`anchor`, as fractions of its
/// size: `(1, 1)` is bottom-right) and fading, then fading quickly away.
pub fn popover(el: El, anchor: (f32, f32)) -> El {
    el.transition(Transition::scale_anchor(0.96, Vec2::new(anchor.0, anchor.1))).transition_motion(ENTER, EXIT)
}

/// A dialog over the dimmed launcher: a slight zoom up from its centre.
pub fn dialog(el: El) -> El {
    el.transition(Transition::scale(0.94)).transition_motion(Curve::tween(0.2, Easing::ENTER), EXIT)
}

/// A veil or scrim fading in and out under a dialog.
pub fn veil(el: El) -> El {
    el.transition(Transition::opacity()).transition_motion(ENTER, EXIT)
}

/// A pill on the launcher's foot (a toast) rising a few points as it fades in.
pub fn rise(el: El) -> El {
    el.transition(Transition::offset(0.0, 6.0).combined(Transition::opacity())).transition_motion(ENTER, EXIT)
}

/// A small mark arriving (a lesson's tick): it grows in from smaller as it fades in.
pub fn pop(el: El) -> El {
    el.transition(Transition::scale(0.5).combined(Transition::opacity())).transition_motion(Curve::tween(0.22, Easing::ENTER), Anim::INSTANT)
}

/// A sent message: its bubble grows out of the corner nearest the field it came from
/// (`anchor`, as in [`popover`]) as it fades in, and is cut when the chat goes.
pub fn sent(el: El, anchor: (f32, f32)) -> El {
    el.transition(Transition::scale_anchor(0.92, Vec2::new(anchor.0, anchor.1)).combined(Transition::opacity())).transition_motion(Curve::tween(0.2, Easing::ENTER), Anim::INSTANT)
}

/// A line that comes and goes beside steady content (a status line, a finished answer's
/// foot): a plain fade, so nothing near it moves.
pub fn fade(el: El) -> El {
    el.transition(Transition::opacity()).transition_motion(ENTER, Anim::INSTANT)
}
