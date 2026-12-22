//! Quick AI's blocking work, off the UI thread. Each job reports back through the inbox as a
//! [`machine::Event`](crate::machine::Event).
//!
//! Two threads live as long as the app once Quick AI first finds the service: the event
//! stream (`GET /api/event`, read into session events) and the tool bridge (Rycast's MCP server
//! on OpenCode's WebSocket). Each reconnects on its own with a backoff, to whichever service
//! [`attach`] named last. When the stream closes, the service is looked for again: OpenCode
//! restarted (an upgrade) may have registered a new port or password, as its own clients
//! follow it (`packages/cli-rs/crates/service/src/follow.rs`). The request that failed isn't
//! sent again.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use rycast_ai::http::Server;
use rycast_ai::mcp::{self, Handled, Tool};
use rycast_ai::models::ModelRef;
use rycast_ai::opencode::{Client, Decision, Order, Streamed, decode, new_id};
use rycast_ai::ws::{self, Frame};
use rycast_control::proto::{AiBridge, Policy};
use rycast_control::transport::Responder;
use rycast_control::{ErrorCode, Reply};

use crate::machine::{AskId, Event};
use crate::{Control, Post, QuickAiHost};

/// How long a tool call may take on the UI thread before OpenCode is told it failed.
const TOOL_TIMEOUT: Duration = Duration::from_secs(30);
const BACKOFF_MIN: Duration = Duration::from_millis(500);
const BACKOFF_MAX: Duration = Duration::from_secs(10);

/// The two long-lived threads.
#[derive(Default)]
pub enum Workers {
    #[default]
    NotStarted,
    /// Running, reading the service to talk to from here.
    Running(Arc<Mutex<Server>>),
}

/// The folder Quick AI's sessions run in: Rycast's own, so OpenCode never works in a project
/// of the user's by accident.
pub fn workspace(h: &dyn QuickAiHost) -> std::path::PathBuf {
    h.services().data.join("ai").join("workspace")
}

fn spawn(name: &str, job: impl FnOnce() + Send + 'static) {
    if let Err(e) = rune::task::spawn(name.to_owned(), job) {
        eprintln!("rycast: Quick AI: {e}");
    }
}

fn post(inbox: &Post, ev: Event) {
    inbox(ev);
}

/// Finds the service, or starts it.
pub fn connect(h: &dyn QuickAiHost) {
    let (inbox, workspace) = (h.services().post, workspace(h));
    spawn("rycast-ai-connect", move || {
        if let Err(e) = crate::skill::install(&workspace) {
            eprintln!("rycast: Quick AI can't write its rycast skill: {e}");
        }
        if let Err(e) = crate::instructions::install(&workspace) {
            eprintln!("rycast: Quick AI can't write its instructions for OpenCode: {e}");
        }
        if let Err(e) = rycast_ai::bridge::install(&workspace) {
            eprintln!("rycast: Quick AI can't write its MCP bridge for OpenCode: {e}");
        }
        let env = rycast_platform::OpenCodeEnv::resolve();
        post(&inbox, Event::Connected(rycast_ai::service::ensure(&env)));
    });
}

/// Points the stream and the bridge at `server`, starting them the first time.
pub fn attach(h: &mut dyn QuickAiHost, server: Server) {
    let services = h.services();
    let (inbox, control, directory) = (services.post, services.control, workspace(h));
    let ai = h.quick_ai_mut();
    match &ai.workers {
        Workers::Running(current) => *current.lock().unwrap_or_else(PoisonError::into_inner) = server,
        Workers::NotStarted => {
            let current = Arc::new(Mutex::new(server));
            ai.workers = Workers::Running(current.clone());
            let (stream_inbox, stream_server) = (inbox.clone(), current.clone());
            let folder = directory.clone();
            let started = std::thread::Builder::new().name("rycast-ai-events".into()).spawn(move || events(&stream_inbox, &stream_server, &folder));
            if let Err(e) = started {
                eprintln!("rycast: Quick AI can't start its event stream: {e}");
            }
            let started = std::thread::Builder::new().name("rycast-ai-tools".into()).spawn(move || bridge(&inbox, &control, &current, &directory));
            if let Err(e) = started {
                eprintln!("rycast: Quick AI can't offer OpenCode its tools: {e}");
            }
        }
    }
}

