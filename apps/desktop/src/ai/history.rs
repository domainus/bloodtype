//! Quick AI's chats on disk, and Chat History: a list of every chat, newest first, in the
//! launcher (↵ opens one, ⌃X deletes it).
//!
//! The index (`<data>/ai/chats.json`) is read once at startup; each chat's turns are a blob
//! beside it (`<data>/ai/<id>.json`), written on every change of the current chat and read when
//! a chat opens.

use rune::Tx;
use rycast_ai::chat::{CHATS, Chat, ChatId};
use rycast_control::proto::AiAction;
use rycast_control::{ErrorCode, Reply};
use rycast_store::Store;

use super::machine::Event;
use super::{dispatch, state, state_mut};
use crate::App;
use crate::launcher::actions::{Action, Kind};
use crate::launcher::views::{Accessory, ActionSpec, Frame, Source, ViewData, ViewItem, ViewKind};
use crate::shell::core::{Msg, core};

pub fn store(s: &App) -> Store {
    core(s).store.scope("ai")
}

/// Saves the current chat and moves it to the top of the index. An empty chat isn't saved.
pub fn save(s: &mut App) {
    let st = store(s);
    let ai = state_mut(s);
    let chat = &ai.m.chat;
    if chat.turns.is_empty() {
        return;
    }
    // A reply still coming in is saved as it stands; read back later it shows as stopped.
    let mut saved = chat.clone();
    for turn in &mut saved.turns {
        if turn.reply.end == rycast_ai::chat::End::Open {
            turn.reply.end(rycast_ai::chat::End::Stopped);
        }
    }
    st.write_blob(&chat.id.blob(), saved.to_json());
    let entry = chat.entry();
    ai.chats.retain(|e| e.id != entry.id);
    ai.chats.insert(0, entry);
    st.write(&CHATS, &ai.chats);
    refresh(s);
}

/// Reads one chat's turns. Blocking, but one small file (`rycast ai show <id>`).
pub fn read(s: &App, id: &str) -> Option<Chat> {
    store(s).read_blob(&ChatId(id.to_owned()).blob()).and_then(|b| Chat::from_json(&b))
}

/// Opens chat `id` in Quick AI: read off the UI thread, then made the current chat.
pub fn resume(s: &mut App, id: &str, tx: &mut Tx) {
    if s.launcher.stack.last().is_some_and(|f| f.source == Source::AiHistory) {
        crate::launcher::view::pop(s, tx);
    }
    super::open(s, None, tx);
    if state(s).m.chat.id.0 == id {
        return;
    }
    let (st, inbox, id) = (store(s), core(s).inbox.clone(), ChatId(id.to_owned()));
    let job = move || match st.read_blob(&id.blob()).and_then(|b| Chat::from_json(&b)) {
        Some(chat) => inbox.send(Msg::Ai(Event::Resume(Box::new(chat)))),
        None => eprintln!("rycast: Quick AI chat {id} is missing or unreadable"),
    };
    if let Err(e) = rune::task::spawn("rycast-ai-chat", job) {
        crate::plugin_host::toast(s, format!("Couldn't open the chat: {e}"));
    }
}

/// Deletes chat `id`, or every chat. Deleting the current chat starts a new one.
pub fn delete(s: &mut App, id: Option<&str>) -> Reply {
    let st = store(s);
    let ai = state_mut(s);
    let doomed: Vec<ChatId> = ai.chats.iter().filter(|e| id.is_none_or(|id| e.id.0 == id)).map(|e| e.id.clone()).collect();
    if doomed.is_empty() && id.is_some() {
        return Reply::error(ErrorCode::NotFound, format!("no chat {}", id.unwrap_or_default()));
    }
    ai.chats.retain(|e| !doomed.contains(&e.id));
    for chat in &doomed {
        st.remove_blob(&chat.blob());
    }
    st.write(&CHATS, &ai.chats);
    if id.is_none() || doomed.contains(&ai.m.chat.id) {
        dispatch(s, Event::New { now_ms: rycast_platform::wall_ms() });
    }
    refresh(s);
    let n = doomed.len();
    Reply::done(if n == 1 { "deleted 1 chat".to_owned() } else { format!("deleted {n} chats") })
}

