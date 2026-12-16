//! What `rycast ai status` and `rycast ai show` report.

use rycast_control::Reply;
use rycast_control::proto::{AiReport, AiState, ChatInfo, TurnEnd, TurnInfo};

use crate::QuickAiHost;
use crate::machine::{Machine, Run, Service};

/// Where Quick AI is, as `rycast ai status` and `rycast ai show` report it.
pub fn state(m: &Machine) -> AiState {
    state_of(&m.service, &m.run, &m.chat)
}

/// Where a chat with `run` is (the one showing, or one in the background).
fn state_of(service: &Service, run: &Run, chat: &rycast_ai::chat::Chat) -> AiState {
    match (service, run) {
        (_, Run::Approving { .. }) => AiState::Approving,
        (_, Run::Asked(_)) => AiState::Asking,
        (_, Run::Answering) => AiState::Answering,
        (_, Run::Sending) => AiState::Sending,
        (Service::Connecting | Service::Unknown, Run::Queued { .. }) | (Service::Connecting, Run::Idle) => AiState::Connecting,
        (Service::Unavailable(_), _) => AiState::Unavailable,
        _ if chat.turns.last().is_some_and(|t| matches!(t.reply.end, rycast_ai::chat::End::Failed(_))) => AiState::Failed,
        _ => AiState::Idle,
    }
}

pub fn base(h: &dyn QuickAiHost) -> AiReport {
    let m = &h.quick_ai().m;
    let message = match (&m.service, m.chat.turns.last().map(|t| &t.reply.end)) {
        (Service::Unavailable(why), _) => Some(why.message()),
        (_, Some(rycast_ai::chat::End::Failed(e))) => Some(e.clone()),
        _ => None,
    };
    let service = match &m.service {
        Service::Ready(server) => Some(server.base()),
        _ => None,
    };
    let permission = match &m.run {
        Run::Approving { ask } => Some(crate::view::asking(ask)),
        _ => None,
    };
    let question = match &m.run {
        Run::Asked(a) => Some(a.summary()),
        _ => None,
    };
    let model = m.wanted().map(|x| x.to_string());
    AiReport { state: state(m), message, service, bridge: m.bridge, chat: None, model, turns: Vec::new(), permission, question, background: background(m) }
}

/// The chats in the background, in the order ⌘J visits them.
pub fn background(m: &Machine) -> Vec<ChatInfo> {
    let mut lives: Vec<(usize, &crate::background::Live)> = m.background.iter().enumerate().collect();
    lives.sort_by_key(|(i, l)| (l.standing(), *i));
    lives.into_iter().map(|(_, l)| ChatInfo { state: Some(state_of(&m.service, &l.run, &l.chat)), ..info(&l.chat) }).collect()
}

/// Where chat `id` is, while it's answering or ended in the background unseen.
pub fn chat_state(m: &Machine, id: &rycast_ai::chat::ChatId) -> Option<AiState> {
    if m.chat.id == *id {
        return m.busy().then(|| state(m));
    }
    m.background.iter().find(|l| l.chat.id == *id).map(|l| state_of(&m.service, &l.run, &l.chat))
}

/// The current chat, in full (`rycast ai show`).
pub fn current(h: &dyn QuickAiHost) -> Reply {
    let c = &h.quick_ai().m.chat;
    Reply::Ai(Box::new(AiReport { chat: Some(info(c)), turns: turns(c), ..base(h) }))
}

pub fn info(c: &rycast_ai::chat::Chat) -> ChatInfo {
    ChatInfo { id: c.id.to_string(), title: c.title.clone(), updated_ms: c.updated_ms, turns: c.turns.len(), state: None }
}

pub fn turns(c: &rycast_ai::chat::Chat) -> Vec<TurnInfo> {
    use rycast_ai::chat::{Block, End, ToolState};
    c.turns
        .iter()
        .map(|t| TurnInfo {
            prompt: t.prompt.clone(),
            answer: t.reply.text(),
            tools: t
                .reply
                .blocks
                .iter()
                .filter_map(|b| match b {
                    Block::Tool { name, state, .. } => Some(format!(
                        "{name} ({})",
                        match state {
                            ToolState::Running => "running",
                            ToolState::Done => "done",
                            ToolState::Failed => "failed",
                        }
                    )),
                    Block::Text(_) => None,
                })
                .collect(),
            end: match t.reply.end {
                End::Open => TurnEnd::Open,
                End::Done => TurnEnd::Done,
                End::Stopped => TurnEnd::Stopped,
                End::Failed(_) => TurnEnd::Failed,
            },
        })
        .collect()
}