fn current(server: &Arc<Mutex<Server>>) -> Server {
    server.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

/// The event stream: the session events Quick AI reads, for the machine to filter, and changes to
/// the models offered in its `folder`. Each
/// (re)opening starts with `server.connected`, which has the machine read what it missed.
fn events(inbox: &Post, server: &Arc<Mutex<Server>>, folder: &std::path::Path) {
    let mut backoff = BACKOFF_MIN;
    let mut link = Link::Up;
    loop {
        // While it's gone only `follow` looks for it, so the machine hears it's back.
        if link == Link::Up
            && let Ok(mut stream) = Client::new(current(server)).events()
        {
            backoff = BACKOFF_MIN;
            while let Ok(Some(payload)) = stream.next_event() {
                match decode(&payload) {
                    Some(Streamed::Connected) => post(inbox, Event::Resync),
                    Some(Streamed::Session(ev)) => post(inbox, Event::Stream(ev)),
                    Some(Streamed::Models { directory }) if directory.as_deref().is_none_or(|d| same_folder(d, folder)) => post(inbox, Event::ModelsChanged),
                    Some(Streamed::Models { .. }) | None => {}
                }
            }
        }
        let (was, before) = (link, current(server));
        link = follow(inbox, server, link);
        // A service found again (back, or at a new address) is reattached at once.
        if link == Link::Up && (was == Link::Down || current(server) != before) {
            backoff = BACKOFF_MIN;
            continue;
        }
        std::thread::sleep(backoff);
        backoff = (backoff * 2).min(BACKOFF_MAX);
    }
}

/// Whether OpenCode's `directory` is Quick AI's `folder` (it may name it with links resolved).
fn same_folder(directory: &str, folder: &std::path::Path) -> bool {
    let directory = std::path::Path::new(directory);
    directory == folder || std::fs::canonicalize(folder).is_ok_and(|f| directory == f)
}

/// Whether the service answered when the stream last closed.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Link {
    Up,
    /// Gone, and the machine was told ([`Event::Lost`]).
    Down,
}

/// After the stream closed: the service OpenCode registers now. One at another address (or
/// with another password), or back after it was gone, is attached; none, and the machine hears
/// it's lost (once). Nothing is started here: the next question starts it.
fn follow(inbox: &Post, server: &Arc<Mutex<Server>>, link: Link) -> Link {
    let env = rycast_platform::OpenCodeEnv::resolve();
    let found = rycast_ai::service::registered(&env).filter(|s| rycast_ai::service::answers(s).is_ok());
    match (found, link) {
        (Some(s), Link::Up) if s == current(server) => Link::Up,
        (Some(s), _) => {
            *server.lock().unwrap_or_else(PoisonError::into_inner) = s.clone();
            post(inbox, Event::Connected(Ok(s)));
            Link::Up
        }
        (None, Link::Down) => Link::Down,
        (None, Link::Up) => {
            post(inbox, Event::Lost(rycast_ai::service::Unavailable::Stopped));
            Link::Down
        }
    }
}

/// The tools Rycast offers: every control command that isn't hidden (`rycast_control::tools`).
fn tools() -> Vec<Tool> {
    rycast_control::tools::offered()
        .map(|d| Tool {
            name: rycast_control::tools::tool_name(d.name),
            description: rycast_control::tools::description(d).to_owned(),
            input_schema: rycast_control::tools::schema(d),
            read_only: d.ai == Policy::Read,
        })
        .collect()
}

/// The tool bridge: Rycast's MCP server on OpenCode's client-MCP WebSocket. A call becomes the
/// control command it names and is answered on the UI thread by `control::handle`, exactly as
/// `rycast <command>` is.
fn bridge(inbox: &Post, control: &Control, server: &Arc<Mutex<Server>>, directory: &std::path::Path) {
    let tools = tools();
    let path = Client::mcp_path(&directory.to_string_lossy(), "rycast");
    let mut backoff = BACKOFF_MIN;
    loop {
        if std::fs::create_dir_all(directory).is_ok()
            && let Ok(mut socket) = ws::connect(&current(server), &path)
        {
            backoff = BACKOFF_MIN;
            serve(inbox, control, &mut socket, &tools);
            post(inbox, Event::Bridge(AiBridge::Detached));
        }
        std::thread::sleep(backoff);
        backoff = (backoff * 2).min(BACKOFF_MAX);
    }
}

