//! Chat History: every Quick AI chat, newest first, in the launcher (↵ opens one, ⌃X deletes
//! it). The chats themselves are `rycast_feature_quick_ai::chats`.

use rune::Tx;
use rycast_control::proto::AiAction;
use rycast_feature_quick_ai::background::Standing;
use rycast_feature_quick_ai::{QuickAiHost, chats};

use crate::App;
use crate::launcher::action_spec::{ActionSpec, Actions};
use crate::launcher::actions::{Action, Kind, action};
use crate::launcher::views::{Accessory, AccessoryContent, EmptyView, Frame, Source, ViewData, ViewItem, ViewKind};

/// Opens chat `id` in Quick AI (Chat History's ↵, `rycast ai resume`).
pub fn resume(s: &mut App, id: &str, tx: &mut Tx) {
    if s.launcher.stack.last().is_some_and(|f| f.source == Source::AiHistory) {
        crate::launcher::view::pop(s, tx);
    }
    super::open(s, None, tx);
    chats::resume(s, id);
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
pub fn refresh(s: &mut App) {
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
    let m = &s.quick_ai().m;
    let items = s.quick_ai()
        .chats
        .iter()
        .map(|e| {
            // A chat still answering (showing or in the background) says where it is.
            let mut accessories: Vec<Accessory> = standing(s, &e.id).map(|w| Accessory { content: AccessoryContent::Tag(w.label().into()), ..Accessory::default() }).into_iter().collect();
            if e.id == m.chat.id {
                accessories.push(Accessory::text("Current"));
            }
            ViewItem {
                id: e.id.0.clone(),
                title: if e.title.is_empty() { "Untitled chat".into() } else { e.title.clone() },
                subtitle: Some(ago(now, e.updated_ms)),
                icon: rycast_catalog::Icon::Glyph("✦".into()),
                accessories,
                actions: Actions::flat(vec![ActionSpec::plugin("open", "Open Chat")]),
                ..ViewItem::default()
            }
        })
        .collect::<Vec<_>>();
    // Only with no chats at all: a search that finds none says "No Results" with its query.
    let empty = items.is_empty().then(|| EmptyView {
        title: Some("No Chats Yet".into()),
        description: Some("Ask Quick AI something (⇥ in root search) and the chat shows up here.".into()),
        icon: rycast_catalog::Icon::Glyph(rycast_ui::widgets::SPARKLE_GLYPH.into()),
        ..EmptyView::default()
    });
    ViewData { kind: ViewKind::List, title: Some("AI Chat History".into()), placeholder: Some("Search chats".into()), items, empty, ..ViewData::default() }
}

/// The badge of a chat answering (showing or in the background), or one that ended in the
/// background and hasn't been looked at.
fn standing(s: &App, id: &rycast_ai::chat::ChatId) -> Option<Standing> {
    let m = &s.quick_ai().m;
    if m.chat.id == *id {
        return m.busy().then(|| Standing::of(&m.run));
    }
    m.background.iter().find(|l| l.chat.id == *id).map(|l| l.standing())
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
    let Some(entry) = item.and_then(|i| s.quick_ai().chats.get(i)) else { return Vec::new() };
    let id = entry.id.0.clone();
    let running = matches!(standing(s, &entry.id), Some(Standing::Waiting | Standing::Running));
    let stop = running.then(|| action("Stop Chat", Some("cmd+."), Kind::Ai(AiAction::Stop { chat: Some(id.clone()) })));
    vec![
        action("Open Chat", Some("↵"), Kind::Ai(AiAction::Resume { chat: id.clone() })),
        action("Delete Chat", Some("ctrl+x"), Kind::Ai(AiAction::Delete { chat: Some(id) })),
        action("Delete All Chats", Some("ctrl+shift+x"), Kind::Ai(AiAction::Delete { chat: None })),
    ]
    .into_iter()
    .chain(stop)
    .collect()
}
