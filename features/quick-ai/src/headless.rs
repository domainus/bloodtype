//! Headless questions' sessions (`ai.ask`): asked apart from the chats, never shown, ended by
//! answering whoever asked. Part of the machine's transition ([`crate::machine::step`]):
//! nothing here touches the network.

use rycast_ai::opencode::{AiEvent, Decision, Outcome, SessionEvent};

use crate::catchup::Whom;
use crate::machine::{AskId, Asking, Effect, HEADLESS_FORM, Headless, Machine, Service};

/// The headless question whose session is `session`.
pub(crate) fn of(m: &Machine, session: &str) -> Option<AskId> {
    m.asks.iter().find(|(_, h)| matches!(&h.asking, Asking::Answering { session: s, .. } if s == session)).map(|(id, _)| *id)
}

/// Something happened in a headless question's session. Nobody is there to answer OpenCode's
/// permission requests, so they're refused (the answer goes on without whatever it wanted).
pub(crate) fn event(m: &mut Machine, se: SessionEvent) -> Vec<Effect> {
    let Some(id) = of(m, &se.session) else { return vec![] };
    match se.event {
        AiEvent::Text(delta) => {
            if let Some(Headless { asking: Asking::Answering { text, .. }, .. }) = m.asks.get_mut(&id) {
                text.push_str(&delta);
            }
            vec![]
        }
        AiEvent::Permission(ask) => match &m.service {
            Service::Ready(server) => vec![Effect::Reply { server: server.clone(), session: se.session, request: ask.request, decision: Decision::Reject }],
            _ => vec![],
        },
        AiEvent::Form(form) => match &m.service {
            Service::Ready(server) => vec![Effect::CancelForm { server: server.clone(), session: se.session, form: form.id, message: Some(HEADLESS_FORM.into()) }],
            _ => vec![],
        },
        // Read back once it's done: the stored answer is whole even if the stream dropped.
        AiEvent::Finished(Outcome::Succeeded) => {
            let (Some(h), Service::Ready(server)) = (m.asks.get_mut(&id), &m.service) else { return vec![] };
            let text = match &mut h.asking {
                Asking::Answering { text, .. } => std::mem::take(text),
                _ => String::new(),
            };
            h.asking = Asking::Reading { text };
            vec![Effect::CatchUp { server: server.clone(), session: se.session, whom: Whom::Ask(id) }]
        }
        AiEvent::Finished(Outcome::Failed(e)) => settle(m, id, Err(e)).into_iter().collect(),
        AiEvent::Finished(Outcome::Interrupted) => settle(m, id, Err("the answer was stopped".into())).into_iter().collect(),
        AiEvent::Started
        | AiEvent::Thinking
        | AiEvent::ToolStarted { .. }
        | AiEvent::ToolCalled { .. }
        | AiEvent::ToolEnded { .. }
        | AiEvent::PermissionSettled { .. }
        | AiEvent::FormSettled { .. } => vec![],
    }
}

/// Ends headless question `id`, answering whoever asked.
pub(crate) fn settle(m: &mut Machine, id: AskId, result: Result<String, String>) -> Option<Effect> {
    m.asks.remove(&id).map(|h| Effect::Settle { reply: h.reply, result })
}
