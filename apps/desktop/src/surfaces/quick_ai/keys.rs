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
        list.push(action("Stop", "cmd+.", AiAction::Stop { chat: None }));
    }
    // Chats still answering behind this one (⌘N, ⇥ and Chat History leave them running).
    if let Some(i) = rycast_feature_quick_ai::background::next(m) {
        let title = rycast_feature_quick_ai::background::short(&m.background[i].chat.title);
        list.push(action(&format!("Go to “{title}”"), "cmd+j", AiAction::Switch));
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

/// ⌘V in the composer: files copied in Finder, or a picture alone (a screenshot), go into the
/// tray; text pastes as usual (it wins over the picture of itself a document's copy carries).
/// Rune reads the clipboard (`ClipboardContent`); `false` leaves the paste to the field.
pub fn paste(s: &mut App, content: &rune::ClipboardContent, _tx: &mut Tx) -> bool {
    use rycast_feature_quick_ai::machine::{Event, Pasted};
    if !super::showing(s) {
        return false;
    }
    let pasted: Vec<(String, Pasted)> = if !content.files().is_empty() {
        content.files().iter().map(|f| (f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), Pasted::File(f.clone()))).collect()
    } else if !content.text().is_empty() {
        return false;
    } else if let Some(image) = content.image() {
        vec![("Image".to_owned(), Pasted::Image(std::sync::Arc::from(image.png())))]
    } else {
        return false;
    };
    rycast_feature_quick_ai::dispatch(s, Event::Attach(pasted));
    true
}

/// Keys Quick AI takes before the launcher's own: ⌫ in an empty field takes the last file out of
/// the tray (before it would go back), and the approval card's keys. `None` leaves the key to
/// the launcher.
pub fn key(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> Option<bool> {
    use crate::launcher::Phase;
    let m = ev.mods;
    if !super::showing(s) || !matches!(s.launcher.phase, Phase::Open { .. }) {
        return None;
    }
    if ev.key == Key::Backspace && s.launcher.query.text.is_empty()
        && let Some(last) = s.quick_ai().m.tray.last().map(|d| d.id())
    {
        rycast_feature_quick_ai::dispatch(s, rycast_feature_quick_ai::machine::Event::Unattach(last));
        return Some(true);
    }
    if let Run::Asked(asked) = &s.quick_ai().m.run {
        use rycast_feature_quick_ai::asked::Input;
        use rycast_feature_quick_ai::machine::Event;
        let plain = !m.cmd && !m.ctrl && !m.alt;
        // 1–9 pick an option while nothing is typed (typed digits are an answer).
        let digit = match &ev.key {
            Key::Text(t) if plain && s.launcher.query.text.is_empty() && t.chars().count() == 1 => t.chars().next().and_then(|c| c.to_digit(10)).filter(|d| *d >= 1).map(|d| d as usize - 1),
            _ => None,
        };
        let field = asked.field();
        let input = match (ev.key.clone(), digit.and_then(|d| field.and_then(|f| f.options().get(d)))) {
            (_, Some(choice)) if matches!(field.map(|f| &f.kind), Some(rycast_ai::forms::Kind::Several { .. })) => Event::Answer(Input::Toggle(choice.value.clone())),
            (_, Some(choice)) => Event::Answer(Input::Pick(choice.value.clone())),
            (Key::Escape, None) => Event::Dismiss,
            (Key::Up, None) if plain => Event::Answer(Input::Move(-1)),
            (Key::Down, None) if plain => Event::Answer(Input::Move(1)),
            _ => return None,
        };
        rycast_feature_quick_ai::dispatch(s, input);
        return Some(true);
    }
    if !matches!(s.quick_ai().m.run, Run::Approving { .. }) {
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
