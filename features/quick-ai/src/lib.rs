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
//! only OpenCode's own permission requests show, as a card (↵ once, ⌘↵ always, esc deny), and
//! the questions it asks the user (its `question` tool, MCP forms), as a card of options
//! (1–9 or a click picks, a typed answer goes in the composer, esc dismisses).
//!
//! - [`machine`]: the service and the run, an explicit state machine; [`background`] is its
//!   part for chats that keep answering while another shows; [`asked`] is its part for
//!   questions OpenCode asks the user (its `question` tool, MCP forms), [`catchup`] its part for
//!   reading back what the event stream missed.
//! - [`workers`]: everything that blocks (finding the service, requests, the event stream, the
//!   tool bridge), off the UI thread, reporting back through [`Services::post`].
//! - [`chats`]: the chats on disk.
//! - [`models`]: the model questions go to, from OpenCode's model list ([`offered`], the
//!   machine's part that keeps the list current).
//! - [`servers`]: OpenCode's MCP servers, for "Ask Linear" and `@linear`.
//! - [`saved`]: Save as Command, a Code Mode program kept as a plugin command.
//! - [`bridge`]: plugins' `MCP.Call`, through the same OpenCode service.
//! - [`view`]: the transcript, the approval card, the placeholder and the footer's hints.
//! - [`report`]: what `rycast ai status` and `rycast ai show` report.
//!
//! The app reaches Quick AI through [`QuickAiHost`] (`apps/desktop/src/surfaces/quick_ai/`),
//! which also owns what belongs to the launcher: opening it on the panel's back stack, Chat
//! History, the ⌘P menu, `@` rows in root search, keys and ⌘K actions.

#![forbid(unsafe_code)]

pub mod asked;
pub mod background;
pub mod bridge;
pub mod catchup;
pub mod chats;
mod headless;
mod instructions;
pub mod machine;
pub mod models;
pub mod offered;
pub mod report;
pub mod saved;
pub mod servers;
mod skill;
mod status;
pub mod view;
mod workers;

use std::sync::Arc;

use rune::{El, Tx};
use rycast_ai::chat::{self, ChatId, Entry};
use rycast_control::proto::AiAction;
use rycast_control::transport::Responder;
use rycast_control::{Command, ErrorCode, Reply};
use rycast_ui::Palette;

use machine::{Effect, Event, Machine, Run};

/// Quick AI's kernel ids (`cmd:ai.quick`, `cmd:ai.history`).
pub const QUICK: &str = "ai.quick";
pub const HISTORY: &str = "ai.history";

/// What Quick AI needs from the app. Object-safe: everything takes `&mut dyn QuickAiHost`,
/// except the views, which are generic over the host only where Rune's callbacks need its type.
pub trait QuickAiHost {
    fn quick_ai(&self) -> &Ai;
    fn quick_ai_mut(&mut self) -> &mut Ai;
    /// Handles for work off the UI thread.
    fn services(&self) -> Services;
    /// Shows a short message in the launcher.
    fn toast(&mut self, message: String);
    /// Runs a Quick AI action from the transcript's buttons (copy an answer, answer OpenCode's
    /// permission card), as ⌘K does.
    fn act(&mut self, action: AiAction, tx: &mut Tx);
    /// A chat running in the background needs the user, or ended: say so where they'll see it.
    fn notice(&mut self, notice: background::Notice);
    /// The chat list changed: Chat History redraws if it shows.
    fn chats_changed(&mut self);
    /// OpenCode's models or the pick changed: the ⌘P menu follows.
    fn models_changed(&mut self);
    /// OpenCode's MCP servers changed: the "Ask …" commands follow.
    fn servers_changed(&mut self);
    /// An answer's Markdown, drawn as the launcher draws Markdown everywhere (its images, code
    /// blocks with a copy button); `streaming` while the answer is still coming in.
    fn markdown(&self, key: &str, md: &str, streaming: bool, p: &Palette, area: El) -> El;
    /// A pasted picture filling a `w` × `h` box (cropped to it), drawn as the launcher draws
    /// pictures (decoded off the UI thread).
    fn picture(&self, path: &std::path::Path, w: f32, h: f32, p: &Palette) -> El;
    /// A file's icon as the system draws it, `side` points square.
    fn file_icon(&self, path: &std::path::Path, side: f32, p: &Palette) -> El;
}

