//! Quick AI's look: the transcript (questions, answers as Markdown, tool rows), OpenCode's
//! permission card, the composer's placeholder and footer hints, its keys and ⌘K actions.

use rune::{El, Key, KeyEvent, ScrollSpec, Tx, col, row, spacer, text};
use rycast_ai::chat::{Block, End, ToolState};
use rycast_ai::opencode::PermissionAsk;
use rycast_control::proto::{AiAction, AiDecision};
use rycast_ui::widgets::{ButtonStyle, button, card};
use rycast_ui::{Palette, type_};

use super::machine::{Run, Service};
use super::{Via, act, state};
use crate::App;
use crate::launcher::actions::{Action, Kind};

/// What OpenCode is asking to do, in a line.
pub fn asking(ask: &PermissionAsk) -> String {
    let what = match ask.action.strip_prefix("rycast_") {
        Some(tool) => format!("use Rycast's {tool} tool"),
        None => ask.action.clone(),
    };
    match ask.resources.as_slice() {
        [] => what,
        rs => format!("{what}: {}", rs.join(", ")),
    }
}

/// The composer's placeholder.
pub fn placeholder(s: &App) -> String {
    if state(s).m.chat.turns.is_empty() { "Ask anything…".into() } else { "Ask a follow-up…".into() }
}

/// The transcript, in place of the panel's rows.
pub fn transcript(s: &App, p: &Palette, area: El) -> El {
    let m = &state(s).m;
    let mut lines = col().key("transcript").w_full().gap(12.0).padding(16.0);
    if m.chat.turns.is_empty() {
        let line = match &m.service {
            Service::Unavailable(why) => why.message(),
            Service::Connecting => "Connecting to OpenCode…".into(),
            Service::Unknown | Service::Ready(_) => "Ask anything. OpenCode answers with your default model, and it can use Rycast: open apps, run commands, set hotkeys and aliases.".into(),
        };
        let ink = if matches!(m.service, Service::Unavailable(_)) { p.danger } else { p.text_weak };
        return area.child(col().key("ai-empty").w_full().grow(1.0).center().gap(10.0).child(text("✦").font(type_::TITLE).color(p.text_weak)).child(text(line).font(type_::BODY).color(ink).wrap().px(40.0)));
    }
    let last = m.chat.turns.len() - 1;
    for (i, turn) in m.chat.turns.iter().enumerate() {
        lines = lines.child(row().key(format!("q-{i}")).w_full().child(spacer()).child(card(p).child(text(turn.prompt.as_str()).font(type_::BODY).color(p.text_strong).wrap())));
        let mut answer = col().key(format!("a-{i}")).w_full().gap(8.0);
        for (b, block) in turn.reply.blocks.iter().enumerate() {
            answer = match block {
                Block::Text(t) => crate::launcher::view::markdown(s, &plain(t), p, answer),
                Block::Tool { name, state, .. } => {
                    let (mark, ink) = match state {
                        ToolState::Running => ("◌", p.text_weak),
                        ToolState::Done => ("✓", p.text_weak),
                        ToolState::Failed => ("✕", p.danger),
                    };
                    answer.child(row().key(format!("tool-{i}-{b}")).gap(6.0).child(text(mark).font(type_::LABEL).color(ink)).child(text(tool_title(name)).font(type_::LABEL).color(ink)))
                }
            };
        }
        let note = match (&turn.reply.end, i == last, &m.run) {
            (End::Failed(e), ..) => Some((e.clone(), p.danger)),
            (End::Stopped, ..) => Some(("Stopped".into(), p.text_weak)),
            (End::Open, true, Run::Queued { .. }) => Some(("Connecting to OpenCode…".into(), p.text_weak)),
            (End::Open, true, Run::Sending | Run::Answering) if turn.reply.blocks.is_empty() => Some(("Thinking…".into(), p.text_weak)),
            _ => None,
        };
        if let Some((line, ink)) = note {
            answer = answer.child(text(line).font(type_::LABEL).color(ink).wrap());
        }
        lines = lines.child(answer);
    }
    if let Run::Approving { ask } = &m.run {
        lines = lines.child(approval(ask, p));
    }
    area.padding(0.0).child(lines.scroll(ScrollSpec::stick_bottom()).grow(1.0))
}