/// Answers one connection until it closes.
fn serve(inbox: &Post, control: &Control, socket: &mut ws::Socket, tools: &[Tool]) {
    loop {
        let text = match socket.read(Duration::from_secs(60)) {
            Ok(Some(Frame::Text(text))) => text,
            // Quiet is fine: OpenCode pings when it wants to know.
            Ok(None) => continue,
            Ok(Some(Frame::Closed)) | Err(_) => return,
        };
        let out = match mcp::handle(&text, tools) {
            Handled::Reply(reply) => {
                if text.contains("\"tools/list\"") {
                    post(inbox, Event::Bridge(AiBridge::Attached));
                }
                reply
            }
            Handled::Call { id, name, arguments, .. } => {
                let (answer, failed) = call(control, &name, &arguments);
                mcp::result(id, &answer, failed)
            }
            Handled::Nothing => continue,
        };
        if socket.send_text(&out).is_err() {
            return;
        }
    }
}

/// Runs one tool call on the UI thread and waits for its reply.
fn call(control: &Control, name: &str, arguments: &serde_json::Value) -> (String, bool) {
    let command = match rycast_control::tools::command(name, arguments) {
        Ok(c) => c,
        Err(e) => return (e, true),
    };
    let (responder, answer) = Responder::channel();
    control(command, responder);
    let reply = answer.recv_timeout(TOOL_TIMEOUT).unwrap_or_else(|_| Reply::error(ErrorCode::Timeout, "Rycast didn't answer in time"));
    let failed = matches!(reply, Reply::Error { .. });
    (serde_json::to_string_pretty(&reply).unwrap_or_default(), failed)
}

/// Asks OpenCode which models it offers in Quick AI's folder.
pub fn load_models(h: &dyn QuickAiHost, server: Server) {
    let (inbox, directory) = (h.services().post, workspace(h));
    spawn("rycast-ai-models", move || {
        let result = Client::new(server).models(&directory.to_string_lossy()).map_err(|e| format!("OpenCode didn't list its models: {e}"));
        post(&inbox, Event::Models(result));
    });
}

/// Asks OpenCode which MCP servers it has set up in Quick AI's folder.
pub fn load_servers(h: &dyn QuickAiHost, server: Server) {
    let (inbox, directory) = (h.services().post, workspace(h));
    spawn("rycast-ai-servers", move || {
        let result = Client::new(server).mcp_servers(&directory.to_string_lossy()).map_err(|e| format!("OpenCode didn't list its MCP servers: {e}"));
        post(&inbox, Event::Servers(result));
    });
}

/// The rules a new session in `directory` gets so only `scope`'s MCP servers show (none when
/// it's empty). The list is asked for again here, so a server added since the rows were made
/// is still left out.
fn scope_rules(client: &Client, directory: &str, scope: &[String]) -> Result<Option<serde_json::Value>, String> {
    if scope.is_empty() {
        return Ok(None);
    }
    let all = client.mcp_servers(directory).map_err(|e| format!("OpenCode didn't list its MCP servers: {e}"))?;
    if let Some(missing) = scope.iter().find(|n| !all.iter().any(|s| &s.name == *n)) {
        return Err(format!("OpenCode has no MCP server “{missing}”"));
    }
    Ok(Some(rycast_ai::servers::scope_rules(&all, scope)))
}

/// Creates the chat's session if it has none (with `model`, and only `scope`'s MCP servers), or
/// switches it to `model`, then posts the question.
pub fn send(h: &dyn QuickAiHost, server: Server, out: crate::machine::Outgoing) {
    let crate::machine::Outgoing { chat, title, session, model, scope, question } = out;
    let (inbox, directory) = (h.services().post, workspace(h));
    spawn("rycast-ai-send", move || {
        let client = Client::new(server);
        let session = match session {
            Some(id) => {
                if let Some(m) = &model
                    && let Err(e) = client.switch_model(&id, m)
                {
                    return post(&inbox, Event::Sent { chat, result: Err(format!("OpenCode couldn't switch to {m}: {e}")) });
                }
                id
            }
            None => {
                let dir = directory.to_string_lossy().into_owned();
                let id = new_id("ses_", Order::Descending);
                let made = std::fs::create_dir_all(&directory)
                    .map_err(|e| e.to_string())
                    .and_then(|()| scope_rules(&client, &dir, &scope))
                    .and_then(|rules| client.create_session(&dir, &id, &title, model.as_ref(), rules.as_ref()).map_err(|e| e.to_string()));
                match made {
                    Ok(()) => {
                        post(&inbox, Event::SessionCreated { chat: chat.clone(), session: id.clone() });
                        id
                    }
                    Err(e) => return post(&inbox, Event::Sent { chat, result: Err(format!("OpenCode couldn't start a chat: {e}")) }),
                }
            }
        };
        let files: Result<Vec<_>, String> = question.files.iter().map(rycast_ai::attach::wire).collect();
        let sent = match files {
            Ok(files) => client.prompt_with(&session, &question.text, files).map_err(|e| format!("OpenCode didn't take the question: {e}")),
            Err(e) => Err(e),
        };
        post(&inbox, Event::Sent { chat, result: sent });
    });
}

