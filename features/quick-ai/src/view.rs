//! Quick AI's look: the transcript (questions, answers as Markdown, tool rows), OpenCode's
//! permission card, the composer's placeholder and footer hints. The launcher draws them
//! (`apps/desktop/src/surfaces/quick_ai`), which also owns Quick AI's keys and ⌘K actions.

use rune::{El, ScrollSpec, Tx, col, el, row, spacer, text};
use rycast_ai::chat::{Attachment, Block, End};
use rycast_ai::opencode::PermissionAsk;
use rycast_control::proto::{AiAction, AiDecision};
use rycast_ui::widgets::{ButtonStyle, button, card, copy_glyph, keys};
use rycast_ui::{Palette, metrics, type_};

use crate::QuickAiHost;
use crate::machine::{Draft, Run, Service};

/// What OpenCode is asking to do, in a line.
pub fn asking(ask: &PermissionAsk) -> String {
    let what = wish(ask);
    match ask.resources.as_slice() {
        [] => what,
        rs => format!("{what}: {}", rs.join(", ")),
    }
}

/// What OpenCode asks to do. Rycast's tools are its commands (`hotkeys_bind` is
/// `rycast hotkeys bind`), so it names the command.
fn wish(ask: &PermissionAsk) -> String {
    match ask.action.strip_prefix("rycast_") {
        Some(tool) => format!("run Rycast's “{}” command", tool.replace('_', " ")),
        None => ask.action.clone(),
    }
}

/// The composer's placeholder.
pub fn placeholder(h: &dyn QuickAiHost) -> String {
    let m = &h.quick_ai().m;
    match (m.chat.scope.is_empty(), m.chat.turns.is_empty()) {
        _ if matches!(&m.run, Run::Asked(a) if a.field().is_some_and(|f| f.typed())) => "Type your answer…".into(),
        (true, true) => "Ask anything…".into(),
        (true, false) => "Ask a follow-up…".into(),
        (false, true) => format!("Ask {}…", rycast_ai::servers::labels(&m.chat.scope, m.servers.list())),
        (false, false) => format!("Ask {} a follow-up…", rycast_ai::servers::labels(&m.chat.scope, m.servers.list())),
    }
}

