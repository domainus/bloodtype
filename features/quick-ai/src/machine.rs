//! Quick AI's state machine: the OpenCode service ([`Service`]), the question being answered
//! ([`Run`]) and the chats still answering behind it ([`crate::background`]), the models OpenCode offers ([`Models`]), the MCP servers set up in it
//! ([`Servers`]), the files waiting in the composer ([`Draft`]) and the headless questions
//! plugins and the CLI ask ([`Asking`]), changed only by
//! [`step`] (with its parts for questions OpenCode asks, [`crate::asked`], and for catching up
//! after the event stream dropped, [`crate::catchup`]). Effects (requests, threads, saving, replies) are returned for `ai::dispatch` to run;
//! nothing here touches the network or the disk.

use std::collections::BTreeMap;

use rycast_ai::chat::{Attachment, Chat, End};
use rycast_ai::http::Server;
use rycast_ai::models::{Catalog, ModelRef, Pick};
use rycast_ai::opencode::{AiEvent, Decision, Outcome, PermissionAsk, SessionEvent, Snapshot};
use rycast_ai::servers::{self, McpServer};
use rycast_ai::service::Unavailable;
use rycast_control::proto::AiBridge;
use rycast_control::transport::Responder;

use crate::asked::{Asked, Input};
use crate::background::{Live, Notice, Where};
use crate::catchup::{Stream, Whom};

/// What ↵ says while the chat showing still answers.
pub const BUSY: &str = "Still answering: ⌘. stops it, ⌘N asks in a new chat";

/// What a headless question's session hears when it asks the user something: nobody is there
/// to answer, and with a message OpenCode lets the model go on instead of ending its step.
pub const HEADLESS_FORM: &str = "Nobody can answer questions here. Go on with your best judgment, and say what you assumed.";

/// The OpenCode service, as far as Quick AI knows.
pub enum Service {
    /// Not looked for yet (Quick AI hasn't been opened this run).
    Unknown,
    /// Finding it, or starting `opencode serve --service`.
    Connecting,
    Ready(Server),
    Unavailable(Unavailable),
}

/// The models OpenCode offers, for the ⌘P menu.
pub enum Models {
    /// Not asked for yet (the service isn't found).
    Unknown,
    Loading,
    /// The last list OpenCode gave. Asked for again each time Quick AI shows; a failed refresh
    /// keeps it.
    Loaded(Catalog),
    Failed(String),
}

/// The MCP servers set up in OpenCode ("Ask Linear" rows, `@linear`). Each holds the last list
/// known, so rows never blink while a new one comes.
pub enum Servers {
    /// From the disk cache, not asked for yet this run.
    Cached(Vec<McpServer>),
    /// Asking OpenCode.
    Loading(Vec<McpServer>),
    Loaded(Vec<McpServer>),
    Failed { list: Vec<McpServer>, error: String },
}

impl Servers {
    pub fn list(&self) -> &[McpServer] {
        match self {
            Servers::Cached(l) | Servers::Loading(l) | Servers::Loaded(l) | Servers::Failed { list: l, .. } => l,
        }
    }

    fn take(&mut self) -> Vec<McpServer> {
        match std::mem::replace(self, Servers::Cached(Vec::new())) {
            Servers::Cached(l) | Servers::Loading(l) | Servers::Loaded(l) | Servers::Failed { list: l, .. } => l,
        }
    }
}

/// What a question sends: its words and the files pasted with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    pub text: String,
    pub files: Vec<Attachment>,
}

/// A chat's question on its way, and what its session needs.
pub struct Outgoing {
    pub chat: rycast_ai::chat::ChatId,
    /// The chat's title, for a new session.
    pub title: String,
    pub session: Option<String>,
    pub model: Option<ModelRef>,
    pub scope: Vec<String>,
    pub question: Question,
}

/// Names a file in the composer while it's there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DraftId(pub u64);

/// Where a pasted file comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pasted {
    /// A file copied in Finder.
    File(std::path::PathBuf),
    /// A picture pasted from the clipboard, as PNG.
    Image(std::sync::Arc<[u8]>),
}

/// A file in the composer's tray, sent with the next question.
pub enum Draft {
    /// Being copied (a picture scaled down) off the UI thread.
    Preparing { id: DraftId, name: String },
    Ready { id: DraftId, file: Attachment },
}

