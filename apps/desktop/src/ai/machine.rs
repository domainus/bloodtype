//! Quick AI's state machine: the OpenCode service ([`Service`]) and the question being answered
//! ([`Run`]), changed only by [`step`]. Effects (requests, threads, saving) are returned for
//! `ai::dispatch` to run; nothing here touches the network or the disk.

use rycast_ai::chat::{Chat, End};
use rycast_ai::http::Server;
use rycast_ai::opencode::{AiEvent, Decision, Outcome, PermissionAsk, SessionEvent};
use rycast_ai::service::Unavailable;
use rycast_control::proto::AiBridge;

/// The OpenCode service, as far as Quick AI knows.
pub enum Service {
    /// Not looked for yet (Quick AI hasn't been opened this run).
    Unknown,
    /// Finding it, or starting `opencode serve --service`.
    Connecting,
    Ready(Server),
    Unavailable(Unavailable),
}

/// The current chat's last question.
pub enum Run {
    /// Nothing in flight: ready for a question.
    Idle,
    /// Asked before the service was found: sent once it is.
    Queued { prompt: String },
    /// Creating the session or posting the question.
    Sending,
    /// The answer is coming in.
    Answering,
    /// OpenCode's own permission request is showing.
    Approving { ask: PermissionAsk },
}

pub struct Machine {
    pub service: Service,
    pub run: Run,
    pub chat: Chat,
    pub bridge: AiBridge,
    /// When the last question was asked (for the 5-minute new-chat rule).
    pub last_ms: u64,
}

impl Machine {
    pub fn new(now_ms: u64) -> Self {
        Self { service: Service::Unknown, run: Run::Idle, chat: Chat::new(now_ms), bridge: AiBridge::Detached, last_ms: 0 }
    }

    pub fn busy(&self) -> bool {
        !matches!(self.run, Run::Idle)
    }
}

pub enum Event {
    /// Quick AI showed: find the service if it isn't known yet.
    Show,
    /// ↵ on the "OpenCode isn't available" line.
    Retry,
    Connected(Result<Server, Unavailable>),
    Ask { text: String, now_ms: u64 },
    /// Ask in a new chat, whatever the current one is doing (⇥ or "Ask AI" from root search).
    AskFresh { text: String, now_ms: u64 },
    /// The chat's new session exists (sent before its question is posted, so the session's
    /// events always find it).
    SessionCreated { chat: rycast_ai::chat::ChatId, session: String },
    /// The question was posted, or wasn't.
    Sent(Result<(), String>),
    /// Something happened in some session (only the current chat's counts).
    Stream(SessionEvent),
    Stop,
    Decide(Decision),
    New { now_ms: u64 },
    /// Ask the last question again.
    Regenerate { now_ms: u64 },
    /// Make this chat the current one (Chat History).
    Resume(Box<Chat>),
    Bridge(AiBridge),
}

pub enum Effect {
    /// Find or start the service off the UI thread.
    Connect,
    /// Point the event stream and the tool bridge at this service (starting them the first time).
    Attach(Server),
    /// Create the session if there is none, then post the question.
    Send { server: Server, chat: rycast_ai::chat::ChatId, session: Option<String>, text: String },
    Interrupt { server: Server, session: String },
    Reply { server: Server, session: String, request: String, decision: Decision },
    /// Save the current chat and the index.
    Save,
    Toast(String),
}

