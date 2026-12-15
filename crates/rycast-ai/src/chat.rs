//! The chats Quick AI keeps, and when a summon starts a new one.
//!
//! Each chat is one OpenCode session; Rycast keeps its own copy of what was asked and
//! answered so the transcript and Chat History open instantly and work while the service is
//! down. The index ([`CHATS`]) lists them newest first; each chat's turns are a blob
//! (`<id>.json`) in the same folder, read only when that chat opens.

use serde::{Deserialize, Serialize};

/// A summon after this long without a question starts a new chat
/// (`Tinycast/Features/AI/AIConversationOpenPolicy.swift`, 5 minutes).
pub const IDLE_MS: u64 = 5 * 60 * 1000;

/// The index of every chat, newest first.
pub const CHATS: rycast_store::Doc<Vec<Entry>> = rycast_store::Doc::new("chats");

/// One chat in the index.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Entry {
    pub id: ChatId,
    pub title: String,
    pub updated_ms: u64,
    #[serde(default)]
    pub turns: usize,
}

/// A chat's id: the time it began, in milliseconds (unique enough for one person's chats,
/// and it sorts).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[serde(transparent)]
pub struct ChatId(pub String);

impl ChatId {
    pub fn new(now_ms: u64) -> Self {
        Self(format!("c{now_ms}"))
    }

    /// The blob that holds this chat's turns.
    pub fn blob(&self) -> String {
        format!("{}.json", self.0)
    }
}

impl std::fmt::Display for ChatId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// One chat.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Chat {
    pub id: ChatId,
    pub title: String,
    /// Its OpenCode session, once the first question created one.
    #[serde(default)]
    pub session: Option<String>,
    /// The model Rycast last set its session to (none: OpenCode's default when it began).
    #[serde(default)]
    pub model: Option<crate::models::ModelRef>,
    /// The MCP servers it asks with ("@linear"), by their OpenCode names; empty, every server.
    /// Fixed once its session exists: the session was created with only these servers' tools
    /// (`crate::servers::scope_rules`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scope: Vec<String>,
    pub turns: Vec<Turn>,
    pub updated_ms: u64,
}

impl Chat {
    pub fn new(now_ms: u64) -> Self {
        Self { id: ChatId::new(now_ms), title: String::new(), session: None, model: None, scope: Vec::new(), turns: Vec::new(), updated_ms: now_ms }
    }

    pub fn entry(&self) -> Entry {
        Entry { id: self.id.clone(), title: self.title.clone(), updated_ms: self.updated_ms, turns: self.turns.len() }
    }

    /// Starts a turn for `prompt`. The first prompt names the chat.
    pub fn ask(&mut self, prompt: &str, now_ms: u64) {
        self.ask_with(prompt, Vec::new(), now_ms);
    }

    /// Starts a turn for `prompt` with the files pasted in with it.
    pub fn ask_with(&mut self, prompt: &str, files: Vec<Attachment>, now_ms: u64) {
        if self.title.is_empty() {
            self.title = match (prompt.trim().is_empty(), files.first()) {
                (true, Some(file)) => file.name.clone(),
                _ => title_of(prompt),
            };
        }
        self.turns.push(Turn { prompt: prompt.to_owned(), files, reply: Reply::default(), asked_ms: now_ms });
        self.updated_ms = now_ms;
    }

    /// The turn being answered (the last one).
    pub fn last_reply(&mut self) -> Option<&mut Reply> {
        self.turns.last_mut().map(|t| &mut t.reply)
    }

    /// The last answer's text, for Copy and Paste.
    pub fn last_answer(&self) -> Option<String> {
        self.answer(self.turns.len().checked_sub(1)?)
    }

    /// Answer `i`'s text (from 0), when it has any.
    pub fn answer(&self, i: usize) -> Option<String> {
        let text = self.turns.get(i)?.reply.text();
        (!text.trim().is_empty()).then_some(text)
    }

    pub fn to_json(&self) -> Result<Vec<u8>, serde_json::Error> {
        serde_json::to_vec_pretty(self)
    }

    pub fn from_json(bytes: &[u8]) -> Option<Self> {
        serde_json::from_slice(bytes).ok()
    }
}

/// One question and its answer.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Turn {
    pub prompt: String,
    /// The files asked with it, in the order they were added.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<Attachment>,
    pub reply: Reply,
    /// When it was asked (Unix ms), shown under the answer. 0 in chats saved before it was kept.
    #[serde(default)]
    pub asked_ms: u64,
}

