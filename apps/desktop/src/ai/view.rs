//! Quick AI's look: the transcript (questions, answers as Markdown, tool rows), OpenCode's
//! permission card, the composer's placeholder and footer hints, its keys and ⌘K actions.

use rune::{Color, El, Key, KeyEvent, Live, ScrollPos, ScrollSpec, Tx, col, el, row, spacer, text};
use rycast_ai::chat::{Block, End, ToolState};
use rycast_ai::opencode::PermissionAsk;
use rycast_control::proto::{AiAction, AiDecision};
use rycast_ui::widgets::{ButtonStyle, button, card};
use rycast_ui::{Palette, metrics, type_};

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

/// The transcript, in place of the panel's rows. After Tinycast's Quick AI (questions in
/// right-hand bubbles, a copy button and the time under each answer, a ↓ button when the
/// newest line is out of sight) and Raycast's (quiet tool lines, long questions folded behind
/// "Show more"). It runs under the action bar and fades there, as the launcher's lists do.
pub fn transcript(s: &App, p: &Palette, area: El) -> El {
    let ai = state(s);
    let m = &ai.m;
    if m.chat.turns.is_empty() {
        let line = match &m.service {
            Service::Unavailable(why) => why.message(),
            Service::Connecting => "Connecting to OpenCode…".into(),
            Service::Unknown | Service::Ready(_) => "Ask anything. OpenCode answers with the model at the top right (⌘P picks another), and it can use Rycast: open apps, run commands, set hotkeys and aliases.".into(),
        };
        let ink = if matches!(m.service, Service::Unavailable(_)) { p.danger } else { p.secondary_text };
        return area.pb(metrics::FOOT_H).child(col().key("ai-empty").w_full().grow(1.0).center().gap(10.0).child(text("✦").font(type_::TITLE).color(p.secondary_text)).child(text(line).font(type_::BODY).color(ink).wrap().px(40.0)));
    }
    let mut lines = col().key("transcript-lines").w_full().gap(14.0).px(24.0).pt(12.0).pb(metrics::FOOT_H + 16.0);
    let last = m.chat.turns.len() - 1;
    for (i, turn) in m.chat.turns.iter().enumerate() {
        lines = lines.child(question(i, &turn.prompt, ai.unfolded(i), p));
        let mut answer = col().key(format!("a-{i}")).w_full().gap(8.0);
        for (b, block) in turn.reply.blocks.iter().enumerate() {
            answer = match block {
                Block::Text(t) => {
                    use crate::launcher::markdown::{Flow, render};
                    let flow = if i == last && turn.reply.end == End::Open { Flow::Streaming } else { Flow::Whole };
                    render(s, &format!("a{i}-{b}"), t, flow, p, answer)
                }
                Block::Tool { name, state, .. } => answer.child(tool_line(i, b, name, *state, p)),
            };
        }
        let note = match (&turn.reply.end, i == last, &m.run) {
            (End::Failed(e), ..) => Some((e.clone(), p.danger)),
            (End::Stopped, ..) => Some(("Stopped".into(), p.secondary_text)),
            (End::Open, true, Run::Queued { .. }) => Some(("Connecting to OpenCode…".into(), p.secondary_text)),
            (End::Open, true, Run::Sending | Run::Answering) if turn.reply.blocks.is_empty() => Some(("Thinking…".into(), p.secondary_text)),
            _ => None,
        };
        if let Some((line, ink)) = note {
            answer = answer.child(text(line).font(type_::LABEL).color(ink).wrap());
        }
        if turn.reply.end != End::Open {
            answer = answer.child(answer_foot(i, turn.asked_ms, m.chat.answer(i).is_some(), p));
        }
        lines = lines.child(answer);
    }
    if let Run::Approving { ask } = &m.run {
        lines = lines.child(approval(ask, p));
    }
    let away = ai.away.clone();
    let scroller = col().key(TRANSCRIPT).w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::stick_bottom()).on_scroll_offset(move |at: ScrollPos| {
        away.set(if at.max[1] - at.offset[1] > 24.0 { 1.0 } else { 0.0 });
    });
    area.padding(0.0).gap(0.0).child(scroller.child(lines)).child(to_bottom(&ai.away, p))
}

/// The transcript's scroll viewport.
const TRANSCRIPT: &str = "transcript";

/// A question longer than this folds behind "Show more" (Raycast's Quick AI).
const FOLD_AT: usize = 280;