/// Quick AI's one transition function.
pub fn step(m: &mut Machine, ev: Event) -> Vec<Effect> {
    match ev {
        Event::Show => match m.service {
            Service::Unknown => {
                m.service = Service::Connecting;
                vec![Effect::Connect]
            }
            _ => vec![],
        },
        Event::Retry => match m.service {
            Service::Unknown | Service::Unavailable(_) => {
                m.service = Service::Connecting;
                vec![Effect::Connect]
            }
            _ => vec![],
        },
        Event::Connected(Ok(server)) => {
            m.service = Service::Ready(server.clone());
            let mut effects = vec![Effect::Attach(server.clone())];
            if let Run::Queued { prompt } = std::mem::replace(&mut m.run, Run::Idle) {
                m.run = Run::Sending;
                effects.push(Effect::Send { server, chat: m.chat.id.clone(), session: m.chat.session.clone(), text: prompt });
            }
            effects
        }
        Event::Connected(Err(why)) => {
            let message = why.message();
            m.service = Service::Unavailable(why);
            if let Run::Queued { .. } = m.run {
                m.run = Run::Idle;
                return end(m, End::Failed(message));
            }
            vec![]
        }
        Event::Ask { text, now_ms } => ask(m, text, now_ms),
        Event::AskFresh { text, now_ms } => {
            let mut effects = stop(m);
            if !m.chat.turns.is_empty() {
                m.chat = Chat::new(now_ms);
            }
            effects.extend(ask(m, text, now_ms));
            effects
        }
        Event::SessionCreated { chat, session } if chat == m.chat.id => {
            m.chat.session = Some(session);
            vec![Effect::Save]
        }
        Event::SessionCreated { .. } => vec![],
        Event::Sent(Ok(())) => {
            if let Run::Sending = m.run {
                m.run = Run::Answering;
            }
            vec![]
        }
        Event::Sent(Err(e)) => match m.run {
            Run::Sending | Run::Answering => {
                m.run = Run::Idle;
                end(m, End::Failed(e))
            }
            _ => vec![],
        },
        Event::Stream(se) if m.chat.session.as_deref() == Some(se.session.as_str()) && m.busy() => session_event(m, se.event),
        Event::Stream(_) => vec![],
        Event::Stop => stop(m),
        Event::Decide(decision) => match (std::mem::replace(&mut m.run, Run::Answering), &m.service, &m.chat.session) {
            (Run::Approving { ask }, Service::Ready(server), Some(session)) => {
                vec![Effect::Reply { server: server.clone(), session: session.clone(), request: ask.request, decision }]
            }
            (other, ..) => {
                m.run = other;
                vec![]
            }
        },
        Event::New { now_ms } => {
            let mut effects = stop(m);
            if !m.chat.turns.is_empty() {
                m.chat = Chat::new(now_ms);
            }
            effects.push(Effect::Toast("New chat".into()));
            effects
        }
        Event::Regenerate { now_ms } => {
            if m.busy() {
                return vec![Effect::Toast("Still answering: ⌘. stops it".into())];
            }
            let Some(turn) = m.chat.turns.pop() else { return vec![Effect::Toast("Nothing to ask again".into())] };
            ask(m, turn.prompt, now_ms)
        }
        Event::Resume(chat) => {
            let effects = stop(m);
            m.chat = *chat;
            m.last_ms = m.chat.updated_ms;
            effects
        }
        Event::Bridge(bridge) => {
            m.bridge = bridge;
            vec![]
        }
    }
}

fn ask(m: &mut Machine, text: String, now_ms: u64) -> Vec<Effect> {
    let text = text.trim().to_owned();
    if text.is_empty() {
        return vec![];
    }
    if m.busy() {
        return vec![Effect::Toast("Still answering: ⌘. stops it".into())];
    }
    m.chat.ask(&text, now_ms);
    m.last_ms = now_ms;
    match &m.service {
        Service::Ready(server) => {
            m.run = Run::Sending;
            vec![Effect::Send { server: server.clone(), chat: m.chat.id.clone(), session: m.chat.session.clone(), text }, Effect::Save]
        }
        Service::Connecting => {
            m.run = Run::Queued { prompt: text };
            vec![Effect::Save]
        }
        Service::Unknown | Service::Unavailable(_) => {
            m.service = Service::Connecting;
            m.run = Run::Queued { prompt: text };
            vec![Effect::Connect, Effect::Save]
        }
    }
}

fn session_event(m: &mut Machine, ev: AiEvent) -> Vec<Effect> {
    let Some(reply) = m.chat.last_reply() else { return vec![] };
    match ev {
        AiEvent::Started | AiEvent::Thinking => {}
        AiEvent::Text(delta) => reply.push_text(&delta),
        AiEvent::ToolStarted { call, name } => reply.tool_started(&call, &name),
        AiEvent::ToolEnded { call, failed } => reply.tool_ended(&call, failed),
        AiEvent::Permission(ask) => {
            m.run = Run::Approving { ask };
            return vec![];
        }
        AiEvent::PermissionSettled { request } => {
            if matches!(&m.run, Run::Approving { ask } if ask.request == request) {
                m.run = Run::Answering;
            }
            return vec![];
        }
        AiEvent::Finished(outcome) => {
            m.run = Run::Idle;
            return end(
                m,
                match outcome {
                    Outcome::Succeeded => End::Done,
                    Outcome::Failed(e) => End::Failed(e),
                    Outcome::Interrupted => End::Stopped,
                },
            );
        }
    }
    if let Run::Sending = m.run {
        m.run = Run::Answering;
    }
    vec![]
}

/// Stops whatever is in flight. The run reads as stopped at once; the session's own
/// "interrupted" event, when it lands, finds nothing in flight.
fn stop(m: &mut Machine) -> Vec<Effect> {
    let was = std::mem::replace(&mut m.run, Run::Idle);
    let mut effects = match (&was, &m.service, &m.chat.session) {
        (Run::Sending | Run::Answering | Run::Approving { .. }, Service::Ready(server), Some(session)) => {
            vec![Effect::Interrupt { server: server.clone(), session: session.clone() }]
        }
        _ => vec![],
    };
    if !matches!(was, Run::Idle) {
        effects.extend(end(m, End::Stopped));
    }
    effects
}

/// Ends the last reply and saves.
fn end(m: &mut Machine, how: End) -> Vec<Effect> {
    if let Some(reply) = m.chat.last_reply()
        && reply.end == End::Open
    {
        reply.end(how);
    }
    vec![Effect::Save]
}
