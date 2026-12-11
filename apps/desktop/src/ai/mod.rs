//! Quick AI: ask from the launcher and read the answer stream in, follow up in the same chat,
//! paste or copy the answer. Every question goes to the user's local OpenCode service (the one
//! OpenCode's desktop app runs, or `opencode serve --service`), in a session of Rycast's own
//! folder, with the user's default agent and the model picked with ⌘P. Rycast's control commands are offered to
//! that session as MCP tools (`tools.rycast.*` in Code Mode), so a question can also do things:
//! "open Safari and bind ⌥S to it" runs `search`, `run` and `hotkeys_bind`.
//!
//! After Tinycast's Quick AI (`Tinycast/Features/AI/`): ⇥ in root search asks the query (empty
//! ⇥ just opens it), ↵ sends, ⌘↵ pastes the last answer into the app in front, and a summon
//! more than 5 minutes after the last question starts a new chat
//! (`AIConversationOpenPolicy.swift`). Unlike Tinycast, Rycast adds no approvals of its own:
//! only OpenCode's own permission requests show, as a card (↵ once, ⌘↵ always, esc deny).
//!
//! - [`machine`]: the service and the run, an explicit state machine.
//! - [`workers`]: everything that blocks (finding the service, requests, the event stream, the
//!   tool bridge), off the UI thread, reporting through the inbox.
//! - [`history`]: the chats on disk and the Chat History view.
//! - [`picker`]: the ⌘P model menu, from OpenCode's model list.
//! - [`servers`]: "Ask Linear" and `@linear`: a chat with only one MCP server's tools.
//! - [`view`]: the transcript, the approval card, keys and ⌘K actions.

pub mod bridge;
pub mod history;
pub mod machine;
pub mod picker;
pub mod saved;
pub mod servers;
mod skill;
mod status;
pub mod view;
mod workers;

use rune::{TextEdit, Tx};
use rycast_ai::chat::{self, ChatId, Entry, Resume};
use rycast_ai::opencode::Decision;
use rycast_control::proto::{AiAction, AiDecision, AiReport, AiState, ChatInfo, ToolInfo, TurnEnd, TurnInfo};
use rycast_control::{ErrorCode, Reply};
use rycast_kernel::{CommandEntry, Feature, KernelBuilder, Slot};

use crate::App;
use crate::launcher::views::{Frame, Source};
use machine::{Effect, Event, Machine, Run, Service};

pub static AI: Slot<Ai> = Slot::new();

/// Quick AI's kernel ids (`cmd:ai.quick`, `cmd:ai.history`).
pub const QUICK: &str = "ai.quick";
pub const HISTORY: &str = "ai.history";

pub struct AiFeature;

impl Feature<App> for AiFeature {
    fn id(&self) -> &'static str {
        "ai"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.register_slot(&AI);
        b.add_command(
            CommandEntry::new(QUICK, "Quick AI", |s: &mut App, tx| open(s, None, tx)).keywords(&["ask", "chat", "opencode", "assistant", "llm", "gpt", "claude"]).glyph("✦").stays_open(),
        );
        b.add_command(CommandEntry::new(HISTORY, "AI Chat History", |s: &mut App, tx| history::open(s, tx)).keywords(&["ask", "chats", "opencode", "previous"]).glyph("✦").stays_open());
    }
}

pub struct Ai {
    pub m: Machine,
    /// Every chat, newest first (the index; each chat's turns load when it opens).
    pub chats: Vec<Entry>,
    /// The ↓ button's opacity: 1 while the transcript's newest line is out of sight (set as
    /// it scrolls, without a rebuild).
    pub away: rune::Live<f32>,
    /// The long questions shown in full ("Show more"), by chat and turn.
    unfolded: Vec<(ChatId, usize)>,
    workers: workers::Workers,
    /// The OpenCode session `MCP.Call` runs tools in.
    pub calls: bridge::Shared,
}

impl Ai {
    /// Whether turn `i`'s question shows in full.
    pub fn unfolded(&self, i: usize) -> bool {
        self.unfolded.iter().any(|(c, t)| *c == self.m.chat.id && *t == i)
    }
}

/// Shows turn `i`'s long question in full, or folds it again.
pub fn unfold(s: &mut App, i: usize) {
    let ai = state_mut(s);
    let at = (ai.m.chat.id.clone(), i);
    match ai.unfolded.iter().position(|u| *u == at) {
        Some(n) => {
            ai.unfolded.remove(n);
        }
        None => ai.unfolded.push(at),
    }
}