impl Draft {
    pub fn id(&self) -> DraftId {
        match self {
            Draft::Preparing { id, .. } | Draft::Ready { id, .. } => *id,
        }
    }
}

/// The current chat's last question.
pub enum Run {
    /// Nothing in flight: ready for a question.
    Idle,
    /// Asked before the service was found: sent once it is.
    Queued { question: Question },
    /// Creating the session or posting the question.
    Sending,
    /// The answer is coming in.
    Answering,
    /// OpenCode's own permission request is showing.
    Approving { ask: PermissionAsk },
    /// OpenCode asks the user a question (its `question` tool, an MCP form), on a card.
    Asked(Asked),
}

/// A headless question (`ai.ask`): asked in an OpenCode session of its own that never shows and
/// isn't a chat. It ends by answering whoever asked, with the whole answer or why there is none.
pub enum Asking {
    /// Asked before the service was found: sent once it is.
    Queued { prompt: String },
    /// Creating its session.
    Creating,
    /// Its session exists; the question is posted and the answer comes in.
    Answering { session: String, text: String },
    /// Its run ended well: reading the stored answer back (`text` is what streamed in, kept
    /// if it can't be read).
    Reading { text: String },
}

/// One headless question and who waits for its answer.
pub struct Headless {
    pub asking: Asking,
    pub reply: Responder,
}

/// Names a headless question while it's in flight.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct AskId(pub u64);

pub struct Machine {
    pub service: Service,
    pub run: Run,
    pub chat: Chat,
    pub bridge: AiBridge,
    pub models: Models,
    pub servers: Servers,
    /// The model questions are asked with (kept across launches).
    pub pick: Pick,
    /// When the last question was asked (for the 5-minute new-chat rule).
    pub last_ms: u64,
    /// Whether the current answer streamed in whole.
    pub stream: Stream,
    /// Chats that keep answering while another shows, oldest first ([`crate::background`]).
    pub background: Vec<Live>,
    /// Headless questions in flight.
    pub asks: BTreeMap<AskId, Headless>,
    /// The id the next headless question gets.
    next_ask: u64,
    /// The files pasted into the composer, in order.
    pub tray: Vec<Draft>,
    /// The id the next pasted file gets.
    next_draft: u64,
}

impl Machine {
    pub fn new(now_ms: u64) -> Self {
        Self {
            service: Service::Unknown,
            run: Run::Idle,
            chat: Chat::new(now_ms),
            bridge: AiBridge::Detached,
            models: Models::Unknown,
            servers: Servers::Cached(Vec::new()),
            pick: Pick::Default,
            last_ms: 0,
            stream: Stream::Whole,
            background: Vec::new(),
            asks: BTreeMap::new(),
            next_ask: 0,
            tray: Vec::new(),
            next_draft: 0,
        }
    }

    pub fn busy(&self) -> bool {
        !matches!(self.run, Run::Idle)
    }

    pub fn catalog(&self) -> Option<&Catalog> {
        match &self.models {
            Models::Loaded(c) => Some(c),
            _ => None,
        }
    }

    /// The model a question goes to: the pick, with "Default" read from OpenCode's list. `None`
    /// before the list is in, when the session just takes OpenCode's default.
    pub fn wanted(&self) -> Option<ModelRef> {
        match (&self.pick, self.catalog()) {
            (Pick::Model(m), _) => Some(m.clone()),
            (Pick::Default, Some(c)) => c.default.clone(),
            (Pick::Default, None) => None,
        }
    }
}

