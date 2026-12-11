//! Quick AI's keys and ⌘K actions in the launcher.

use rune::{Key, KeyEvent, Tx};
use rycast_control::proto::{AiAction, AiDecision};
use rycast_feature_quick_ai::machine::Run;
use rycast_feature_quick_ai::{QuickAiHost, Via};

use crate::App;
use crate::launcher::actions::{Action, Kind};

/// The ⌘K actions while Quick AI shows. Their shortcuts work without opening the panel.
pub fn actions(s: &App) -> Vec<Action> {
    let m = &s.quick_ai().m;
    let action = |title: &str, shortcut: &str, a: AiAction| crate::launcher::actions::action(title, Some(shortcut), Kind::Ai(a));
    let mut list = Vec::new();
    if m.busy() {
        list.push(action("Stop", "cmd+.", AiAction::Stop));
    }
    if m.chat.last_answer().is_some() {
        list.push(action("Paste Answer", "cmd+enter", AiAction::Paste));
        list.push(action("Copy Answer", "cmd+shift+c", AiAction::Copy { turn: None }));
    }
    if !m.busy() && !m.chat.turns.is_empty() {
        list.push(action("Ask Again", "cmd+r", AiAction::Regenerate));
    }
    // The code the answer ran, kept as a command that reruns it with no model.
    if !m.busy() && m.chat.turns.iter().any(|t| t.reply.program().is_some()) {
        list.push(action("Save as Command", "cmd+s", AiAction::Save { turn: None, title: None }));
    }
    list.push(action("New Chat", "cmd+n", AiAction::New));
    list.push(action("Chat History", "cmd+y", AiAction::History));
    list
}

/// ⇥ in root search asks the query (Tinycast's `Tab` handoff); empty, it just opens Quick AI.
/// Taken from the window before focus traversal sees it (`shell::window`).
pub fn tab(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let m = ev.mods;
    let plain = !m.cmd && !m.ctrl && !m.alt && !m.shift;
    if ev.key != Key::Tab || !plain || !s.launcher.stack.is_empty() || !matches!(s.launcher.phase, crate::launcher::Phase::Open { .. }) {
        return false;
    }
    // "@li" ⇥ completes the mention, as ↵ does.
    if let crate::launcher::Phase::Open { picked } = s.launcher.phase
        && let Some(crate::launcher::items::Target::Mention(server)) = crate::launcher::items::rows(s).get(picked).map(|r| r.target.clone())
    {
        super::menus::complete(s, &server, tx);
        return true;
    }
    let query = s.launcher.query.text.clone();
    s.launcher.query.clear();
    super::from_root(s, &query, tx);
    true
}

/// Keys Quick AI takes before the launcher's own: the approval card's. `None` leaves the key to
/// the launcher.
pub fn key(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> Option<bool> {
    use crate::launcher::Phase;
    let m = ev.mods;
    if !super::showing(s) || !matches!(s.launcher.phase, Phase::Open { .. }) || !matches!(s.quick_ai().m.run, Run::Approving { .. }) {
        return None;
    }
    let decision = match ev.key {
        Key::Enter if m.cmd || m.ctrl => AiDecision::Always,
        Key::Enter => AiDecision::Once,
        Key::Escape => AiDecision::Deny,
        _ => return None,
    };
    super::act(s, AiAction::Allow { decision }, Via::Panel, tx);
    Some(true)
}