impl Default for Ai {
    fn default() -> Self {
        Self { m: Machine::new(rycast_platform::wall_ms()), chats: Vec::new(), away: rune::Live::new(0.0), unfolded: Vec::new(), workers: workers::Workers::default(), calls: bridge::Shared::default() }
    }
}

/// Where an action came from: the CLI gets answers, the panel gets views and toasts.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Via {
    Panel,
    Cli,
}

pub fn state(s: &App) -> &Ai {
    s.kernel.slots.get(&AI)
}

fn state_mut(s: &mut App) -> &mut Ai {
    s.kernel.slots.get_mut(&AI)
}

/// Reads the chat index at startup (one small file).
pub fn load(s: &mut App) {
    let chats = history::store(s).read(&chat::CHATS);
    state_mut(s).chats = chats;
    picker::load(s);
    servers::load(s);
}

/// Whether Quick AI's view is the one showing.
pub fn showing(s: &App) -> bool {
    !matches!(s.launcher.phase, crate::launcher::Phase::Hidden) && s.launcher.stack.last().is_some_and(|f| f.source == Source::Ai)
}

/// Shows Quick AI (summoning the launcher if it's hidden), with `draft` in the composer.
pub fn open(s: &mut App, draft: Option<String>, tx: &mut Tx) {
    use crate::launcher::{Event as LauncherEvent, Phase as LauncherPhase, view};
    if matches!(s.launcher.phase, LauncherPhase::Hidden) {
        view::dispatch(s, LauncherEvent::Summon, tx);
    }
    // A summon long after the last question starts a new chat; one still answering is kept.
    let now = rycast_platform::wall_ms();
    let ai = state_mut(s);
    if !ai.m.chat.turns.is_empty() && chat::on_summon(ai.m.last_ms, now, ai.m.busy()) == Resume::Fresh {
        ai.m.chat = rycast_ai::chat::Chat::new(now);
    }
    if !showing(s) {
        let picked = match s.launcher.phase {
            LauncherPhase::Open { picked } | LauncherPhase::Actions { row: picked, .. } | LauncherPhase::Dropdown { row: picked, .. } => picked,
            _ => 0,
        };
        let saved = s.launcher.query.text.clone();
        s.launcher.stack.push(Frame::ai(saved, picked));
        s.launcher.query.clear();
        s.launcher.query.focused = true;
        view::dispatch(s, LauncherEvent::Pushed, tx);
        picker::show(s);
    }
    if let Some(text) = draft {
        let mut query = TextEdit::new(&text);
        query.set_caret(text.len());
        query.focused = true;
        s.launcher.query = query;
    }
    dispatch(s, Event::Show);
}

/// ⇥ (or the "Ask AI" row) in root search: asks `query` in a new chat, however recent the last
/// one is (Ryan, Dec 9: a question typed in root search is a new conversation; ⌘Y gets back to
/// the old one). Empty, it just opens Quick AI, where the 5-minute rule decides which chat shows.
/// "@linear what's blocking me" asks with only Linear's tools; "@linear" alone opens a new
/// chat that will.
pub fn from_root(s: &mut App, query: &str, tx: &mut Tx) {
    open(s, None, tx);
    let now_ms = rycast_platform::wall_ms();
    let (scope, rest) = rycast_ai::servers::mentions(query, state(s).m.servers.list());
    if !scope.is_empty() && rest.trim().is_empty() {
        dispatch(s, Event::Scope { scope, now_ms });
    } else if !query.trim().is_empty() {
        dispatch(s, Event::AskFresh { text: query.to_owned(), now_ms });
    }
}

/// ↵ in Quick AI: asks what's in the composer (or tries the service again).
pub fn submit(s: &mut App) {
    let text = s.launcher.query.text.trim().to_owned();
    if text.is_empty() {
        dispatch(s, Event::Retry);
        return;
    }
    if state(s).m.busy() {
        crate::plugin_host::toast(s, "Still answering: ⌘. stops it".into());
        return;
    }
    s.launcher.query.clear();
    let now_ms = rycast_platform::wall_ms();
    dispatch(s, Event::Ask { text, now_ms });
}

