//! Desktop adapter for `rycast-feature-quick-ai` (Quick AI): its kernel slot, commands and host
//! impl, plus what belongs to the launcher: opening it on the panel's back stack, `rycast ai`
//! and ⌘K actions ([`act`]), Save as Command's plugin, Chat History ([`history`]), the ⌘P
//! model menu and `@` server rows ([`menus`]), and its keys ([`keys`]).

pub mod history;
pub mod keys;
pub mod menus;
pub mod notice;

use rune::{El, TextEdit, Tx};
use rycast_ai::chat::{self, Resume};
use rycast_ai::opencode::Decision;
use rycast_control::proto::{AiAction, AiDecision, AiReport, AiState, ChatInfo, ToolInfo};
use rycast_control::{ErrorCode, Reply};
use rycast_feature_quick_ai::background::Notice;
use rycast_feature_quick_ai::machine::{Event, Run};
use rycast_feature_quick_ai::{Ai, HISTORY, QUICK, QuickAiHost, Services, Via, chats, models, report, servers};
use rycast_kernel::{CommandEntry, Feature, KernelBuilder, Slot};
use rycast_ui::Palette;

use crate::App;
use crate::launcher::views::{Frame, Source};
use crate::shell::core::{Msg, core};

pub static AI: Slot<Ai> = Slot::new();

pub struct AiFeature;

impl Feature<App> for AiFeature {
    fn id(&self) -> &'static str {
        "quick-ai"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.register_slot(&AI);
        b.add_command(
            CommandEntry::new(QUICK, "Quick AI", |s: &mut App, tx| open(s, None, tx)).keywords(&["ask", "chat", "opencode", "assistant", "llm", "gpt", "claude"]).symbol("sparkles").stays_open(),
        );
        b.add_command(CommandEntry::new(HISTORY, "AI Chat History", |s: &mut App, tx| history::open(s, tx)).keywords(&["ask", "chats", "opencode", "previous"]).symbol("message-square-text").stays_open());
    }
}

impl QuickAiHost for App {
    fn quick_ai(&self) -> &Ai {
        self.kernel.slots.get(&AI)
    }

    fn quick_ai_mut(&mut self) -> &mut Ai {
        self.kernel.slots.get_mut(&AI)
    }

    fn services(&self) -> Services {
        let c = core(self);
        let (post, control) = (c.inbox.clone(), c.inbox.clone());
        Services {
            store: c.store.scope("ai"),
            data: c.paths.data.clone(),
            post: std::sync::Arc::new(move |ev| post.send(Msg::Ai(ev))),
            control: std::sync::Arc::new(move |command, responder| control.send(Msg::Control(command, responder, crate::shell::actions::LaunchType::Ai))),
        }
    }

    fn toast(&mut self, message: String) {
        crate::plugin_host::toast(self, message);
    }

    fn act(&mut self, action: AiAction, tx: &mut Tx) {
        act(self, action, Via::Panel, tx);
    }

    fn notice(&mut self, notice: Notice) {
        notice::show(self, notice);
    }

    fn chats_changed(&mut self) {
        history::refresh(self);
    }

    fn models_changed(&mut self) {
        menus::show_models(self);
    }

    fn servers_changed(&mut self) {
        menus::publish_servers(self);
    }

    fn markdown(&self, key: &str, md: &str, streaming: bool, p: &Palette, area: El) -> El {
        use crate::launcher::markdown::{Flow, render};
        render(self, key, md, if streaming { Flow::Streaming } else { Flow::Whole }, p, area)
    }

    fn picture(&self, path: &std::path::Path, w: f32, h: f32, p: &Palette) -> El {
        let image = rycast_catalog::Image::plain(rycast_catalog::Source::File(path.to_owned()));
        crate::images::picture(self, &rycast_catalog::Icon::Image(Box::new(image)), w, h, rune::SurfaceFit::Fill, false, p)
    }

    fn file_icon(&self, path: &std::path::Path, side: f32, p: &Palette) -> El {
        let mut image = rycast_catalog::Image::plain(rycast_catalog::Source::FileIcon(path.to_owned()));
        // Where the system has no icon for it (Linux), a page.
        image.fallback = rycast_catalog::Icon::Glyph("📄".into());
        crate::images::icon(self, &rycast_catalog::Icon::Image(Box::new(image)), side, false, p)
    }
}

/// Reads what Quick AI keeps, at startup.
pub fn load(s: &mut App) {
    rycast_feature_quick_ai::load(s);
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
    let ai = s.quick_ai_mut();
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
        menus::show_models(s);
    }
    if let Some(text) = draft {
        let mut query = TextEdit::new(&text);
        query.set_caret(text.len());
        query.focused = true;
        s.launcher.query = query;
    }
    rycast_feature_quick_ai::dispatch(s, Event::Show);
}