/// The transcript, in place of the panel's rows. After Tinycast's Quick AI (questions in
/// right-hand bubbles, a copy button and the time under each answer, a ↓ button when the
/// newest line is out of sight) and Raycast's (quiet tool lines, long questions folded behind
/// "Show more"). It runs under the action bar and fades there, as the launcher's lists do.
pub fn transcript<H: QuickAiHost + 'static>(h: &H, p: &Palette, area: El) -> El {
    let ai = h.quick_ai();
    let m = &ai.m;
    if m.chat.turns.is_empty() {
        // Kept as plain as Tinycast's empty Quick AI chat: a sparkle, what
        // to do, and the key that sends. Only a missing service says more.
        if let Service::Unavailable(why) = &m.service {
            // A missing service as the launcher's other empty states: a tile, a headline and
            // what to do, with ↵ (the bar says Try Again) to look again.
            let tile = rycast_ui::widgets::empty_tile(sparkle(28.0, p), p);
            return area.child(rycast_ui::widgets::empty_state(Some(tile), why.title(), Some(&why.message()), p));
        }
        let line = match &m.service {
            Service::Connecting => "Connecting to OpenCode…".into(),
            _ if !m.chat.scope.is_empty() => format!("Ask {}", rycast_ai::servers::labels(&m.chat.scope, m.servers.list())),
            _ => "Ask anything".into(),
        };
        let mut empty = col().key("ai-empty").w_full().grow(1.0).center().gap(10.0).child(sparkle(30.0, p)).child(text(line).font(type_::body()).color(p.secondary_text).wrap().px(40.0));
        if let Service::Unknown | Service::Ready(_) = m.service {
            // A few questions that show Quick AI can work Rycast, not only answer: one press asks.
            if m.chat.scope.is_empty() {
                empty = empty.child(starters::<H>(p));
            }
            empty = empty.child(row().gap(8.0).center_y().child(text("Send a message").font(type_::label()).color(p.tertiary_text)).child(keys("↵", p)));
        }
        return area.pb(metrics::foot_height()).children(behind::<H>(h, p)).child(empty);
    }
    let mut lines = col().key("transcript-lines").w_full().gap(14.0).px(24.0).pt(12.0).pb(metrics::foot_height() + 16.0);
    let last = m.chat.turns.len() - 1;
    for (i, turn) in m.chat.turns.iter().enumerate() {
        lines = lines.child(question::<H>(h, i, turn, ai.unfolded(i), p));
        let mut answer = col().key(format!("a-{i}")).w_full().gap(8.0);
        // Live while it's the last turn, still open and the run is on it.
        let live = i == last && turn.reply.end == End::Open && m.busy();
        for (b, block) in turn.reply.blocks.iter().enumerate() {
            if let Block::Text(t) = block {
                answer = h.markdown(&format!("a{i}-{b}"), t, live, p, answer);
            }
        }
        // Live, the status line under the answer shimmers "Working" (hidden while the approval
        // card asks instead); done, the calls fold into one line in its place, so nothing above
        // it moves when the answer ends.
        let used_tools = turn.reply.blocks.iter().any(|b| matches!(b, Block::Tool { .. }));
        if live && !matches!(m.run, Run::Approving { .. } | Run::Asked(_)) {
            answer = answer.child(rycast_ui::motion::fade(crate::status::line(format!("status-{i}"), p)));
        } else if !live && used_tools {
            answer = answer.child(rycast_ui::motion::fade(crate::status::tools(format!("tools-{i}"), &turn.reply, p)));
        }
        // How an answer ended short, as the tool line reads: a small badge, then the words.
        let note = match &turn.reply.end {
            End::Failed(e) => Some((e.clone(), "!", p.danger)),
            End::Stopped => Some(("Stopped".into(), "■", p.secondary_text)),
            End::Open | End::Done => None,
        };
        if let Some((line, mark, ink)) = note {
            let badge = row().size(18.0, 18.0).center().radius(9.0).fill(ink.alpha(ink.a * 0.16)).child(text(mark).font(type_::cap()).color(ink));
            answer = answer.child(rycast_ui::motion::fade(row().key(format!("end-{i}")).w_full().gap(8.0).items_start().child(badge.mt(1.0)).child(text(line).font(type_::label()).color(p.secondary_text).wrap().grow(1.0).min_w(0.0))));
        }
        if turn.reply.end != End::Open {
            answer = answer.child(rycast_ui::motion::fade(answer_foot::<H>(i, turn.asked_ms, m.chat.answer(i).is_some(), p)));
        }
        lines = lines.child(answer);
    }
    match &m.run {
        Run::Approving { ask } => lines = lines.child(approval::<H>(ask, p)),
        Run::Asked(asked) => lines = lines.child(question_card::<H>(h, asked, p)),
        _ => {}
    }
    // Reported only when it flips, so scrolling rebuilds nothing.
    let scroller = col().key(TRANSCRIPT).w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::stick_bottom()).scroll_edge_fade(24.0).on_scroll_tail_gap_if(24.0, |s: &mut H, far| {
        let tail = if far { crate::Tail::ScrolledUp } else { crate::Tail::AtNewest };
        let ai = s.quick_ai_mut();
        let changed = ai.tail != tail;
        ai.tail = tail;
        changed
    });
    area.padding(0.0).gap(0.0).children(behind::<H>(h, p)).child(scroller.child(lines))
}

/// The chats running behind this one, in a line over the transcript: the one ⌘J goes to (one
/// waiting on the user first) and how many more. A press goes there too.
fn behind<H: QuickAiHost + 'static>(h: &H, p: &Palette) -> Option<El> {
    use crate::background::Standing;
    let m = &h.quick_ai().m;
    let live = &m.background[crate::background::next(m)?];
    let (word, ink) = match (live.standing(), live.end()) {
        (Standing::Waiting, _) => ("needs you", p.accent),
        (Standing::Running, _) => ("is still working", p.secondary_text),
        (Standing::Ended, End::Failed(_)) => ("failed", p.danger),
        (Standing::Ended, End::Stopped) => ("stopped", p.secondary_text),
        (Standing::Ended, End::Done | End::Open) => ("is done", p.green),
    };
    let more = match m.background.len() - 1 {
        0 => String::new(),
        n => format!("  ·  {n} more"),
    };
    let dot = el().size(7.0, 7.0).radius(3.5).fill(ink);
    // The title gives way first, so what it's doing always shows.
    let title = if live.chat.title.is_empty() { "Untitled chat" } else { live.chat.title.as_str() };
    let words = row()
        .grow(1.0)
        .min_w(0.0)
        .child(text(format!("“{title}")).font(type_::label()).color(p.text).truncate().min_w(0.0))
        .child(text(format!("” {word}{more}")).font(type_::label()).color(p.secondary_text));
    let line = row()
        .key("background-chats")
        .w_full()
        .h(30.0)
        .px(12.0)
        .gap(8.0)
        .center_y()
        .radius(8.0)
        .fill(p.control)
        .hover_fill(p.selection)
        .help("Go to that chat")
        .child(dot)
        .child(words)
        .child(keys("⌘J", p))
        .on_press_tx(|s: &mut H, tx: &mut Tx| s.act(AiAction::Switch, tx));
    Some(row().w_full().px(16.0).pt(8.0).child(rycast_ui::motion::fade(line)))
}