/// A Quick AI action from ⌘K, a key or `rycast ai`.
pub fn act(s: &mut App, action: AiAction, via: Via, tx: &mut Tx) -> Reply {
    let now_ms = rycast_platform::wall_ms();
    match action {
        AiAction::Open { prompt: Some(text), ask: true } => {
            from_root(s, &text, tx);
            Reply::done("asked in a new chat")
        }
        AiAction::Open { prompt, .. } => {
            open(s, prompt, tx);
            Reply::done("quick ai open")
        }
        AiAction::Stop => {
            if !state(s).m.busy() {
                return Reply::unchanged("nothing to stop");
            }
            dispatch(s, Event::Stop);
            Reply::done("stopped")
        }
        AiAction::New => {
            dispatch(s, Event::New { now_ms });
            Reply::done("new chat")
        }
        AiAction::Regenerate => {
            dispatch(s, Event::Regenerate { now_ms });
            Reply::done("asking again")
        }
        AiAction::Allow { decision } => {
            if !matches!(state(s).m.run, Run::Approving { .. }) {
                return Reply::error(ErrorCode::Busy, "OpenCode isn't asking for anything");
            }
            let decision = match decision {
                AiDecision::Once => Decision::Once,
                AiDecision::Always => Decision::Always,
                AiDecision::Deny => Decision::Reject,
            };
            dispatch(s, Event::Decide(decision));
            Reply::done("answered")
        }
        AiAction::Copy { turn } => match turn.map_or_else(|| state(s).m.chat.last_answer(), |n| n.checked_sub(1).and_then(|i| state(s).m.chat.answer(i))) {
            Some(text) => {
                crate::shell::copy(s, text);
                crate::plugin_host::toast(s, "Answer copied".into());
                Reply::done("copied")
            }
            None => nothing(s, via, "There's no answer to copy yet"),
        },
        AiAction::Paste => match state(s).m.chat.last_answer() {
            Some(text) => {
                crate::shell::paste(s, text, tx);
                Reply::done("pasted")
            }
            None => nothing(s, via, "There's no answer to paste yet"),
        },
        AiAction::History => {
            if via == Via::Panel {
                history::open(s, tx);
            }
            Reply::Chats { chats: state(s).chats.iter().map(|e| ChatInfo { id: e.id.to_string(), title: e.title.clone(), updated_ms: e.updated_ms, turns: e.turns }).collect() }
        }
        AiAction::Show { chat } => match chat {
            None => report(s),
            Some(id) if id == state(s).m.chat.id.0 => report(s),
            Some(id) => match history::read(s, &id) {
                Some(c) => Reply::Ai(Box::new(AiReport { chat: Some(info(&c)), turns: turns(&c), ..base_report(s) })),
                None => Reply::error(ErrorCode::NotFound, format!("no chat {id}")),
            },
        },
        AiAction::Resume { chat } => {
            if !state(s).chats.iter().any(|e| e.id.0 == chat) {
                return Reply::error(ErrorCode::NotFound, format!("no chat {chat}"));
            }
            history::resume(s, &chat, tx);
            Reply::done("resuming")
        }
        AiAction::Delete { chat } => history::delete(s, chat.as_deref()),
        AiAction::Status => Reply::Ai(Box::new(AiReport { chat: Some(info(&state(s).m.chat)), ..base_report(s) })),
        AiAction::Models => picker::list(s),
        AiAction::Model { model } => picker::pick(s, &model),
        AiAction::Servers => servers::list(s),
        AiAction::Save { turn, title } => saved::save(s, turn, title, tx),
        AiAction::Tools => Reply::Tools {
            tools: rycast_control::table::COMMANDS
                .iter()
                .map(|d| ToolInfo { name: rycast_control::tools::tool_name(d.name), policy: d.ai, description: rycast_control::tools::description(d).to_owned() })
                .collect(),
        },
    }
}

fn nothing(s: &mut App, via: Via, message: &str) -> Reply {
    if via == Via::Panel {
        crate::plugin_host::toast(s, message.into());
    }
    Reply::error(ErrorCode::NotFound, message.to_lowercase())
}

/// `ai.ask`: asks `prompt` in a session of its own that never shows, and answers `reply` with
/// the whole answer once it's done (plugins' `Rycast.Run("ai.ask")`, `rycast ai ask`).
pub fn ask_headless(s: &mut App, prompt: String, reply: rycast_control::transport::Responder) {
    dispatch(s, Event::AskHeadless { prompt, reply });
}

/// Where Quick AI is, as `rycast ai status` and `rycast ai show` report it.
pub fn ai_state(m: &Machine) -> AiState {
    match (&m.service, &m.run) {
        (_, Run::Approving { .. }) => AiState::Approving,
        (_, Run::Answering) => AiState::Answering,
        (_, Run::Sending) => AiState::Sending,
        (Service::Connecting | Service::Unknown, Run::Queued { .. }) | (Service::Connecting, Run::Idle) => AiState::Connecting,
        (Service::Unavailable(_), _) => AiState::Unavailable,
        _ if m.chat.turns.last().is_some_and(|t| matches!(t.reply.end, rycast_ai::chat::End::Failed(_))) => AiState::Failed,
        _ => AiState::Idle,
    }
}