/// What Quick AI's background work needs, cloned for each job.
pub struct Services {
    /// Quick AI's corner of the store (`<data>/ai/`).
    pub store: rycast_store::Store,
    /// The app's data folder, where Quick AI's OpenCode folders live.
    pub data: std::path::PathBuf,
    /// Hands an event back to the UI thread, which feeds it to [`dispatch`].
    pub post: Post,
    /// Runs a control command on the UI thread, as `rycast <command>` does: Rycast's tools.
    pub control: Control,
}

/// Sends an [`Event`] to the UI thread from any thread.
pub type Post = Arc<dyn Fn(Event) + Send + Sync>;

/// Runs a control command on the UI thread from any thread; the reply comes back through the
/// responder.
pub type Control = Arc<dyn Fn(Command, Responder) + Send + Sync>;

/// Where the transcript is scrolled, as its viewport reports it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tail {
    /// The newest line is in sight.
    #[default]
    AtNewest,
    /// Scrolled up past it: the ↓ button shows.
    ScrolledUp,
}

pub struct Ai {
    pub m: Machine,
    /// Every chat, newest first (the index; each chat's turns load when it opens).
    pub chats: Vec<Entry>,
    /// Whether the transcript shows its newest line (the ↓ button shows while it doesn't).
    pub tail: Tail,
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

/// An answer to the question OpenCode is asking, from its card.
pub fn answer(h: &mut dyn QuickAiHost, input: asked::Input) {
    dispatch(h, Event::Answer(input));
}

/// Takes a file out of the composer (its ×).
pub fn unattach(h: &mut dyn QuickAiHost, id: machine::DraftId) {
    dispatch(h, Event::Unattach(id));
}

/// Shows turn `i`'s long question in full, or folds it again.
pub fn unfold(h: &mut dyn QuickAiHost, i: usize) {
    let ai = h.quick_ai_mut();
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
        Self { m: Machine::new(rycast_platform::wall_ms()), chats: Vec::new(), tail: Tail::AtNewest, unfolded: Vec::new(), workers: workers::Workers::default(), calls: bridge::Shared::default() }
    }
}

/// Where an action came from: the CLI gets answers, the panel gets views and toasts.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Via {
    Panel,
    Cli,
}

/// Reads what Quick AI keeps at startup (small files): the chat index, the model pick and the
/// MCP servers OpenCode listed last.
pub fn load(h: &mut dyn QuickAiHost) {
    let chats = h.services().store.read(&chat::CHATS);
    h.quick_ai_mut().chats = chats;
    models::load(h);
    servers::load(h);
}

/// `ai.ask`: asks `prompt` in a session of its own that never shows, and answers `reply` with
/// the whole answer once it's done (plugins' `Rycast.Run("ai.ask")`, `rycast ai ask`).
pub fn ask_headless(h: &mut dyn QuickAiHost, prompt: String, reply: Responder) {
    dispatch(h, Event::AskHeadless { prompt, reply });
}

/// The folder Quick AI's sessions run in: files Rycast leaves there for it (`rycast preview`'s
/// pictures) are read without OpenCode asking the user about a folder outside it.
pub fn workspace_dir(h: &dyn QuickAiHost) -> std::path::PathBuf {
    workers::workspace(h)
}