/// Questions an empty chat offers, each asking Rycast's own tools to do something.
const STARTERS: [&str; 3] = ["Which hotkeys have I set?", "Give my browser the alias b", "Make a quicklink that searches GitHub"];

fn starters<H: QuickAiHost + 'static>(p: &Palette) -> El {
    let mut chips = row().key("starters").gap(8.0).center().pt(6.0).pb(4.0);
    for (n, ask) in STARTERS.iter().enumerate() {
        let chip = row()
            .key(format!("starter-{n}"))
            .h(28.0)
            .px(12.0)
            .radius(14.0)
            .center_y()
            .border(1.0, p.border)
            .hover_fill(p.control)
            .press_scale(0.96)
            .child(text(*ask).font(type_::label()).color(p.secondary_text))
            .on_press_tx(move |s: &mut H, tx: &mut Tx| s.act(AiAction::Open { prompt: Some((*ask).to_owned()), ask: true }, tx));
        chips = chips.child(chip);
    }
    chips
}

/// The transcript's scroll viewport.
const TRANSCRIPT: &str = "transcript";

/// A question longer than this folds behind "Show more" (Raycast's Quick AI).
const FOLD_AT: usize = 280;

/// A question in a bubble at the right, as wide as its text up to two thirds of the panel.
fn question<H: QuickAiHost + 'static>(h: &H, i: usize, turn: &rycast_ai::chat::Turn, unfolded: bool, p: &Palette) -> El {
    let prompt = turn.prompt.as_str();
    let folds = prompt.chars().count() > FOLD_AT || prompt.lines().count() > 6;
    let shown = match folds && !unfolded {
        true => {
            let head: String = prompt.lines().take(6).collect::<Vec<_>>().join("\n").chars().take(FOLD_AT).collect();
            format!("{}…", head.trim_end())
        }
        false => prompt.to_owned(),
    };
    let mut bubble = col().key(format!("q-{i}")).max_w(metrics::PANEL.0 * 2.0 / 3.0).px(12.0).py(8.0).gap(6.0).radius(12.0).fill(p.selection).child(text(shown).font(type_::body()).color(p.text).wrap());
    if folds {
        let label = if unfolded { "Show less" } else { "Show more" };
        bubble = bubble.child(row().w_full().child(spacer()).child(text(label).key(format!("fold-{i}")).font(type_::label()).color(p.secondary_text).on_press(move |s: &mut H| crate::unfold(s, i))).child(spacer()));
    }
    // The files sent with it sit over the bubble at the right, as they sat in the composer
    // (ChatGPT's and Claude's apps); a question of only files has no bubble.
    let mut sent = col().key(format!("qcol-{i}")).gap(6.0).items_end();
    if !turn.files.is_empty() {
        let mut strip = row().key(format!("qfiles-{i}")).gap(6.0);
        for (n, file) in turn.files.iter().enumerate() {
            strip = strip.child(tile(h, file, SENT_THUMB, p).key(format!("qfile-{i}-{n}")));
        }
        sent = sent.child(strip);
    }
    if !prompt.trim().is_empty() {
        sent = sent.child(bubble);
    }
    // It grows out of the field it was typed in (top right), the way it was sent.
    row().key(format!("qrow-{i}")).w_full().child(spacer()).child(rycast_ui::motion::sent(sent, (1.0, 0.0)))
}