/// A question in a bubble at the right, as wide as its text up to two thirds of the panel.
fn question(i: usize, prompt: &str, unfolded: bool, p: &Palette) -> El {
    let folds = prompt.chars().count() > FOLD_AT || prompt.lines().count() > 6;
    let shown = match folds && !unfolded {
        true => {
            let head: String = prompt.lines().take(6).collect::<Vec<_>>().join("\n").chars().take(FOLD_AT).collect();
            format!("{}…", head.trim_end())
        }
        false => prompt.to_owned(),
    };
    let mut bubble = col().key(format!("q-{i}")).max_w(metrics::PANEL.0 * 2.0 / 3.0).px(12.0).py(8.0).gap(6.0).radius(12.0).fill(p.control).child(text(shown).font(type_::BODY).color(p.text).wrap());
    if folds {
        let label = if unfolded { "Show less" } else { "Show more" };
        bubble = bubble.child(row().w_full().child(spacer()).child(text(label).key(format!("fold-{i}")).font(type_::LABEL).color(p.secondary_text).on_press(move |s: &mut App| super::unfold(s, i))).child(spacer()));
    }
    row().key(format!("qrow-{i}")).w_full().child(spacer()).child(bubble)
}

/// A tool call, as a quiet line (Raycast's "Search web: …").
fn tool_line(i: usize, b: usize, name: &str, state: ToolState, p: &Palette) -> El {
    let (mark, ink) = match state {
        ToolState::Running => ("◌", p.secondary_text),
        ToolState::Done => ("✓", p.secondary_text),
        ToolState::Failed => ("✕", p.danger),
    };
    let badge = row().size(18.0, 18.0).center().radius(9.0).fill(p.control).child(text(mark).font(type_::CAP).color(ink));
    row().key(format!("tool-{i}-{b}")).gap(8.0).center_y().child(badge).child(text(tool_title(name)).font(type_::LABEL).color(ink))
}

/// Under a finished answer: a copy button and when it was asked (Tinycast).
fn answer_foot(i: usize, asked_ms: u64, copyable: bool, p: &Palette) -> El {
    let mut foot = row().key(format!("foot-{i}")).gap(8.0).center_y();
    if copyable {
        let copy = row().key(format!("copy-{i}")).size(24.0, 24.0).center().radius(6.0).help("Copy Answer").child(copy_glyph(p.secondary_text));
        foot = foot.child(copy.on_press_tx(move |s: &mut App, tx: &mut Tx| drop(act(s, AiAction::Copy { turn: Some(i + 1) }, Via::Panel, tx))));
    }
    match clock(asked_ms) {
        Some(at) => foot.child(text(at).font(type_::CAP).color(p.tertiary_text)),
        None => foot,
    }
}

/// Two overlapping pages, the usual copy mark (the UI font has no glyph for it): the back
/// page's visible edges, then the front page's outline.
fn copy_glyph(ink: Color) -> El {
    const W: f32 = 1.25;
    let edge = |l: f32, t: f32, w: f32, h: f32| el().size(w, h).fill(ink).pin(Some(l), Some(t), None, None);
    el().size(13.0, 13.0)
        .child(edge(0.0, 0.0, 9.0, W))
        .child(edge(0.0, 0.0, W, 9.0))
        .child(edge(9.0 - W, 0.0, W, 4.0))
        .child(edge(0.0, 9.0 - W, 4.0, W))
        .child(el().size(9.0, 9.0).radius(1.5).border(W, ink).pin(Some(4.0), Some(4.0), None, None))
}

/// When a question was asked: the time today, else the day and time.
fn clock(ms: u64) -> Option<String> {
    use jiff::tz::TimeZone;
    let at = jiff::Timestamp::from_millisecond(i64::try_from(ms).ok().filter(|ms| *ms > 0)?).ok()?.to_zoned(TimeZone::system());
    let today = jiff::Zoned::now().date() == at.date();
    Some(at.strftime(if today { "%-I:%M %p" } else { "%b %-d, %-I:%M %p" }).to_string())
}

/// The ↓ button that scrolls back to the newest line; it shows while that line is out of sight.
fn to_bottom(away: &Live<f32>, p: &Palette) -> El {
    let button = row().key("to-bottom").size(28.0, 28.0).center().radius(14.0).fill(p.raised).border(1.0, p.border).child(text("↓").font(type_::LABEL).color(p.secondary_text));
    let button = button.live_opacity(away).on_press_tx(|_: &mut App, tx: &mut Tx| tx.scroll_to_bottom(TRANSCRIPT));
    row().key("to-bottom-band").w_full().pin(Some(0.0), None, Some(0.0), Some(metrics::FOOT_H + 6.0)).child(spacer()).child(button).child(spacer())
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
    let mut c = card(p).key("approval").child(text(format!("OpenCode wants to {}", asking(ask))).font(type_::BODY).color(p.text).w_full().wrap());
    if let Some(message) = &ask.message {
        c = c.child(text(message.as_str()).font(type_::LABEL).color(p.secondary_text).w_full().wrap());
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
        Run::Idle => &[("Send", "↵"), ("Actions", "⌘K")],
    }
}

/// The ⌘K actions while Quick AI shows. Their shortcuts work without opening the panel.
pub fn actions(s: &App) -> Vec<Action> {
    let m = &state(s).m;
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