pub enum Event {
    /// Quick AI showed: find the service if it isn't known yet.
    Show,
    /// ↵ on the "OpenCode isn't available" line.
    Retry,
    Connected(Result<Server, Unavailable>),
    /// ↵ in the composer: its text and the files in its tray.
    Ask { text: String, now_ms: u64 },
    /// Files pasted into the composer (⌘V, `rycast ai attach`), each with the name it shows
    /// while it's prepared.
    Attach(Vec<(String, Pasted)>),
    /// A pasted file is ready, or couldn't be kept.
    Prepared { id: DraftId, result: Result<Attachment, String> },
    /// Take a file out of the tray (its ×, or ⌫ in an empty field).
    Unattach(DraftId),
    /// Ask in a new chat, whatever the current one is doing (⇥ or "Ask AI" from root search).
    /// Leading `@server` words scope it (see [`ask`]).
    AskFresh { text: String, now_ms: u64 },
    /// A new, empty chat that asks with only `scope`'s MCP servers ("Ask Linear" with nothing
    /// typed). An empty chat already scoped so is kept.
    Scope { scope: Vec<String>, now_ms: u64 },
    /// Someone wants the MCP servers (an `@` typed in root search): ask OpenCode again.
    WantServers,
    /// OpenCode's MCP servers came in, or didn't.
    Servers(Result<Vec<McpServer>, String>),
    /// The chat's new session exists (sent before its question is posted, so the session's
    /// events always find it).
    SessionCreated { chat: rycast_ai::chat::ChatId, session: String },
    /// Chat `chat`'s question was posted, or wasn't.
    Sent { chat: rycast_ai::chat::ChatId, result: Result<(), String> },
    /// OpenCode didn't take an answer to its permission request or question in `session`.
    Unanswered { session: String, error: String },
    /// Something happened in some session (a chat's, showing or in the background, or a
    /// headless question's).
    Stream(SessionEvent),
    /// Stop the chat showing (⌘.).
    Stop,
    /// Stop chat `chat`, showing or in the background (Chat History's ⌘K, `rycast ai stop CHAT`).
    StopChat(rycast_ai::chat::ChatId),
    /// Show a chat running in the background: `chat`, or the one most in need of a look (⌘J).
    Focus(Option<rycast_ai::chat::ChatId>),
    Decide(Decision),
    New { now_ms: u64 },
    /// Ask the last question again.
    Regenerate { now_ms: u64 },
    /// Make this chat the current one (Chat History), or say why it couldn't be read.
    Resume(Result<Box<Chat>, String>),
    Bridge(AiBridge),
    /// OpenCode's model list came in, or didn't.
    Models(Result<Catalog, String>),
    /// Ask with this model from the next question on (⌘P, `rycast ai model`).
    PickModel(Pick),
    /// Ask `prompt` headless; `reply` gets the whole answer.
    AskHeadless { prompt: String, reply: Responder },
    /// A headless question's session exists (sent before its question is posted).
    HeadlessCreated { id: AskId, session: String },
    /// A headless question was posted, or wasn't (or its session couldn't be made).
    HeadlessSent { id: AskId, result: Result<(), String> },
    /// The event stream (re)opened: events may have been missed.
    Resync,
    /// OpenCode's stored copy of an answer came in, or couldn't be read.
    CaughtUp { whom: Whom, result: Result<Snapshot, String> },
    /// The service stopped answering at its address and none took its place.
    Lost(Unavailable),
    /// An answer to the question OpenCode is asking.
    Answer(Input),
    /// Close the question without answering it.
    Dismiss,
}

pub enum Effect {
    /// Find or start the service off the UI thread.
    Connect,
    /// Point the event stream and the tool bridge at this service (starting them the first time).
    Attach(Server),
    /// Create the session if there is none, then post the question. With `model`, the session
    /// is created with it, or switched to it first.
    /// A new session gets only `scope`'s MCP servers (all of them when it's empty).
    Send { server: Server, out: Outgoing },
    /// Keep Rycast's copy of a pasted file off the UI thread; [`Event::Prepared`] follows.
    Prepare { id: DraftId, from: Pasted },
    /// Delete Rycast's copy of a file taken out of the tray.
    Discard(Attachment),
    Interrupt { server: Server, session: String },
    Reply { server: Server, session: String, request: String, decision: Decision },
    /// Answer a form.
    ReplyForm { server: Server, session: String, form: String, answer: serde_json::Value },
    /// Cancel a form; with `message`, the model reads it and goes on.
    CancelForm { server: Server, session: String, form: String, message: Option<String> },
    /// Read a session's stored answer; [`Event::CaughtUp`] follows.
    CatchUp { server: Server, session: String, whom: Whom },
    /// Save this copy of a chat (the one showing or one in the background) and the index.
    Save(Box<Chat>),
    /// A chat in the background needs the user, or ended.
    Notice(Notice),
    Toast(String),
    /// Ask OpenCode for its models.
    LoadModels(Server),
    /// Ask OpenCode for its MCP servers.
    LoadServers(Server),
    /// The server list changed: republish the "Ask …" rows and cache the list.
    ShowServers,
    /// Keep the pick across launches.
    SavePick,
    /// The ⌘P menu changed (its models or its pick).
    ShowModels,
    /// Create a headless question's session (with `model`, if known), then post it.
    SendHeadless { server: Server, id: AskId, model: Option<ModelRef>, prompt: String },
    /// Answer whoever asked a headless question.
    Settle { reply: Responder, result: Result<String, String> },
}

