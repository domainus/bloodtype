//! A step chained after an action (`run`'s `then`): the view the action opens offers it as its
//! ↵ action, so "check the camera, then join the meeting" is Open Camera with Join attached,
//! not a camera mode of the calendar's. Any action can carry one and any view can offer it.

use rune::Tx;
use rycast_control::proto::Then;

use super::views::Frame;
use crate::App;
use crate::shell::actions::{ActionId, Launch, LaunchType};

/// After running an action with `then`: hands the step to the view it opened (the stack grew
/// past `depth`), or runs the step at once when it opened none.
pub fn attach(s: &mut App, depth: usize, then: Then, tx: &mut Tx) -> Result<(), String> {
    match s.launcher.stack.get_mut(depth..).and_then(<[Frame]>::last_mut) {
        Some(frame) => {
            frame.then = Some(then);
            Ok(())
        }
        None => go(s, then, tx),
    }
}

/// The top view's chained step, if it has one: what its ↵ reads.
pub fn title(s: &App) -> Option<&str> {
    s.launcher.stack.last().and_then(|f| f.then.as_ref()).map(|t| t.title.as_str())
}

/// ↵ in a view with a chained step: closes the launcher (the view, and a camera with it) and
/// runs the step.
pub fn run(s: &mut App, tx: &mut Tx) {
    let Some(then) = s.launcher.stack.last_mut().and_then(|f| f.then.take()) else { return };
    super::view::dispatch(s, super::Event::Dismiss, tx);
    if let Err(e) = go(s, then, tx) {
        crate::plugin_host::toast(s, e);
    }
}

fn go(s: &mut App, then: Then, tx: &mut Tx) -> Result<(), String> {
    let id = then.action.parse::<ActionId>()?;
    let mut launch = Launch::new(LaunchType::Plugin);
    launch.context = then.context;
    crate::shell::actions::run(s, &id, launch, tx)
}