/// A file pasted into the composer, sent with a question (`crate::attach`). Rycast keeps its
/// own copy, so the chat still shows it after the original moves.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct Attachment {
    /// Rycast's copy, in `<data>/ai/attachments/<id>/`.
    pub path: std::path::PathBuf,
    /// The name it had (a pasted picture: "Image.png").
    pub name: String,
    /// Its type (`image/png`, `application/pdf`, `text/plain`…).
    pub mime: String,
}

impl Attachment {
    /// A picture: it shows as a thumbnail.
    pub fn is_image(&self) -> bool {
        self.mime.starts_with("image/")
    }
}

/// An answer: text and tool calls, in the order they happened.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Reply {
    pub blocks: Vec<Block>,
    pub end: End,
}

impl Reply {
    pub fn push_text(&mut self, delta: &str) {
        match self.blocks.last_mut() {
            Some(Block::Text(text)) => text.push_str(delta),
            _ => self.blocks.push(Block::Text(delta.to_owned())),
        }
    }

    pub fn tool_started(&mut self, call: &str, name: &str) {
        self.blocks.push(Block::Tool { call: call.to_owned(), name: name.to_owned(), state: ToolState::Running, code: None });
    }

    /// Keeps the program a Code Mode call ran (`execute`'s `code`), for Save as Command.
    pub fn tool_code(&mut self, call: &str, program: &str) {
        for block in self.blocks.iter_mut().rev() {
            if let Block::Tool { call: c, code, .. } = block
                && c == call
            {
                *code = Some(program.to_owned());
                return;
            }
        }
    }

    /// The last Code Mode program that ran to the end.
    pub fn program(&self) -> Option<&str> {
        self.blocks.iter().rev().find_map(|b| match b {
            Block::Tool { state: ToolState::Done, code: Some(code), .. } => Some(code.as_str()),
            _ => None,
        })
    }

    pub fn tool_ended(&mut self, call: &str, failed: bool) {
        for block in self.blocks.iter_mut().rev() {
            if let Block::Tool { call: c, state, .. } = block
                && c == call
            {
                *state = if failed { ToolState::Failed } else { ToolState::Done };
                return;
            }
        }
    }

    /// The answer's text without its tool rows.
    pub fn text(&self) -> String {
        let parts: Vec<&str> = self.blocks.iter().filter_map(|b| if let Block::Text(t) = b { Some(t.trim()) } else { None }).collect();
        parts.join("\n\n")
    }

    /// Ends the reply. Tools still running when it ended didn't finish.
    pub fn end(&mut self, end: End) {
        for block in &mut self.blocks {
            if let Block::Tool { state: state @ ToolState::Running, .. } = block {
                *state = if end == End::Done { ToolState::Done } else { ToolState::Failed };
            }
        }
        self.end = end;
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
// Adjacently tagged: an internally tagged enum can't hold `Text(String)` and fails to
// serialize, which left every saved chat empty and Chat History unable to open any of them.
#[serde(tag = "kind", content = "value", rename_all = "kebab-case")]
pub enum Block {
    Text(String),
    Tool {
        call: String,
        name: String,
        state: ToolState,
        /// The program, for a Code Mode call (`execute`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        code: Option<String>,
    },
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ToolState {
    Running,
    Done,
    Failed,
}

/// How a reply ended. A reply saved while it was still coming in reads back as `Stopped`.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", content = "message", rename_all = "kebab-case")]
pub enum End {
    /// Still coming in.
    #[default]
    Open,
    Done,
    Stopped,
    Failed(String),
}

/// What a summon opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resume {
    /// The chat that was open, as it was.
    Continue,
    /// A new, empty chat.
    Fresh,
}

/// Whether a summon at `now_ms` keeps the chat last asked in at `last_ms`. A chat still
/// answering is always kept.
pub fn on_summon(last_ms: u64, now_ms: u64, answering: bool) -> Resume {
    if answering || now_ms.saturating_sub(last_ms) < IDLE_MS { Resume::Continue } else { Resume::Fresh }
}

/// A chat's title: its first question, on one line, cut at about 60 characters.
pub fn title_of(prompt: &str) -> String {
    let line = prompt.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= 60 {
        return line;
    }
    let cut: String = line.chars().take(59).collect();
    format!("{}…", cut.trim_end())
}