/// Quick AI's one transition function.
pub fn step(m: &mut Machine, ev: Event) -> Vec<Effect> {
    match ev {
        Event::Show => match &m.service {
            Service::Unknown => {
                m.service = Service::Connecting;
                vec![Effect::Connect]
            }
            // Models come and go as the user sets providers up in OpenCode: ask again each time.
            Service::Ready(server) => {
                let server = server.clone();
                let mut effects = load_models(m, server.clone());
                effects.extend(load_servers(m, server));
                effects
            }
            Service::Connecting | Service::Unavailable(_) => vec![],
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
            effects.extend(load_models(m, server.clone()));
            effects.extend(load_servers(m, server.clone()));
            let model = m.wanted();
            for (id, h) in m.asks.iter_mut() {
                if let Asking::Queued { prompt } = std::mem::replace(&mut h.asking, Asking::Creating) {
                    effects.push(Effect::SendHeadless { server: server.clone(), id: *id, model: model.clone(), prompt });
                }
            }
            effects.extend(send_queued(m, &server));
            effects.extend(crate::background::each(m, |m| send_queued(m, &server)));
            effects
        }
        Event::Connected(Err(why)) => {
            let message = why.message();
            m.service = Service::Unavailable(why);
            let queued: Vec<AskId> = m.asks.iter().filter(|(_, h)| matches!(h.asking, Asking::Queued { .. })).map(|(id, _)| *id).collect();
            let mut effects: Vec<Effect> = queued.into_iter().filter_map(|id| crate::headless::settle(m, id, Err(message.clone()))).collect();
            let fail = |m: &mut Machine| match m.run {
                Run::Queued { .. } => {
                    m.run = Run::Idle;
                    end(m, End::Failed(message.clone()))
                }
                _ => vec![],
            };
            effects.extend(fail(m));
            effects.extend(crate::background::each(m, fail));
            effects
        }
        Event::Ask { text, now_ms } => {
            if m.tray.iter().any(|d| matches!(d, Draft::Preparing { .. })) {
                return vec![Effect::Toast("Still adding the files…".into())];
            }
            if m.busy() {
                return vec![Effect::Toast(BUSY.into())];
            }
            let files = take_tray(m);
            ask(m, text, files, now_ms)
        }
        Event::Attach(pasted) => {
            let mut effects = Vec::new();
            for (name, from) in pasted {
                let id = DraftId(m.next_draft);
                m.next_draft += 1;
                m.tray.push(Draft::Preparing { id, name });
                effects.push(Effect::Prepare { id, from });
            }
            effects
        }
        Event::Prepared { id, result } => match (m.tray.iter().position(|d| d.id() == id), result) {
            (Some(n), Ok(file)) => {
                m.tray[n] = Draft::Ready { id, file };
                vec![]
            }
            (Some(n), Err(e)) => {
                m.tray.remove(n);
                vec![Effect::Toast(e)]
            }
            // Taken out while it was being prepared: drop the copy.
            (None, Ok(file)) => vec![Effect::Discard(file)],
            (None, Err(_)) => vec![],
        },
        Event::Unattach(id) => match m.tray.iter().position(|d| d.id() == id).map(|n| m.tray.remove(n)) {
            Some(Draft::Ready { file, .. }) => vec![Effect::Discard(file)],
            Some(Draft::Preparing { .. }) | None => vec![],
        },
        Event::AskFresh { text, now_ms } => {
            let mut effects = crate::background::fresh(m, now_ms);
            effects.extend(ask(m, text, Vec::new(), now_ms));
            effects
        }
        Event::Scope { scope, now_ms } => {
            let mut effects = Vec::new();
            if m.busy() || !m.chat.turns.is_empty() || m.chat.session.is_some() || m.chat.scope != scope {
                let mut chat = Chat::new(now_ms);
                chat.scope = scope;
                effects = crate::background::replace(m, Live { chat, run: Run::Idle, stream: Stream::Whole });
            }
            effects.push(save(m));
            effects
        }
        Event::WantServers => match &m.service {
            Service::Ready(server) if !matches!(m.servers, Servers::Loading(_)) => {
                let server = server.clone();
                load_servers(m, server)
            }
            Service::Unknown | Service::Unavailable(_) => {
                m.service = Service::Connecting;
                vec![Effect::Connect]
            }
            Service::Ready(_) | Service::Connecting => vec![],
        },
        Event::Servers(Ok(list)) => {
            let changed = m.servers.list() != list.as_slice();
            m.servers = Servers::Loaded(list);
            if changed { vec![Effect::ShowServers] } else { vec![] }
        }
        Event::Servers(Err(error)) => {
            let list = m.servers.take();
            m.servers = Servers::Failed { list, error };
            vec![]
        }
        Event::SessionCreated { chat, session } => match crate::background::find(m, |c| c.id == chat) {
            Some(at) => crate::background::on(m, at, |m| {
                m.chat.session = Some(session);
                vec![save(m)]
            }),
            None => vec![],
        },
        Event::Sent { chat, result } => match crate::background::find(m, |c| c.id == chat) {
            Some(at) => crate::background::on(m, at, |m| sent(m, result)),
            None => vec![],
        },
        Event::Unanswered { session, error } => match crate::background::find(m, |c| c.session.as_deref() == Some(session.as_str())) {
            Some(at) => crate::background::on(m, at, |m| sent(m, Err(error))),
            None => vec![],
        },
        Event::Stream(se) if crate::headless::of(m, &se.session).is_some() => crate::headless::event(m, se),
        Event::Stream(se) => match crate::background::find(m, |c| c.session.as_deref() == Some(se.session.as_str())) {
            Some(at) => crate::background::on(m, at, |m| if m.busy() { session_event(m, se.event) } else { vec![] }),
            None => vec![],
        },
        Event::Stop => stop(m),
        Event::StopChat(chat) => match crate::background::find(m, |c| c.id == chat) {
            Some(Where::Showing) => stop(m),
            Some(Where::Background(i)) => crate::background::stop(m, i),
            None => vec![],
        },
        Event::Focus(chat) => {
            let i = match chat {
                Some(id) => m.background.iter().position(|l| l.chat.id == id),
                None => crate::background::next(m),
            };
            match i {
                Some(i) => crate::background::focus(m, i),
                None => vec![Effect::Toast("No other chats are running".into())],
            }
        }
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
            let effects = crate::background::fresh(m, now_ms);
            if effects.is_empty() { vec![Effect::Toast("New chat".into())] } else { effects }
        }
        Event::Regenerate { now_ms } => {
            if m.busy() {
                return vec![Effect::Toast(BUSY.into())];
            }
            let Some(turn) = m.chat.turns.pop() else { return vec![Effect::Toast("Nothing to ask again".into())] };
            ask(m, turn.prompt, turn.files, now_ms)
        }
        Event::Resume(Err(why)) => vec![Effect::Toast(why)],
        Event::Resume(Ok(chat)) => match crate::background::find(m, |c| c.id == chat.id) {
            Some(Where::Showing) => vec![],
            Some(Where::Background(i)) => crate::background::focus(m, i),
            None => {
                let last_ms = chat.updated_ms;
                let effects = crate::background::replace(m, Live { chat: *chat, run: Run::Idle, stream: Stream::Whole });
                m.last_ms = last_ms;
                effects
            }
        },
        Event::Bridge(bridge) => {
            m.bridge = bridge;
            vec![]
        }
        Event::Models(Ok(catalog)) => {
            m.models = Models::Loaded(catalog);
            vec![Effect::ShowModels]
        }
        Event::Models(Err(e)) => match m.models {
            Models::Loaded(_) => vec![],
            _ => {
                m.models = Models::Failed(e);
                vec![Effect::ShowModels]
            }
        },
        Event::PickModel(pick) => {
            if pick == m.pick {
                return vec![];
            }
            m.pick = pick;
            vec![Effect::SavePick, Effect::ShowModels]
        }
        Event::AskHeadless { prompt, reply } => {
            let id = AskId(m.next_ask);
            m.next_ask += 1;
            let prompt = prompt.trim().to_owned();
            if prompt.is_empty() {
                return vec![Effect::Settle { reply, result: Err("nothing to ask".into()) }];
            }
            match &m.service {
                Service::Ready(server) => {
                    let server = server.clone();
                    m.asks.insert(id, Headless { asking: Asking::Creating, reply });
                    vec![Effect::SendHeadless { server, id, model: m.wanted(), prompt }]
                }
                Service::Connecting => {
                    m.asks.insert(id, Headless { asking: Asking::Queued { prompt }, reply });
                    vec![]
                }
                Service::Unknown | Service::Unavailable(_) => {
                    m.service = Service::Connecting;
                    m.asks.insert(id, Headless { asking: Asking::Queued { prompt }, reply });
                    vec![Effect::Connect]
                }
            }
        }
        Event::HeadlessCreated { id, session } => {
            if let Some(h) = m.asks.get_mut(&id)
                && let Asking::Creating = h.asking
            {
                h.asking = Asking::Answering { session, text: String::new() };
            }
            vec![]
        }
        Event::HeadlessSent { result: Ok(()), .. } => vec![],
        Event::HeadlessSent { id, result: Err(e) } => crate::headless::settle(m, id, Err(e)).into_iter().collect(),
        Event::Resync => crate::catchup::resync(m),
        Event::CaughtUp { whom, result } => crate::catchup::caught_up(m, whom, result),
        Event::Lost(why) => crate::catchup::lost(m, why),
        Event::Answer(input) => crate::asked::answer(m, input),
        Event::Dismiss => crate::asked::dismiss(m),
    }
}