/// Chat History, pushed on the launcher.
pub fn open(s: &mut App, tx: &mut Tx) {
    use crate::launcher::{Event as LauncherEvent, Phase as LauncherPhase, view};
    if matches!(s.launcher.phase, LauncherPhase::Hidden) {
        view::dispatch(s, LauncherEvent::Summon, tx);
    }
    if s.launcher.stack.last().is_some_and(|f| f.source == Source::AiHistory) {
        return;
    }
    let picked = match s.launcher.phase {
        LauncherPhase::Open { picked } | LauncherPhase::Actions { row: picked, .. } | LauncherPhase::Dropdown { row: picked, .. } => picked,
        _ => 0,
    };
    let saved = s.launcher.query.text.clone();
    let mut frame = Frame::ai_history(saved, picked);
    frame.land(data(s));
    s.launcher.stack.push(frame);
    s.launcher.query.clear();
    s.launcher.query.focused = true;
    view::dispatch(s, LauncherEvent::Pushed, tx);
}

/// Redraws Chat History if it's on the stack (a chat was saved or deleted).
fn refresh(s: &mut App) {
    if !s.launcher.stack.iter().any(|f| f.source == Source::AiHistory) {
        return;
    }
    let fresh = data(s);
    if let Some(f) = s.launcher.stack.iter_mut().find(|f| f.source == Source::AiHistory) {
        f.land(fresh);
    }
}

fn data(s: &App) -> ViewData {
    let now = rycast_platform::wall_ms();
    let current = &state(s).m.chat.id;
    let items = state(s)
        .chats
        .iter()
        .map(|e| ViewItem {
            id: e.id.0.clone(),
            title: if e.title.is_empty() { "Untitled chat".into() } else { e.title.clone() },
            subtitle: Some(ago(now, e.updated_ms)),
            icon: rycast_catalog::Icon::Glyph("✦".into()),
            accessories: (&e.id == current).then(|| Accessory::text("Current")).into_iter().collect(),
            actions: vec![ActionSpec { id: "open".into(), title: "Open Chat".into(), ..ActionSpec::default() }],
            ..ViewItem::default()
        })
        .collect();
    ViewData { kind: ViewKind::List, title: Some("AI Chat History".into()), placeholder: Some("Search chats".into()), items, ..ViewData::default() }
}

/// "just now", "5 min ago", "3 h ago", "2 days ago".
fn ago(now: u64, then: u64) -> String {
    let mins = now.saturating_sub(then) / 60_000;
    match mins {
        0 => "just now".into(),
        1..=59 => format!("{mins} min ago"),
        60..=1439 => format!("{} h ago", mins / 60),
        1440..=2879 => "yesterday".into(),
        _ => format!("{} days ago", mins / 1440),
    }
}

/// The ⌘K actions for a Chat History row.
pub fn actions(s: &App, item: Option<usize>) -> Vec<Action> {
    let Some(entry) = item.and_then(|i| state(s).chats.get(i)) else { return Vec::new() };
    let id = entry.id.0.clone();
    vec![
        Action { title: "Open Chat".into(), shortcut: Some("↵".into()), kind: Kind::Ai(AiAction::Resume { chat: id.clone() }) },
        Action { title: "Delete Chat".into(), shortcut: Some("ctrl+x".into()), kind: Kind::Ai(AiAction::Delete { chat: Some(id) }) },
        Action { title: "Delete All Chats".into(), shortcut: Some("ctrl+shift+x".into()), kind: Kind::Ai(AiAction::Delete { chat: None }) },
    ]
}