/// Answer text as the panel draws it: `**bold**` and `` `code` `` marks dropped (the panel has
/// one weight) and `- ` list items as bullets, outside code fences.
fn plain(md: &str) -> String {
    let mut out = String::with_capacity(md.len());
    let mut fenced = false;
    for line in md.split_inclusive('\n') {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            out.push_str(line);
            continue;
        }
        if fenced {
            out.push_str(line);
            continue;
        }
        let indent = line.len() - line.trim_start().len();
        let body = match line.trim_start().strip_prefix("- ").or_else(|| line.trim_start().strip_prefix("* ")) {
            Some(item) => format!("{}• {item}", &line[..indent]),
            None => line.to_owned(),
        };
        out.push_str(&body.replace("**", "").replace("__", "").replace('`', ""));
    }
    out
}

/// A tool call's row: Rycast's own tools by their command, others as OpenCode names them.
fn tool_title(name: &str) -> String {
    match name.strip_prefix("rycast_") {
        Some(tool) => format!("Rycast · {}", tool.replace('_', " ")),
        None => name.to_owned(),
    }
}

fn approval(ask: &PermissionAsk, p: &Palette) -> El {
    let decide = |d: AiDecision| move |s: &mut App, tx: &mut Tx| drop(act(s, AiAction::Allow { decision: d }, Via::Panel, tx));
    let mut c = card(p).key("approval").child(text(format!("OpenCode wants to {}", asking(ask))).font(type_::BODY).color(p.text_strong).w_full().wrap());
    if let Some(message) = &ask.message {
        c = c.child(text(message.as_str()).font(type_::LABEL).color(p.text_weak).w_full().wrap());
    }
    c.child(
        row()
            .w_full()
            .gap(8.0)
            .child(spacer())
            .child(button("deny", "Deny", ButtonStyle::Plain, p).on_press_tx(decide(AiDecision::Deny)))
            .child(button("always", "Always Allow", ButtonStyle::Plain, p).on_press_tx(decide(AiDecision::Always)))
            .child(button("once", "Allow Once", ButtonStyle::Primary, p).on_press_tx(decide(AiDecision::Once))),
    )
}

/// The footer's key hints.
pub fn hints(s: &App) -> &'static [(&'static str, &'static str)] {
    match state(s).m.run {
        Run::Approving { .. } => &[("Allow Once", "↵"), ("Always", "⌘↵"), ("Deny", "esc")],
        Run::Sending | Run::Answering | Run::Queued { .. } => &[("Stop", "⌘."), ("Actions", "⌘K"), ("Back", "esc")],
        Run::Idle => &[("Ask", "↵"), ("Paste Answer", "⌘↵"), ("Actions", "⌘K")],
    }
}

/// The ⌘K actions while Quick AI shows. Their shortcuts work without opening the panel.
pub fn actions(s: &App) -> Vec<Action> {
    let m = &state(s).m;
    let action = |title: &str, shortcut: &str, a: AiAction| Action { title: title.to_owned(), shortcut: Some(shortcut.to_owned()), kind: Kind::Ai(a) };
    let mut list = Vec::new();
    if m.busy() {
        list.push(action("Stop", "cmd+.", AiAction::Stop));
    }
    if m.chat.last_answer().is_some() {
        list.push(action("Paste Answer", "cmd+enter", AiAction::Paste));
        list.push(action("Copy Answer", "cmd+shift+c", AiAction::Copy));
    }
    if !m.busy() && !m.chat.turns.is_empty() {
        list.push(action("Ask Again", "cmd+r", AiAction::Regenerate));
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
    if !super::showing(s) || !matches!(s.launcher.phase, Phase::Open { .. }) || !matches!(state(s).m.run, Run::Approving { .. }) {
        return None;
    }
    let decision = match ev.key {
        Key::Enter if m.cmd || m.ctrl => AiDecision::Always,
        Key::Enter => AiDecision::Once,
        Key::Escape => AiDecision::Deny,
        _ => return None,
    };
    act(s, AiAction::Allow { decision }, Via::Panel, tx);
    Some(true)
}