/// Asks OpenCode for its models; a list already in stays while the new one comes.
fn load_models(m: &mut Machine, server: Server) -> Vec<Effect> {
    if !matches!(m.models, Models::Loaded(_)) {
        m.models = Models::Loading;
    }
    vec![Effect::LoadModels(server)]
}

/// Asks OpenCode for its MCP servers; the list known stays while the new one comes.
fn load_servers(m: &mut Machine, server: Server) -> Vec<Effect> {
    let list = m.servers.take();
    m.servers = Servers::Loading(list);
    vec![Effect::LoadServers(server)]
}

/// The model to set the chat's session to before its next question, `None` when it has it
/// already (or the list isn't in and nothing was picked). A chat resumed from history, or one
/// whose session began before ⌘P changed the pick, is switched here.
fn model_change(m: &mut Machine) -> Option<ModelRef> {
    let want = m.wanted()?;
    if m.chat.model.as_ref() == Some(&want) {
        return None;
    }
    m.chat.model = Some(want.clone());
    Some(want)
}

/// Asks `text` in the current chat. In a chat that hasn't begun, leading `@server` words name
/// the MCP servers it asks with (Raycast's `@` mentions): they scope the chat's session and
/// aren't sent. A mention alone scopes the chat and asks nothing.
fn ask(m: &mut Machine, text: String, files: Vec<Attachment>, now_ms: u64) -> Vec<Effect> {
    let mut text = text.trim().to_owned();
    if m.chat.turns.is_empty() && m.chat.session.is_none() {
        let (scope, rest) = servers::mentions(&text, m.servers.list());
        if !scope.is_empty() {
            for name in scope {
                if !m.chat.scope.contains(&name) {
                    m.chat.scope.push(name);
                }
            }
            text = rest.to_owned();
        }
    }
    if text.is_empty() && files.is_empty() {
        return vec![];
    }
    if m.busy() {
        return vec![Effect::Toast(BUSY.into())];
    }
    m.chat.ask_with(&text, files.clone(), now_ms);
    m.last_ms = now_ms;
    m.stream = Stream::Whole;
    let question = Question { text, files };
    match &m.service {
        Service::Ready(server) => {
            let server = server.clone();
            m.run = Run::Sending;
            let model = model_change(m);
            vec![Effect::Send { server, out: Outgoing { chat: m.chat.id.clone(), title: m.chat.title.clone(), session: m.chat.session.clone(), model, scope: m.chat.scope.clone(), question } }, save(m)]
        }
        Service::Connecting => {
            m.run = Run::Queued { question };
            vec![save(m)]
        }
        Service::Unknown | Service::Unavailable(_) => {
            m.service = Service::Connecting;
            m.run = Run::Queued { question };
            vec![Effect::Connect, save(m)]
        }
    }
}