/// How tall a file's tile is over a sent question, and in the composer's tray.
const SENT_THUMB: f32 = 88.0;
const DRAFT_THUMB: f32 = 48.0;

/// A file as a tile `side` tall: a picture as a rounded square thumbnail, cropped to fill it,
/// with a hairline so a white screenshot still reads as a tile on a light panel; any other file
/// as its icon, its name and its kind.
fn tile(h: &dyn QuickAiHost, file: &Attachment, side: f32, p: &Palette) -> El {
    let r = (side * 0.18).round().min(12.0);
    let frame = el().h(side).radius(r).clip_rounded(r).fill(p.control).border(1.0, p.border);
    if file.is_image() {
        // The hairline over the picture, or a picture as dark as the panel loses its edge.
        let edge = el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).radius(r).border(1.0, p.border);
        return el().size(side, side).radius(r).clip_rounded(r).fill(p.control).child(h.picture(&file.path, side, side, p)).child(edge);
    }
    let icon = (side * 0.5).round();
    let words = col().gap(2.0).min_w(0.0).child(text(file.name.as_str()).font(type_::label()).color(p.text).truncate()).child(text(kind(file)).font(type_::cap()).color(p.tertiary_text).truncate());
    let chip = row().h(side).px(10.0).gap(8.0).center_y().max_w(220.0).child(h.file_icon(&file.path, icon, p)).child(words);
    frame.child(chip)
}

/// A file's kind in a word or two: its extension, or what its type says.
fn kind(file: &Attachment) -> String {
    match std::path::Path::new(&file.name).extension() {
        Some(ext) => ext.to_string_lossy().to_uppercase(),
        None if file.mime.starts_with("text/") => "Text".into(),
        None => "File".into(),
    }
}

/// The composer's tray under the search field: a tile per file waiting to be sent, each with
/// an × to take it out (Raycast's AI Chat attachments; Tinycast has none). `None` with nothing
/// attached, so the field sits as it always has.
pub fn tray<H: QuickAiHost + 'static>(h: &H, px: f32, p: &Palette) -> Option<El> {
    let drafts = &h.quick_ai().m.tray;
    if drafts.is_empty() {
        return None;
    }
    let mut strip = row().key("ai-tray").w_full().px(px).pb(10.0).gap(8.0).center_y();
    for draft in drafts {
        let id = draft.id();
        let shown = match draft {
            Draft::Ready { file, .. } => tile(h, file, DRAFT_THUMB, p),
            // Being copied (a big picture scaled down): a quiet tile until it lands.
            Draft::Preparing { name, .. } => el()
                .size(DRAFT_THUMB, DRAFT_THUMB)
                .radius(9.0)
                .fill(p.control)
                .border(1.0, p.border)
                .center()
                .help(name.as_str())
                .child(text("…").font(type_::label()).color(p.tertiary_text)),
        };
        let close = row()
            .key(format!("unattach-{}", id.0))
            .size(18.0, 18.0)
            .center()
            .radius(9.0)
            .fill(p.raised)
            .border(1.0, p.border)
            .shadow(1.0, 4.0, p.shadow)
            .help("Remove")
            .child(text("×").font(type_::cap()).color(p.secondary_text))
            .pin(None, Some(-6.0), Some(-6.0), None)
            .on_press(move |s: &mut H| crate::unattach(s, id));
        strip = strip.child(rycast_ui::motion::fade(row().key(format!("draft-{}", id.0)).child(shown).child(close)));
    }
    let count = match (drafts.len(), drafts.iter().all(|d| matches!(d, Draft::Ready { file, .. } if file.is_image()))) {
        (1, true) => "1 image".to_owned(),
        (n, true) => format!("{n} images"),
        (1, false) => "1 file".to_owned(),
        (n, false) => format!("{n} files"),
    };
    Some(strip.child(text(count).font(type_::label()).color(p.tertiary_text).ml(4.0)))
}

/// Under a finished answer: a copy button and when it was asked (Tinycast).
fn answer_foot<H: QuickAiHost + 'static>(i: usize, asked_ms: u64, copyable: bool, p: &Palette) -> El {
    let mut foot = row().key(format!("foot-{i}")).gap(8.0).center_y();
    if copyable {
        let copy = row().key(format!("copy-{i}")).size(24.0, 24.0).center().radius(6.0).help("Copy Answer").child(copy_glyph(p.secondary_text));
        foot = foot.child(copy.on_press_tx(move |s: &mut H, tx: &mut Tx| s.act(AiAction::Copy { turn: Some(i + 1) }, tx)));
    }
    match clock(asked_ms) {
        Some(at) => foot.child(text(at).font(type_::cap()).color(p.tertiary_text)),
        None => foot,
    }
}

