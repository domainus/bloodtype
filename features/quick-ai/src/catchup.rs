//! Catching up after the event stream missed events. `/api/event` is volatile: events sent
//! while it's closed (a Mac that slept, a dropped connection) are lost, and every stream starts
//! with `server.connected`. On that, whatever was in flight reads OpenCode's stored copy
//! ([`rycast_ai::opencode::Client::snapshot`]), as OpenCode's own clients resynchronize
//! (`packages/cli-rs/crates/store`, `rehydrate`):
//!
//! - a run that ended while the stream was closed ends here, with the answer as stored;
//! - a run still going shows the permission request or question it waits on; its answer may
//!   have a hole, so once it ends it's read again ([`Stream::Gapped`]).
//!
//! A headless question (`ai.ask`) always reads its answer back once its run ends: nobody
//! watched it stream, and the stored copy is whole.
//!
//! Chats running in the background catch up as the one showing does.
//!
//! When the stream closed because the service went away and none took its place, [`lost`]
//! ends what was in flight.
//!
//! Part of the machine's transition: nothing here touches the network.

use rycast_ai::chat::{ChatId, End};
use rycast_ai::opencode::{Decision, Outcome, Snapshot};
use rycast_ai::service::Unavailable;

use crate::headless::settle;
use crate::machine::{AskId, Asking, Effect, Machine, Run, Service, end};

/// Whether the current chat's answer streamed in whole.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stream {
    #[default]
    Whole,
    /// The stream dropped while it was answering: read it again once it ends.
    Gapped,
}

/// Whose stored answer is being read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Whom {
    /// Turn `turn` (from 0) of chat `chat`.
    Chat { chat: ChatId, turn: usize },
    Ask(AskId),
}

/// The stream (re)opened: read whatever is in flight.
pub fn resync(m: &mut Machine) -> Vec<Effect> {
    let Service::Ready(server) = &m.service else { return vec![] };
    let server = server.clone();
    // Sending: the question may not be in yet, and the stored "last answer" would be the one before.
    let chat = |m: &mut Machine| match (&m.run, &m.chat.session) {
        (Run::Answering | Run::Approving { .. } | Run::Asked(_), Some(session)) => {
            let session = session.clone();
            m.stream = Stream::Gapped;
            vec![Effect::CatchUp { server: server.clone(), session, whom: chat_turn(m) }]
        }
        _ => vec![],
    };
    let mut effects = chat(m);
    effects.extend(crate::background::each(m, chat));
    for (id, h) in &m.asks {
        if let Asking::Answering { session, .. } = &h.asking {
            effects.push(Effect::CatchUp { server: server.clone(), session: session.clone(), whom: Whom::Ask(*id) });
        }
    }
    effects
}

/// The current chat's last turn.
pub fn chat_turn(m: &Machine) -> Whom {
    Whom::Chat { chat: m.chat.id.clone(), turn: m.chat.turns.len().saturating_sub(1) }
}

/// OpenCode's stored copy came in (or couldn't be read: then what streamed in stands).
pub fn caught_up(m: &mut Machine, whom: Whom, result: Result<Snapshot, String>) -> Vec<Effect> {
    match whom {
        Whom::Ask(id) => ask(m, id, result),
        Whom::Chat { chat, turn } => match (crate::background::find(m, |c| c.id == chat), result) {
            (Some(at), Ok(snap)) => crate::background::on(m, at, |m| chat_turn_caught_up(m, turn, snap)),
            (_, _) => vec![],
        },
    }
}

fn chat_turn_caught_up(m: &mut Machine, turn: usize, snap: Snapshot) -> Vec<Effect> {
    let last = turn + 1 == m.chat.turns.len();
    let Some(outcome) = snap.outcome else {
        // Still running: show what it waits on, if the stream missed the ask.
        if last && let Run::Answering = m.run {
            if let Some(ask) = snap.permission {
                m.run = Run::Approving { ask };
            } else if let Some(form) = snap.form {
                return crate::asked::start_in_chat(m, form);
            }
        }
        return vec![];
    };
    m.stream = Stream::Whole;
    let busy = m.busy();
    let Some(t) = m.chat.turns.get_mut(turn) else { return vec![] };
    if !snap.blocks.is_empty() {
        t.reply.blocks = snap.blocks;
    }
    let how = match outcome {
        Outcome::Succeeded => End::Done,
        Outcome::Failed(e) => End::Failed(e),
        Outcome::Interrupted => End::Stopped,
    };
    if last && busy {
        // It ended while the stream was closed.
        m.run = Run::Idle;
        return end(m, how);
    }
    // It ended live; the stored copy fills what the stream missed.
    let ended = t.reply.end.clone();
    t.reply.end(if ended == End::Open { how } else { ended });
    vec![crate::machine::save(m)]
}

fn ask(m: &mut Machine, id: AskId, result: Result<Snapshot, String>) -> Vec<Effect> {
    let Some(h) = m.asks.get(&id) else { return vec![] };
    match (&h.asking, result) {
        // Its run ended: the stored answer is whole; what streamed in stands if it can't be read.
        (Asking::Reading { text }, Ok(snap)) if !snap.text().trim().is_empty() || text.is_empty() => {
            settle(m, id, Ok(snap.text().trim().to_owned())).into_iter().collect()
        }
        (Asking::Reading { text }, _) => {
            let text = text.trim().to_owned();
            settle(m, id, Ok(text)).into_iter().collect()
        }
        (Asking::Answering { session, .. }, Ok(snap)) => {
            let session = session.clone();
            match snap.outcome {
                Some(Outcome::Succeeded) => settle(m, id, Ok(snap.text().trim().to_owned())).into_iter().collect(),
                Some(Outcome::Failed(e)) => settle(m, id, Err(e)).into_iter().collect(),
                Some(Outcome::Interrupted) => settle(m, id, Err("the answer was stopped".into())).into_iter().collect(),
                // Nobody can answer a headless question's asks: refuse what the stream missed.
                None => {
                    let Service::Ready(server) = &m.service else { return vec![] };
                    let mut effects = Vec::new();
                    if let Some(ask) = snap.permission {
                        effects.push(Effect::Reply { server: server.clone(), session: session.clone(), request: ask.request, decision: Decision::Reject });
                    }
                    if let Some(form) = snap.form {
                        effects.push(Effect::CancelForm { server: server.clone(), session, form: form.id, message: Some(crate::machine::HEADLESS_FORM.into()) });
                    }
                    effects
                }
            }
        }
        (Asking::Answering { .. } | Asking::Queued { .. } | Asking::Creating, _) => vec![],
    }
}

/// The service went away: what was in flight fails (it can't be stopped or answered), and
/// Quick AI shows it's unavailable until it's found again.
pub fn lost(m: &mut Machine, why: Unavailable) -> Vec<Effect> {
    if !matches!(m.service, Service::Ready(_)) {
        return vec![];
    }
    let message = why.message();
    m.service = Service::Unavailable(why);
    let asks: Vec<AskId> = m.asks.keys().copied().collect();
    let mut effects: Vec<Effect> = asks.into_iter().filter_map(|id| settle(m, id, Err(message.clone()))).collect();
    let fail = |m: &mut Machine| {
        if !m.busy() {
            return vec![];
        }
        m.run = Run::Idle;
        end(m, End::Failed(message.clone()))
    };
    effects.extend(fail(m));
    effects.extend(crate::background::each(m, fail));
    effects
}