/// Empties the tray into a question: the files it held, in order (none are still preparing).
fn take_tray(m: &mut Machine) -> Vec<Attachment> {
    std::mem::take(&mut m.tray)
        .into_iter()
        .filter_map(|d| match d {
            Draft::Ready { file, .. } => Some(file),
            Draft::Preparing { .. } => None,
        })
        .collect()
}

fn session_event(m: &mut Machine, ev: AiEvent) -> Vec<Effect> {
    let Some(reply) = m.chat.last_reply() else { return vec![] };
    match ev {
        AiEvent::Started | AiEvent::Thinking => {}
        AiEvent::Text(delta) => reply.push_text(&delta),
        AiEvent::ToolStarted { call, name } => reply.tool_started(&call, &name),
        AiEvent::ToolCalled { call, input } => {
            if let Some(code) = input.get("code").and_then(serde_json::Value::as_str) {
                reply.tool_code(&call, code);
            }
        }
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
        AiEvent::Form(form) => {
            if let Run::Answering | Run::Sending = m.run {
                return crate::asked::start_in_chat(m, form);
            }
            return vec![];
        }
        // Answered here, in another OpenCode client, or cancelled by the run stopping.
        AiEvent::FormSettled { form } => {
            if matches!(&m.run, Run::Asked(a) if a.form.id == form) {
                m.run = Run::Answering;
            }
            return vec![];
        }
        AiEvent::Finished(outcome) => {
            m.run = Run::Idle;
            let mut effects = end(
                m,
                match outcome {
                    Outcome::Succeeded => End::Done,
                    Outcome::Failed(e) => End::Failed(e),
                    Outcome::Interrupted => End::Stopped,
                },
            );
            // The stream dropped while it answered: fill what it missed from the stored copy.
            if let (Stream::Gapped, Service::Ready(server), Some(session)) = (m.stream, &m.service, &m.chat.session) {
                effects.push(Effect::CatchUp { server: server.clone(), session: session.clone(), whom: crate::catchup::chat_turn(m) });
            }
            return effects;
        }
    }
    if let Run::Sending = m.run {
        m.run = Run::Answering;
    }
    vec![]
}