fn base_report(s: &App) -> AiReport {
    let m = &state(s).m;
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
        Run::Approving { ask } => Some(view::asking(ask)),
        _ => None,
    };
    let model = m.wanted().map(|x| x.to_string());
    AiReport { state: ai_state(m), message, service, bridge: m.bridge, chat: None, model, turns: Vec::new(), permission }
}

fn report(s: &App) -> Reply {
    let c = &state(s).m.chat;
    Reply::Ai(Box::new(AiReport { chat: Some(info(c)), turns: turns(c), ..base_report(s) }))
}

fn info(c: &rycast_ai::chat::Chat) -> ChatInfo {
    ChatInfo { id: c.id.to_string(), title: c.title.clone(), updated_ms: c.updated_ms, turns: c.turns.len() }
}

fn turns(c: &rycast_ai::chat::Chat) -> Vec<TurnInfo> {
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

/// A chat that used Rycast's tools and is waiting on OpenCode's permission request, without a
/// service (`--scene ai`): what a user sees mid-answer.
pub fn scene(s: &mut App) {
    use rycast_ai::chat::{Chat, End};
    use rycast_ai::opencode::PermissionAsk;
    let now = rycast_platform::wall_ms();
    let mut chat = Chat::new(now);
    chat.ask("How do I bind a hotkey to Safari?", now);
    if let Some(r) = chat.last_reply() {
        r.push_text("## Two ways\n\n1. In Rycast, search for **Safari**, press ⌘K and pick *Set Hotkey…*, then press the chord.\n2. Or from a terminal:\n\n```sh\nrycast hotkeys bind app:Safari alt+s\n```\n\n| Way | Needs |\n| --- | --- |\n| ⌘K | the launcher |\n| `rycast` CLI | a shell |\n\nSee [the CLI docs](https://github.com/ryanmiville/rycast/blob/main/docs/cli.md) for every command.");
        r.end(End::Done);
    }
    chat.ask("Bind ⌥S to Safari", now);
    if let Some(r) = chat.last_reply() {
        r.push_text("I'll find Safari first.");
        r.tool_started("call_1", "rycast_search");
        r.tool_ended("call_1", false);
    }
    let ai = state_mut(s);
    ai.m.chat = chat;
    ai.m.last_ms = now;
    ai.m.run = Run::Approving { ask: PermissionAsk { request: "per_scene".into(), action: "rycast_hotkeys_bind".into(), resources: vec!["app:Safari → alt+s".into()], message: None } };
    use rycast_ai::models::{Catalog, Model, ModelRef};
    let model = |provider: &str, id: &str, name: &str, provider_name: &str| Model { model: ModelRef { provider: provider.into(), id: id.into() }, name: name.into(), provider_name: provider_name.into() };
    let default = ModelRef { provider: "anthropic".into(), id: "claude-sonnet-4-5".into() };
    state_mut(s).m.models = machine::Models::Loaded(Catalog {
        models: vec![
            model("anthropic", "claude-opus-4-5", "Claude Opus 4.5", "Anthropic"),
            model("anthropic", "claude-sonnet-4-5", "Claude Sonnet 4.5", "Anthropic"),
            model("openai", "gpt-5.1", "GPT-5.1", "OpenAI"),
        ],
        default: Some(default),
    });
    s.launcher.stack.push(Frame::ai(String::new(), 0));
    picker::show(s);
    s.launcher.phase = crate::launcher::Phase::Open { picked: 0 };
}

/// Feeds the machine and runs its effects.
pub fn dispatch(s: &mut App, ev: Event) {
    for effect in machine::step(&mut state_mut(s).m, ev) {
        match effect {
            Effect::Connect => workers::connect(s),
            Effect::Attach(server) => workers::attach(s, server),
            Effect::Send { server, chat, session, model, scope, text } => workers::send(s, server, chat, session, model, scope, text),
            Effect::Interrupt { server, session } => workers::interrupt(s, server, session),
            Effect::Reply { server, session, request, decision } => workers::reply(s, server, session, request, decision),
            Effect::Save => history::save(s),
            Effect::Toast(message) => crate::plugin_host::toast(s, message),
            Effect::SendHeadless { server, id, model, prompt } => workers::send_headless(s, server, id, model, prompt),
            Effect::LoadModels(server) => workers::load_models(s, server),
            Effect::LoadServers(server) => workers::load_servers(s, server),
            Effect::ShowServers => servers::show(s),
            Effect::SavePick => picker::save(s),
            Effect::ShowModels => picker::show(s),
            Effect::Settle { reply, result } => reply.respond(match result {
                Ok(text) => Reply::Answer { text },
                Err(e) => Reply::error(ErrorCode::Failed, e),
            }),
        }
    }
}