/// ⇥ (or the "Ask AI" row) in root search: asks `query` in a new chat, however recent the last
/// one is (Ryan, Dec 9: a question typed in root search is a new conversation; ⌘Y gets back to
/// the old one). Empty, it just opens Quick AI, where the 5-minute rule decides which chat shows.
/// "@linear what's blocking me" asks with only Linear's tools; "@linear" alone opens a new
/// chat that will.
pub fn from_root(s: &mut App, query: &str, tx: &mut Tx) {
    open(s, None, tx);
    let now_ms = rycast_platform::wall_ms();
    let (scope, rest) = rycast_ai::servers::mentions(query, s.quick_ai().m.servers.list());
    if !scope.is_empty() && rest.trim().is_empty() {
        rycast_feature_quick_ai::dispatch(s, Event::Scope { scope, now_ms });
    } else if !query.trim().is_empty() {
        rycast_feature_quick_ai::dispatch(s, Event::AskFresh { text: query.to_owned(), now_ms });
    }
}

/// ↵ in Quick AI: asks what's in the composer (or tries the service again).
pub fn submit(s: &mut App) {
    let text = s.launcher.query.text.trim().to_owned();
    // OpenCode asked a question: what's typed answers it (↵ alone ticks off a list's choices).
    if let Run::Asked(_) = s.quick_ai().m.run {
        s.launcher.query.clear();
        rycast_feature_quick_ai::dispatch(s, Event::Answer(rycast_feature_quick_ai::asked::Input::Text(text)));
        return;
    }
    if text.is_empty() {
        rycast_feature_quick_ai::dispatch(s, Event::Retry);
        return;
    }
    if s.quick_ai().m.busy() {
        crate::plugin_host::toast(s, "Still answering: ⌘. stops it".into());
        return;
    }
    s.launcher.query.clear();
    let now_ms = rycast_platform::wall_ms();
    rycast_feature_quick_ai::dispatch(s, Event::Ask { text, now_ms });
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
        AiAction::Stop { chat: None } => {
            if !s.quick_ai().m.busy() {
                return Reply::unchanged("nothing to stop");
            }
            rycast_feature_quick_ai::dispatch(s, Event::Stop);
            Reply::done("stopped")
        }
        AiAction::Stop { chat: Some(id) } => {
            let id = rycast_ai::chat::ChatId(id);
            let ai = s.quick_ai();
            if ai.m.chat.id != id && !ai.chats.iter().any(|e| e.id == id) && !ai.m.background.iter().any(|l| l.chat.id == id) {
                return Reply::error(ErrorCode::NotFound, format!("no chat {id}"));
            }
            match report::chat_state(&ai.m, &id) {
                None | Some(AiState::Idle | AiState::Failed) => Reply::unchanged("that chat isn't answering"),
                Some(_) => {
                    rycast_feature_quick_ai::dispatch(s, Event::StopChat(id));
                    history::refresh(s);
                    Reply::done("stopped")
                }
            }
        }
        AiAction::Switch => {
            if s.quick_ai().m.background.is_empty() {
                return nothing(s, via, "No other chats are running");
            }
            if via == Via::Panel || !showing(s) {
                open(s, None, tx);
            }
            rycast_feature_quick_ai::dispatch(s, Event::Focus(None));
            history::refresh(s);
            Reply::done(format!("showing {}", s.quick_ai().m.chat.id))
        }
        AiAction::New => {
            rycast_feature_quick_ai::dispatch(s, Event::New { now_ms });
            Reply::done("new chat")
        }
        AiAction::Regenerate => {
            rycast_feature_quick_ai::dispatch(s, Event::Regenerate { now_ms });
            Reply::done("asking again")
        }
        AiAction::Allow { decision } => {
            if !matches!(s.quick_ai().m.run, Run::Approving { .. }) {
                return Reply::error(ErrorCode::Busy, "OpenCode isn't asking for anything");
            }
            let decision = match decision {
                AiDecision::Once => Decision::Once,
                AiDecision::Always => Decision::Always,
                AiDecision::Deny => Decision::Reject,
            };
            rycast_feature_quick_ai::dispatch(s, Event::Decide(decision));
            Reply::done("answered")
        }
        AiAction::Answer { text } => {
            if !matches!(s.quick_ai().m.run, Run::Asked(_)) {
                return Reply::error(ErrorCode::Busy, "OpenCode isn't asking anything");
            }
            rycast_feature_quick_ai::dispatch(s, Event::Answer(rycast_feature_quick_ai::asked::Input::Text(text)));
            match &s.quick_ai().m.run {
                Run::Asked(a) => Reply::done(format!("answered; next: {}", a.summary())),
                _ => Reply::done("answered"),
            }
        }
        AiAction::Dismiss => {
            if !matches!(s.quick_ai().m.run, Run::Asked(_)) {
                return Reply::error(ErrorCode::Busy, "OpenCode isn't asking anything");
            }
            rycast_feature_quick_ai::dispatch(s, Event::Dismiss);
            Reply::done("dismissed")
        }
        AiAction::Copy { turn } => match turn.map_or_else(|| s.quick_ai().m.chat.last_answer(), |n| n.checked_sub(1).and_then(|i| s.quick_ai().m.chat.answer(i))) {
            Some(text) => {
                crate::shell::copy(s, text);
                crate::plugin_host::toast(s, "Answer copied".into());
                Reply::done("copied")
            }
            None => nothing(s, via, "There's no answer to copy yet"),
        },
        AiAction::Paste => match s.quick_ai().m.chat.last_answer() {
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
            let m = &s.quick_ai().m;
            Reply::Chats { chats: s.quick_ai().chats.iter().map(|e| ChatInfo { id: e.id.to_string(), title: e.title.clone(), updated_ms: e.updated_ms, turns: e.turns, state: report::chat_state(m, &e.id) }).collect() }
        }
        AiAction::Show { chat } => match chat {
            None => report::current(s),
            Some(id) if id == s.quick_ai().m.chat.id.0 => report::current(s),
            Some(id) => match chats::read(s, &id) {
                Some(c) => Reply::Ai(Box::new(AiReport { chat: Some(report::info(&c)), turns: report::turns(&c), ..report::base(s) })),
                None => Reply::error(ErrorCode::NotFound, format!("no chat {id}")),
            },
        },
        AiAction::Resume { chat } => {
            if !s.quick_ai().chats.iter().any(|e| e.id.0 == chat) {
                return Reply::error(ErrorCode::NotFound, format!("no chat {chat}"));
            }
            history::resume(s, &chat, tx);
            Reply::done("resuming")
        }
        AiAction::Delete { chat } => chats::delete(s, chat.as_deref()),
        AiAction::Status => Reply::Ai(Box::new(AiReport { chat: Some(report::info(&s.quick_ai().m.chat)), ..report::base(s) })),
        AiAction::Models => models::list(s),
        AiAction::Model { model } => models::pick(s, &model),
        AiAction::Attach { files } => {
            use rycast_feature_quick_ai::machine::Pasted;
            let paths: Vec<std::path::PathBuf> = files.iter().map(std::path::PathBuf::from).collect();
            if let Some(missing) = paths.iter().find(|p| !p.is_absolute() || !p.exists()) {
                return Reply::error(ErrorCode::NotFound, format!("no file {}", missing.display()));
            }
            if via == Via::Panel || !showing(s) {
                open(s, None, tx);
            }
            let n = paths.len();
            let pasted = paths.into_iter().map(|p| (p.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default(), Pasted::File(p))).collect();
            rycast_feature_quick_ai::dispatch(s, Event::Attach(pasted));
            Reply::done(if n == 1 { "attached 1 file".to_owned() } else { format!("attached {n} files") })
        }
        AiAction::Servers => servers::list(s),
        AiAction::Save { turn, title } => save_command(s, turn, title, tx),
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

/// Save as Command: keeps the program answer `turn` ran as a command of the `saved-commands`
/// plugin, grants it what it calls, and shows it in root search, picked.
fn save_command(s: &mut App, turn: Option<usize>, title: Option<String>, tx: &mut Tx) -> Reply {
    use rycast_control::proto::GrantChoice;
    use rycast_feature_quick_ai::saved::{self, PLUGIN};
    let prepared = match saved::prepare(s, turn, title) {
        Ok(p) => p,
        Err(reply) => return reply,
    };
    let saved = crate::plugin_host::authoring::save(s, PLUGIN, prepared.files.clone());
    if let Reply::Error { .. } = saved {
        return saved;
    }
    let (id, title) = (prepared.id.clone(), prepared.title.clone());
    saved::commit(s, prepared);
    // Saving it is the user's yes: the command never stops to ask.
    for permission in ["mcp", "rycast"] {
        crate::control::prefs::set_permission(s, PLUGIN, permission, GrantChoice::Allow, tx);
    }
    // Reloading plugins went back to root search: show the new command there, picked.
    crate::control::launcher::set_query(s, &title, tx);
    crate::plugin_host::toast(s, format!("Saved “{title}” as a command"));
    Reply::done(format!("plugin:{PLUGIN}.{id}"))
}

/// `--scene ai-files`: a question sent with two pictures and a PDF, and a picture and a file
/// waiting in the composer. The files are drawn here (`<cache>/scene-files/`).
pub fn scene_files(s: &mut App) {
    use rycast_ai::chat::{Chat, End};
    use rycast_feature_quick_ai::machine::{Draft, DraftId};
    let dir = core(s).paths.cache.join("scene-files");
    let files = scene_files_on_disk(&dir);
    let now = rycast_platform::wall_ms();
    let mut chat = Chat::new(now);
    chat.ask_with("Why don't these two match? The spec is attached.", files.iter().take(3).cloned().collect(), now);
    if let Some(r) = chat.last_reply() {
        r.push_text("The second one uses the **light** palette: its rows sit on white and the selection is a pale violet. The spec (page 2) asks for the dark surface in both. Switch the theme to *Dark* or set `background` in your theme file.");
        r.end(End::Done);
    }
    let ai = s.quick_ai_mut();
    ai.m.chat = chat;
    ai.m.last_ms = now;
    ai.m.tray = files.iter().skip(3).cloned().enumerate().map(|(n, file)| Draft::Ready { id: DraftId(n as u64), file }).collect();
    s.launcher.stack.push(Frame::ai(String::new(), 0));
    menus::show_models(s);
    s.launcher.query = rune::TextEdit::new("And this one?");
    s.launcher.query.focused = true;
    s.launcher.phase = crate::launcher::Phase::Open { picked: 0 };
}

/// The scene's files: two screenshots-to-be (plain gradients), a PDF, a third picture and a
/// text file.
fn scene_files_on_disk(dir: &std::path::Path) -> Vec<rycast_ai::chat::Attachment> {
    use rycast_ai::chat::Attachment;
    std::fs::create_dir_all(dir).ok();
    let picture = |name: &str, from: [u8; 3], to: [u8; 3]| {
        let path = dir.join(name);
        let (w, h) = (320u32, 220u32);
        let mut pixels = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let t = (x + y) as f32 / (w + h) as f32;
                let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t) as u8;
                pixels.extend_from_slice(&[mix(from[0], to[0]), mix(from[1], to[1]), mix(from[2], to[2]), 255]);
            }
        }
        if let Some(png) = rune::ClipboardImage::from_rgba(w, h, &pixels) {
            std::fs::write(&path, png.png()).ok();
        }
        Attachment { path, name: name.into(), mime: "image/png".into() }
    };
    let file = |name: &str, mime: &str, body: &[u8]| {
        let path = dir.join(name);
        std::fs::write(&path, body).ok();
        Attachment { path, name: name.into(), mime: mime.into() }
    };
    vec![
        picture("Dark.png", [30, 27, 46], [88, 70, 160]),
        picture("Light.png", [245, 244, 250], [190, 180, 240]),
        file("Theme spec.pdf", "application/pdf", b"%PDF-1.4\n%scene\n"),
        picture("Sunset.png", [250, 150, 80], [120, 60, 160]),
        file("notes.md", "text/markdown", b"# Notes\n"),
    ]
}

