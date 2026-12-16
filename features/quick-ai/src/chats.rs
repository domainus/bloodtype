//! Quick AI's chats on disk.
//!
//! The index (`<data>/ai/chats.json`) is read once at startup; each chat's turns are a blob
//! beside it (`<data>/ai/<id>.json`), written on every change of the current chat and read when
//! a chat opens. Chat History, the list of them, is the launcher's (`surfaces/quick_ai`).

use rycast_ai::chat::{CHATS, Chat, ChatId};
use rycast_control::{ErrorCode, Reply};

use crate::machine::Event;
use crate::{QuickAiHost, dispatch};

/// Saves a chat (the one showing, or one answering in the background) and moves it to the top
/// of the index. An empty chat isn't saved.
pub fn save(h: &mut dyn QuickAiHost, mut chat: Chat) {
    if chat.turns.is_empty() {
        return;
    }
    let st = h.services().store;
    // A reply still coming in is saved as it stands; read back later it shows as stopped.
    for turn in &mut chat.turns {
        if turn.reply.end == rycast_ai::chat::End::Open {
            turn.reply.end(rycast_ai::chat::End::Stopped);
        }
    }
    match chat.to_json() {
        Ok(bytes) => st.write_blob(&chat.id.blob(), bytes),
        // Never write an empty blob over the chat: it couldn't be opened again.
        Err(e) => eprintln!("rycast: couldn't save Quick AI chat {}: {e}", chat.id),
    }
    let ai = h.quick_ai_mut();
    let entry = chat.entry();
    ai.chats.retain(|e| e.id != entry.id);
    ai.chats.insert(0, entry);
    st.write(&CHATS, &ai.chats);
    h.chats_changed();
}

/// Reads one chat's turns. Blocking, but one small file (`rycast ai show <id>`).
pub fn read(h: &dyn QuickAiHost, id: &str) -> Option<Chat> {
    h.services().store.read_blob(&ChatId(id.to_owned()).blob()).and_then(|b| Chat::from_json(&b))
}

/// Makes chat `id` the current chat, read off the UI thread. Nothing when it already is.
pub fn resume(h: &mut dyn QuickAiHost, id: &str) {
    let m = &h.quick_ai().m;
    if m.chat.id.0 == id {
        return;
    }
    // Still answering in the background: it's here, as it is now.
    if let Some(live) = m.background.iter().find(|l| l.chat.id.0 == id) {
        let chat = live.chat.id.clone();
        return dispatch(h, Event::Focus(Some(chat)));
    }
    let services = h.services();
    let (st, post, id) = (services.store, services.post, ChatId(id.to_owned()));
    let job = move || match st.read_blob(&id.blob()).and_then(|b| Chat::from_json(&b)) {
        Some(chat) => post(Event::Resume(Ok(Box::new(chat)))),
        None => {
            eprintln!("rycast: Quick AI chat {id} is missing or unreadable");
            // Chats saved before 0.0.1-214 are empty files (their text blocks didn't serialize).
            post(Event::Resume(Err("This chat wasn't saved, so it can't be opened".into())));
        }
    };
    if let Err(e) = rune::task::spawn("rycast-ai-chat", job) {
        h.toast(format!("Couldn't open the chat: {e}"));
    }
}

/// Deletes chat `id`, or every chat. Deleting the current chat starts a new one.
pub fn delete(h: &mut dyn QuickAiHost, id: Option<&str>) -> Reply {
    let services = h.services();
    let (st, root) = (services.store, rycast_ai::attach::root(&services.data));
    // One still answering stops first (its interrupt goes out; its last save lands before the delete).
    let running: Vec<ChatId> = h.quick_ai().m.background.iter().map(|l| l.chat.id.clone()).chain(h.quick_ai().m.busy().then(|| h.quick_ai().m.chat.id.clone())).filter(|c| id.is_none_or(|id| c.0 == id)).collect();
    for chat in running {
        dispatch(h, Event::StopChat(chat));
    }
    let ai = h.quick_ai_mut();
    let doomed: Vec<ChatId> = ai.chats.iter().filter(|e| id.is_none_or(|id| e.id.0 == id)).map(|e| e.id.clone()).collect();
    if doomed.is_empty() && id.is_some() {
        return Reply::error(ErrorCode::NotFound, format!("no chat {}", id.unwrap_or_default()));
    }
    ai.chats.retain(|e| !doomed.contains(&e.id));
    for chat in &doomed {
        // Its files go with it (each turn's copies, in folders of their own).
        if let Some(c) = st.read_blob(&chat.blob()).and_then(|b| Chat::from_json(&b)) {
            for file in c.turns.iter().flat_map(|t| &t.files) {
                rycast_ai::attach::remove(&root, file);
            }
        }
        st.remove_blob(&chat.blob());
    }
    st.write(&CHATS, &ai.chats);
    if id.is_none() || doomed.contains(&ai.m.chat.id) {
        dispatch(h, Event::New { now_ms: rycast_platform::wall_ms() });
    }
    h.chats_changed();
    let n = doomed.len();
    Reply::done(if n == 1 { "deleted 1 chat".to_owned() } else { format!("deleted {n} chats") })
}