/// Keeps Rycast's copy of a pasted file (a picture scaled down), in a folder of its own.
pub fn prepare(h: &dyn QuickAiHost, id: crate::machine::DraftId, from: crate::machine::Pasted) {
    use rycast_ai::attach::{self, Incoming};
    let services = h.services();
    let (inbox, root) = (services.post, attach::root(&services.data));
    // Unique for the run and across runs: the time, then the draft.
    let key = format!("{}-{}", rycast_platform::wall_ms(), id.0);
    spawn("rycast-ai-attach", move || {
        let incoming = match from {
            crate::machine::Pasted::File(path) => Incoming::File(path),
            crate::machine::Pasted::Image(png) => Incoming::Image(png.to_vec()),
        };
        let result = attach::prepare(&root, &key, incoming);
        post(&inbox, Event::Prepared { id, result });
    });
}

pub fn interrupt(server: Server, session: String) {
    spawn("rycast-ai-stop", move || {
        if let Err(e) = Client::new(server).interrupt(&session) {
            eprintln!("rycast: Quick AI couldn't stop the answer: {e}");
        }
    });
}

pub fn reply(h: &dyn QuickAiHost, server: Server, session: String, request: String, decision: Decision) {
    let inbox = h.services().post;
    spawn("rycast-ai-permission", move || {
        if let Err(e) = Client::new(server).reply_permission(&session, &request, decision) {
            post(&inbox, Event::Unanswered { session, error: format!("OpenCode didn't take the answer: {e}") });
        }
    });
}


/// The folder headless questions run in: apart from Quick AI's chats, and without Rycast's
/// tools (they're offered for the chats' folder only), so a question is only answered.
fn asks_folder(h: &dyn QuickAiHost) -> std::path::PathBuf {
    h.services().data.join("ai").join("asks")
}

/// Creates a headless question's session, then posts the question.
pub fn send_headless(h: &dyn QuickAiHost, server: Server, id: AskId, model: Option<ModelRef>, prompt: String) {
    let (inbox, directory) = (h.services().post, asks_folder(h));
    spawn("rycast-ai-ask", move || {
        let client = Client::new(server);
        let session = new_id("ses_", Order::Descending);
        let title = format!("ai.ask: {}", rycast_ai::chat::title_of(&prompt));
        let made = std::fs::create_dir_all(&directory).map_err(|e| e.to_string()).and_then(|()| client.create_session(&directory.to_string_lossy(), &session, &title, model.as_ref(), None).map_err(|e| e.to_string()));
        if let Err(e) = made {
            return post(&inbox, Event::HeadlessSent { id, result: Err(format!("OpenCode couldn't start a session: {e}")) });
        }
        post(&inbox, Event::HeadlessCreated { id, session: session.clone() });
        let result = client.prompt(&session, &prompt).map_err(|e| format!("OpenCode didn't take the question: {e}"));
        post(&inbox, Event::HeadlessSent { id, result });
    });
}

pub fn reply_form(h: &dyn QuickAiHost, server: Server, session: String, form: String, answer: serde_json::Value) {
    let inbox = h.services().post;
    spawn("rycast-ai-form", move || {
        if let Err(e) = Client::new(server).reply_form(&session, &form, &answer) {
            post(&inbox, Event::Unanswered { session, error: format!("OpenCode didn't take the answer: {e}") });
        }
    });
}

pub fn cancel_form(server: Server, session: String, form: String, message: Option<String>) {
    spawn("rycast-ai-form", move || {
        if let Err(e) = Client::new(server).cancel_form(&session, &form, message.as_deref()) {
            eprintln!("rycast: Quick AI couldn't close OpenCode's question: {e}");
        }
    });
}

/// Reads a session's stored answer (after the stream missed events, or a headless question's
/// once it's done).
pub fn catch_up(h: &dyn QuickAiHost, server: Server, session: String, whom: crate::catchup::Whom) {
    let inbox = h.services().post;
    spawn("rycast-ai-catch-up", move || {
        let result = Client::new(server).snapshot(&session).map_err(|e| format!("OpenCode didn't give the answer back: {e}"));
        post(&inbox, Event::CaughtUp { whom, result });
    });
}