/// When a question was asked: the time today, else the day and time.
fn clock(ms: u64) -> Option<String> {
    use jiff::tz::TimeZone;
    let at = jiff::Timestamp::from_millisecond(i64::try_from(ms).ok().filter(|ms| *ms > 0)?).ok()?.to_zoned(TimeZone::system());
    let today = jiff::Zoned::now().date() == at.date();
    Some(at.strftime(if today { "%-I:%M %p" } else { "%b %-d, %-I:%M %p" }).to_string())
}

static ARROW_DOWN: rune::Icon = rune::Icon {
    name: "rycast-arrow-down",
    view: 16.0,
    body: r#"<path d="M8 3.5V12.5M4 8.5L8 12.5L12 8.5" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

/// Quick AI's sparkle, in the accent: its empty chat and the foot's title pill.
pub fn sparkle(size: f32, p: &Palette) -> El {
    rycast_ui::widgets::sparkle(size, p)
}

/// The ↓ button that scrolls back to the newest line; it shows while that line is out of sight.
/// The launcher lays it in its foot band, between the title pill and the action bar, so it
/// never covers the newest lines it scrolls to and sits above the band's fade.
pub fn to_bottom<H: QuickAiHost + 'static>(h: &dyn QuickAiHost, p: &Palette) -> El {
    if h.quick_ai().tail == crate::Tail::AtNewest {
        return el().key("to-bottom-band");
    }
    let button = row().key("to-bottom").size(28.0, 28.0).center().radius(14.0).fill(p.raised).border(1.0, p.border).shadow(2.0, 8.0, p.shadow).help("Scroll to Bottom").child(rune::icon(&ARROW_DOWN, 14.0).color(p.secondary_text));
    let button = rycast_ui::motion::veil(button).on_press_tx(|_: &mut H, tx: &mut Tx| tx.scroll_to_bottom(TRANSCRIPT));
    row().key("to-bottom-band").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).center().child(button)
}

