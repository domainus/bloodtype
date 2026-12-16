//! Chats that keep running while another one shows (Ryan, Dec 16): ⌘N, ⇥ "Ask AI" or opening
//! another chat from Chat History no longer stops the one answering. It moves here, its
//! session's events still land in it, and it's saved as it goes. When it needs the user
//! (OpenCode's permission request, a question) or ends, the app hears a [`Notice`]; ⌘J
//! ([`Event::Focus`](crate::machine::Event::Focus)) brings the chat that most needs looking at
//! back, and Chat History marks the chats here and opens them from memory.
//!
//! A chat here is the same three things the chat showing is ([`Live`]: the chat, its [`Run`]
//! and whether its stream dropped), so every transition is the one the showing chat goes
//! through: [`within`] steps it as the chat showing and puts it back. A chat that ends stays
//! here, done, until it's looked at (⌘J, Chat History) or deleted.
//!
//! Tinycast has one chat at a time (`Tinycast/Features/AI/QuickAICoordinator.swift`); Raycast's
//! AI Chat keeps answering in a chat you leave, which this follows.
//!
//! Part of the machine's transition: nothing here touches the network.

use rycast_ai::chat::{Chat, ChatId, End};

use crate::catchup::Stream;
use crate::machine::{Effect, Machine, Run};

/// A chat with its run: the one showing ([`Machine`]'s `chat`, `run` and `stream`), or one here.
pub struct Live {
    pub chat: Chat,
    pub run: Run,
    pub stream: Stream,
}

/// Where a background chat stands, for its badge and the order ⌘J visits them in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Standing {
    /// OpenCode waits on the user: a permission request or a question.
    Waiting,
    /// It ended (done, failed) and hasn't been looked at.
    Ended,
    /// Still answering.
    Running,
}

impl Standing {
    pub fn of(run: &Run) -> Self {
        match run {
            Run::Approving { .. } | Run::Asked(_) => Standing::Waiting,
            Run::Idle => Standing::Ended,
            Run::Queued { .. } | Run::Sending | Run::Answering => Standing::Running,
        }
    }

    /// The badge's word.
    pub fn label(self) -> &'static str {
        match self {
            Standing::Waiting => "Needs You",
            Standing::Ended => "Done",
            Standing::Running => "Running",
        }
    }
}

impl Live {
    pub fn standing(&self) -> Standing {
        Standing::of(&self.run)
    }

    /// How its last answer ended, for a chat that [`Standing::Ended`].
    pub fn end(&self) -> End {
        self.chat.turns.last().map_or(End::Done, |t| t.reply.end.clone())
    }
}

/// What the app hears about a background chat.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Notice {
    /// OpenCode is waiting on the user in it.
    Waiting { chat: ChatId, title: String },
    /// Its answer ended (done, failed, or the service went away).
    Ended { chat: ChatId, title: String, end: End },
}

/// Where a chat is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Where {
    Showing,
    Background(usize),
}

/// The chat `f` picks: the one showing first, then the background ones.
pub fn find(m: &Machine, f: impl Fn(&Chat) -> bool) -> Option<Where> {
    if f(&m.chat) {
        return Some(Where::Showing);
    }
    m.background.iter().position(|l| f(&l.chat)).map(Where::Background)
}

/// Runs `f` on the chat at `at` as the chat showing.
pub fn on(m: &mut Machine, at: Where, f: impl FnOnce(&mut Machine) -> Vec<Effect>) -> Vec<Effect> {
    match at {
        Where::Showing => f(m),
        Where::Background(i) => within(m, i, f),
    }
}

/// Steps background chat `i` as the chat showing, puts it back, and tells the app when it
/// came to need the user or ended.
pub fn within(m: &mut Machine, i: usize, f: impl FnOnce(&mut Machine) -> Vec<Effect>) -> Vec<Effect> {
    let before = m.background[i].standing();
    exchange(m, i);
    let mut effects = f(m);
    exchange(m, i);
    let live = &m.background[i];
    let after = live.standing();
    if after != before {
        let (chat, title) = (live.chat.id.clone(), live.chat.title.clone());
        match after {
            Standing::Waiting => effects.push(Effect::Notice(Notice::Waiting { chat, title })),
            Standing::Ended => effects.push(Effect::Notice(Notice::Ended { chat, title, end: live.end() })),
            Standing::Running => {}
        }
    }
    effects
}

/// Runs `f` on every background chat, as [`within`].
pub fn each(m: &mut Machine, f: impl Fn(&mut Machine) -> Vec<Effect>) -> Vec<Effect> {
    (0..m.background.len()).flat_map(|i| within(m, i, &f)).collect()
}

/// Swaps background chat `i` with the chat showing.
fn exchange(m: &mut Machine, i: usize) {
    let live = &mut m.background[i];
    std::mem::swap(&mut m.chat, &mut live.chat);
    std::mem::swap(&mut m.run, &mut live.run);
    std::mem::swap(&mut m.stream, &mut live.stream);
}

/// Shows `next` in place of the chat showing, which keeps running here if it's answering
/// (it's already saved otherwise). Says so when it does.
pub fn replace(m: &mut Machine, next: Live) -> Vec<Effect> {
    let run = std::mem::replace(&mut m.run, next.run);
    let stream = std::mem::replace(&mut m.stream, next.stream);
    let chat = std::mem::replace(&mut m.chat, next.chat);
    if let Run::Idle = run {
        return vec![];
    }
    let toast = format!("“{}” keeps going · ⌘J to go back", short(&chat.title));
    m.background.push(Live { chat, run, stream });
    vec![Effect::Toast(toast)]
}

/// Shows a new chat, keeping the one showing running if it's answering. An empty chat that
/// isn't answering is kept as the new one.
pub fn fresh(m: &mut Machine, now_ms: u64) -> Vec<Effect> {
    if m.chat.turns.is_empty() && !m.busy() {
        return vec![];
    }
    replace(m, Live { chat: Chat::new(now_ms), run: Run::Idle, stream: Stream::Whole })
}

/// The background chat ⌘J goes to: the one waiting longest on the user, then the one that
/// ended first, then the one running longest.
pub fn next(m: &Machine) -> Option<usize> {
    m.background.iter().enumerate().min_by_key(|(i, l)| (l.standing(), *i)).map(|(i, _)| i)
}

/// Shows background chat `i`; the chat showing takes its place here if it's answering.
pub fn focus(m: &mut Machine, i: usize) -> Vec<Effect> {
    let live = m.background.remove(i);
    m.last_ms = live.chat.updated_ms;
    replace(m, live)
}

/// Stops background chat `i` and drops it from here (it's saved, stopped).
pub fn stop(m: &mut Machine, i: usize) -> Vec<Effect> {
    exchange(m, i);
    let effects = crate::machine::stop(m);
    exchange(m, i);
    m.background.remove(i);
    effects
}

/// A title short enough for a toast.
pub fn short(title: &str) -> String {
    if title.chars().count() <= 32 {
        return if title.is_empty() { "Untitled chat".into() } else { title.to_owned() };
    }
    let cut: String = title.chars().take(31).collect();
    format!("{}…", cut.trim_end())
}