/// `--scene ai`: a chat mid-answer, waiting on OpenCode's permission card.
/// `--scene ai-ui`: an answer that draws a ```` ```ui ```` outline (`rycast_ui::outline`).
pub fn scene_ui(s: &mut App) {
    use rycast_ai::chat::{Chat, End};
    let now = rycast_platform::wall_ms();
    let mut chat = Chat::new(now);
    chat.ask_with("Sketch a settings page for Hyper Key, and where the work stands", Vec::new(), now);
    if let Some(r) = chat.last_reply() {
        r.push_text(SCENE_UI);
        r.end(End::Done);
    }
    let ai = s.quick_ai_mut();
    ai.m.chat = chat;
    ai.m.last_ms = now;
    s.launcher.stack.push(Frame::ai(String::new(), 0));
    menus::show_models(s);
    s.launcher.phase = crate::launcher::Phase::Open { picked: 0 };
}

const SCENE_UI: &str = "Here's a first pass:\n\n```ui\nscreen Hyper Key\n  title Caps Lock as Hyper\n  toggle {on} Hold Caps Lock for ⌃⌥⇧⌘\n  toggle {off} Tap it for Escape\n  field Pick a key…\n  row\n    button {primary} Save\n    button Cancel\n```\n\n```ui\nrow\n  box Built\n    item {done} Key remap · 93ced98\n    item {working} Mac test · waiting\n  arrow\n  box Next\n    kv Owner: Ryan\n    kv Status: {proposal} Pick a default · today\n    chips hotkeys, settings\n```\n";

pub fn scene(s: &mut App) {
    rycast_feature_quick_ai::scene(s);
    s.launcher.stack.push(Frame::ai(String::new(), 0));
    menus::show_models(s);
    s.launcher.phase = crate::launcher::Phase::Open { picked: 0 };
}