fn approval<H: QuickAiHost + 'static>(ask: &PermissionAsk, p: &Palette) -> El {
    let decide = |d: AiDecision| move |s: &mut H, tx: &mut Tx| s.act(AiAction::Allow { decision: d }, tx);
    // Tinted with the accent and led by the sparkle: the one place the chat waits on the user.
    // The ask on one line, what it touches under it in the quiet ink.
    let what = wish(ask);
    let mut words = col().grow(1.0).min_w(0.0).gap(2.0).child(text(format!("OpenCode wants to {what}")).font(type_::body()).color(p.text).w_full().wrap());
    if !ask.resources.is_empty() {
        words = words.child(text(ask.resources.join(", ")).font(type_::label()).color(p.secondary_text).w_full().wrap());
    }
    let head = row().w_full().gap(10.0).items_start().child(sparkle(16.0, p).mt(1.0)).child(words);
    let mut c = card(p).key("approval").fill(p.accent.alpha(p.accent.a * 0.07)).border(1.0, p.accent.alpha(p.accent.a * 0.45)).child(head);
    if let Some(message) = &ask.message {
        c = c.child(text(message.as_str()).font(type_::label()).color(p.secondary_text).w_full().wrap().pl(26.0));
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

/// OpenCode's question (its `question` tool, an MCP form), one field at a time: the options to
/// press (1–9 pick them), Yes/No, or a link to finish outside; typed answers go in the composer.
/// Styled as the approval card: the one other place the chat waits on the user.
fn question_card<H: QuickAiHost + 'static>(h: &H, asked: &crate::asked::Asked, p: &Palette) -> El {
    use crate::asked::{Choosable, Input};
    use rycast_ai::forms::Kind;
    let Some(field) = asked.field() else { return el() };
    let mut words = col().grow(1.0).min_w(0.0).gap(2.0);
    let heading = field.title.as_deref().filter(|t| Some(*t) != field.description.as_deref()).or(Some(asked.form.title.as_str()).filter(|t| !t.is_empty()));
    let count = (asked.form.fields.len() > 1).then(|| format!("  ·  {} of {}", asked.at + 1, asked.form.fields.len()));
    if let Some(heading) = heading {
        words = words.child(text(format!("{heading}{}", count.unwrap_or_default())).font(type_::label()).color(p.secondary_text).w_full().wrap());
    }
    words = words.child(text(field.asking()).font(type_::body()).color(p.text).w_full().wrap());
    let head = row().w_full().gap(10.0).items_start().child(sparkle(16.0, p).mt(1.0)).child(words);
    let mut c = card(p).key("question").fill(p.accent.alpha(p.accent.a * 0.07)).border(1.0, p.accent.alpha(p.accent.a * 0.45)).child(head);
    let several = matches!(field.kind, Kind::Several { .. });
    // Every row is reachable from the keyboard: ↑↓ highlight, ↵ (nothing typed) chooses, 1–9
    // pick an option. A click chooses too.
    let mut rows = col().w_full().gap(2.0).pl(26.0);
    for (r, row_kind) in asked.rows().into_iter().enumerate() {
        let lit = r == asked.cursor;
        let (mark, label, about, input) = match &row_kind {
            Choosable::Option(n) => {
                let choice = &field.options()[*n];
                let mark = match (several, asked.picked.contains(&choice.value)) {
                    (true, true) => text("✓").font(type_::label()).color(p.accent),
                    (true, false) => text("○").font(type_::label()).color(p.tertiary_text),
                    (false, _) => keys(&(n + 1).to_string(), p),
                };
                let input = if several { Input::Toggle(choice.value.clone()) } else { Input::Pick(choice.value.clone()) };
                (mark, choice.label.clone(), choice.description.clone(), input)
            }
            Choosable::Yes(true) => (text("✓").font(type_::label()).color(p.secondary_text), "Yes".to_owned(), None, Input::Yes(true)),
            Choosable::Yes(false) => (text("✕").font(type_::label()).color(p.secondary_text), "No".to_owned(), None, Input::Yes(false)),
            Choosable::Done => (text("→").font(type_::label()).color(p.accent), "Done".to_owned(), several.then(|| format!("{} picked", asked.picked.len())), Input::Done),
            Choosable::Skip => (text("↷").font(type_::label()).color(p.tertiary_text), "Skip".to_owned(), Some("Leave this one unanswered".to_owned()), Input::Skip),
        };
        let mut words = col().grow(1.0).min_w(0.0).gap(1.0).child(text(label).font(type_::body()).color(p.text).w_full().wrap());
        if let Some(d) = about {
            words = words.child(text(d).font(type_::label()).color(p.secondary_text).w_full().wrap());
        }
        let mut line = row().key(format!("choose-{r}")).w_full().px(8.0).py(6.0).gap(10.0).items_start().radius(8.0).hover_fill(p.control).press_scale(0.98).child(el().w(18.0).child(mark).mt(1.0)).child(words);
        if lit {
            line = line.fill(p.selection).child(keys("↵", p));
        }
        rows = rows.child(line.on_press(move |s: &mut H| crate::answer(s, input.clone())));
    }
    c = c.child(rows);
    if let Kind::Link { url } = &field.kind {
        c = h.markdown("question-link", &format!("[{url}]({url})"), false, p, c);
    }
    if field.typed() {
        let hint = if field.options().is_empty() { "Type your answer in the field above and press ↵" } else { "Or type your own answer in the field above" };
        c = c.child(row().w_full().pl(26.0).child(text(hint).font(type_::label()).color(p.tertiary_text)));
    }
    c
}

/// The footer's key hints.
pub fn hints(h: &dyn QuickAiHost) -> &'static [(&'static str, &'static str)] {
    match h.quick_ai().m.run {
        Run::Approving { .. } => &[("Allow Once", "↵"), ("Always", "⌘↵"), ("Deny", "esc")],
        Run::Asked(_) => &[("Choose", "↵"), ("Move", "↑↓"), ("Dismiss", "esc")],
        Run::Sending | Run::Answering | Run::Queued { .. } => &[("Stop", "⌘."), ("Actions", "⌘K"), ("Back", "esc")],
        Run::Idle if matches!(h.quick_ai().m.service, Service::Unavailable(_)) => &[("Try Again", "↵"), ("Actions", "⌘K")],
        Run::Idle => &[("Send", "↵"), ("Actions", "⌘K")],
    }
}