/// Sends the chat's question asked before the service was found.
fn send_queued(m: &mut Machine, server: &Server) -> Vec<Effect> {
    let Run::Queued { question } = std::mem::replace(&mut m.run, Run::Idle) else { return vec![] };
    m.run = Run::Sending;
    let model = model_change(m);
    vec![Effect::Send { server: server.clone(), out: Outgoing { chat: m.chat.id.clone(), title: m.chat.title.clone(), session: m.chat.session.clone(), model, scope: m.chat.scope.clone(), question } }]
}

/// The chat's question was posted (or an answer to OpenCode's ask wasn't taken).
fn sent(m: &mut Machine, result: Result<(), String>) -> Vec<Effect> {
    match (result, &m.run) {
        (Ok(()), Run::Sending) => {
            m.run = Run::Answering;
            vec![]
        }
        (Err(e), Run::Sending | Run::Answering) => {
            m.run = Run::Idle;
            end(m, End::Failed(e))
        }
        _ => vec![],
    }
}

/// Stops whatever is in flight. The run reads as stopped at once; the session's own
/// "interrupted" event, when it lands, finds nothing in flight.
pub(crate) fn stop(m: &mut Machine) -> Vec<Effect> {
    let was = std::mem::replace(&mut m.run, Run::Idle);
    let mut effects = match (&was, &m.service, &m.chat.session) {
        (Run::Sending | Run::Answering | Run::Approving { .. } | Run::Asked(_), Service::Ready(server), Some(session)) => {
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
pub(crate) fn end(m: &mut Machine, how: End) -> Vec<Effect> {
    if let Some(reply) = m.chat.last_reply()
        && reply.end == End::Open
    {
        reply.end(how);
    }
    vec![save(m)]
}

/// Saves the chat showing as it stands.
pub(crate) fn save(m: &Machine) -> Effect {
    Effect::Save(Box::new(m.chat.clone()))
}