/// Feeds the machine and runs its effects.
pub fn dispatch(h: &mut dyn QuickAiHost, ev: Event) {
    for effect in machine::step(&mut h.quick_ai_mut().m, ev) {
        match effect {
            Effect::Connect => workers::connect(h),
            Effect::Attach(server) => workers::attach(h, server),
            Effect::Send { server, out } => workers::send(h, server, out),
            Effect::Prepare { id, from } => workers::prepare(h, id, from),
            Effect::Discard(file) => rycast_ai::attach::remove(&rycast_ai::attach::root(&h.services().data), &file),
            Effect::Interrupt { server, session } => workers::interrupt(server, session),
            Effect::Reply { server, session, request, decision } => workers::reply(h, server, session, request, decision),
            Effect::ReplyForm { server, session, form, answer } => workers::reply_form(h, server, session, form, answer),
            Effect::CancelForm { server, session, form, message } => workers::cancel_form(server, session, form, message),
            Effect::CatchUp { server, session, whom } => workers::catch_up(h, server, session, whom),
            Effect::Save(chat) => chats::save(h, *chat),
            Effect::Notice(notice) => h.notice(notice),
            Effect::Toast(message) => h.toast(message),
            Effect::SendHeadless { server, id, model, prompt } => workers::send_headless(h, server, id, model, prompt),
            Effect::LoadModels(server) => workers::load_models(h, server),
            Effect::LoadServers(server) => workers::load_servers(h, server),
            Effect::ShowServers => servers::show(h),
            Effect::SavePick => models::save(h),
            Effect::ShowModels => h.models_changed(),
            Effect::Settle { reply, result } => reply.respond(match result {
                Ok(text) => Reply::Answer { text },
                Err(e) => Reply::error(ErrorCode::Failed, e),
            }),
        }
    }
}

/// What the transcript holds, coarsely: the run's phase, how many turns, and whether the last
/// one has ended. Text and tool calls streaming into an answer leave it alone (they land as
/// they come; animating them slides the status line under the text arriving above it).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Shape {
    run: std::mem::Discriminant<Run>,
    turns: usize,
    open: bool,
}

pub fn shape(h: &dyn QuickAiHost) -> Shape {
    let m = &h.quick_ai().m;
    let last = m.chat.turns.last();
    Shape {
        run: std::mem::discriminant(&m.run),
        turns: m.chat.turns.len(),
        open: last.is_some_and(|t| t.reply.end == rycast_ai::chat::End::Open),
    }
}

/// Runs a service event, and says whether the transcript changed shape: a status line, an
/// answer's tool line and foot, or the approval card came or went. Rune lands what a server brings
/// at once; the caller animates these (they fade) and lets streamed text land.
pub fn dispatch_shaped(h: &mut dyn QuickAiHost, ev: Event) -> bool {
    let before = shape(h);
    dispatch(h, ev);
    shape(h) != before
}

/// A chat that used Rycast's tools and is waiting on OpenCode's permission request, with a
/// long job running behind it, without a service (`--scene ai`): what a user sees mid-answer.
/// The app then shows it.
pub fn scene(h: &mut dyn QuickAiHost) {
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
    // A long job left running behind it (⌘N), which the line over the transcript names.
    let mut job = Chat::new(now - 60_000);
    job.ask("Make a plugin that counts the words in my selection", now - 60_000);
    if let Some(r) = job.last_reply() {
        r.push_text("I'll build it step by step.");
    }
    let ai = h.quick_ai_mut();
    ai.m.background.push(background::Live { chat: job, run: Run::Answering, stream: catchup::Stream::Whole });
    ai.m.chat = chat;
    ai.m.last_ms = now;
    ai.m.run = Run::Approving { ask: PermissionAsk { request: "per_scene".into(), action: "rycast_hotkeys_bind".into(), resources: vec!["app:Safari → alt+s".into()], message: None } };
    use rycast_ai::models::{Catalog, Model, ModelRef};
    let model = |provider: &str, id: &str, name: &str, provider_name: &str| Model { model: ModelRef { provider: provider.into(), id: id.into() }, name: name.into(), provider_name: provider_name.into() };
    let default = ModelRef { provider: "anthropic".into(), id: "claude-sonnet-4-5".into() };
    h.quick_ai_mut().m.models = offered::Models::Loaded(Catalog {
        models: vec![
            model("anthropic", "claude-opus-4-5", "Claude Opus 4.5", "Anthropic"),
            model("anthropic", "claude-sonnet-4-5", "Claude Sonnet 4.5", "Anthropic"),
            model("openai", "gpt-5.1", "GPT-5.1", "OpenAI"),
        ],
        default: Some(default),
    });
}
