//! UI outlines: a ```` ```ui ```` fence in Markdown (Quick AI's answers, plugin detail views) drawn
//! as Rycast's own frames, rows, statuses and controls instead of a code block. One part per line,
//! children indented two spaces under their frame:
//!
//! ```text
//! box Status
//!   item {done} Parser · landed
//!   item {working} Views · on a branch
//! ```
//!
//! After anomalyco/opencode packages/desktop `skills/rune-ui` (the same grammar, less the phone
//! frame). [`parse`] reads the text; [`view`] draws it. An outline that doesn't parse stays a code
//! block, so a mistake shows the source instead of half a picture. The grammar the model is
//! taught is in features/quick-ai/src/skill/ui/SKILL.md: keep the two in step.

mod view;

pub use view::view;

/// Most lines one outline may have.
pub const MAX_LINES: usize = 120;
/// Most frames (`box`, `screen`) one may nest.
pub const MAX_FRAMES: usize = 4;

/// A colour word: `{done}`, `{risk}`, and the rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Done,
    Risk,
    Proposal,
    Working,
    Accent,
}

impl Tone {
    fn parse(word: &str) -> Option<Tone> {
        Some(match word {
            "done" | "ship" | "merged" | "after" | "works" | "pass" | "fixed" | "live" | "landed" | "built" | "ok" | "yes" | "on" => Tone::Done,
            "risk" | "blocked" | "broken" | "bug" | "fail" | "error" | "warning" | "danger" | "revert" | "no" | "off" => Tone::Risk,
            "proposal" | "hold" | "draft" | "plan" | "next" | "pending" | "waiting" | "todo" | "review" | "decide" => Tone::Proposal,
            "working" | "running" | "building" => Tone::Working,
            "accent" | "primary" | "pick" | "recommended" => Tone::Accent,
            _ => return None,
        })
    }
}

/// One part of an outline.
#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    /// Kids side by side.
    Row(Vec<Part>),
    /// Kids stacked, as one column of a row.
    Col(Vec<Part>),
    /// A quiet filled frame, its title a faint label.
    Frame { title: Option<String>, kids: Vec<Part> },
    /// A window around its kids.
    Screen { title: Option<String>, kids: Vec<Part> },
    /// Points from the kid before to the next.
    Arrow,
    Title(String),
    Text(String),
    /// A row with a status mark and a quiet detail.
    Item { tone: Option<Tone>, label: String, detail: Option<String> },
    /// A label and its value.
    Fact { label: String, tone: Option<Tone>, value: String, detail: Option<String> },
    /// A chat line: you on the right, others on the left; `tools` it used under it.
    Say { who: String, how: Option<String>, words: String, tools: Vec<String> },
    Toggle { on: bool, label: String },
    Button { primary: bool, label: String },
    Field(String),
    Chips(Vec<String>),
    Rule,
}

/// Why an outline didn't parse, and on which line (from 1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub line: usize,
    pub what: String,
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {}: {}", self.line, self.what)
    }
}

/// What a part takes under it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Takes {
    Nothing,
    Anything,
    /// `say`: only `tools`.
    Tools,
}

/// A part being read, with its line and depth, before its kids are attached.
struct Open {
    part: Part,
    takes: Takes,
    indent: usize,
}

/// Reads an outline. With `partial` (the fence is still streaming in) the last line, which may be
/// cut off, is left out.
pub fn parse(src: &str, partial: bool) -> Result<Vec<Part>, Problem> {
    let mut lines: Vec<&str> = src.lines().collect();
    if partial && !src.ends_with('\n') {
        lines.pop();
    }
    let at = |line: usize, what: String| Problem { line, what };
    if lines.iter().filter(|l| !l.trim().is_empty()).count() > MAX_LINES {
        return Err(at(MAX_LINES + 1, format!("an outline has at most {MAX_LINES} lines")));
    }
    let mut roots = Vec::new();
    let mut stack: Vec<Open> = Vec::new();
    for (i, raw) in lines.iter().enumerate() {
        let n = i + 1;
        if raw.trim().is_empty() {
            continue;
        }
        if raw.starts_with('\t') || raw.trim_start_matches(' ').starts_with('\t') {
            return Err(at(n, "indent with two spaces, not tabs".into()));
        }
        let indent = raw.len() - raw.trim_start_matches(' ').len();
        if indent % 2 != 0 {
            return Err(at(n, "indent by two spaces per level".into()));
        }
        let depth = indent / 2;
        while stack.last().is_some_and(|o| o.indent >= depth) {
            close(&mut stack, &mut roots);
        }
        let parent_depth = stack.last().map_or(0, |o| o.indent + 1);
        if depth > parent_depth {
            return Err(at(n, "indented deeper than the line above allows".into()));
        }
        let (part, takes) = part(raw.trim(), n)?;
        if let Some(parent) = stack.last() {
            match (parent.takes, &part) {
                (Takes::Nothing, _) => return Err(at(n, "the line above takes nothing under it".into())),
                (Takes::Tools, Part::Chips(_)) => {}
                (Takes::Tools, _) => return Err(at(n, "only `tools` goes under `say`".into())),
                (Takes::Anything, _) => {}
            }
        } else if matches!(part, Part::Chips(_)) && raw.trim_start().starts_with("tools") {
            return Err(at(n, "`tools` goes under a `say` line".into()));
        }
        let frames = stack.iter().filter(|o| matches!(o.part, Part::Frame { .. } | Part::Screen { .. })).count() + usize::from(matches!(part, Part::Frame { .. } | Part::Screen { .. }));
        if frames > MAX_FRAMES {
            return Err(at(n, format!("at most {MAX_FRAMES} frames inside each other")));
        }
        stack.push(Open { part, takes, indent: depth });
    }
    while !stack.is_empty() {
        close(&mut stack, &mut roots);
    }
    Ok(roots)
}

/// Pops the innermost open part into its parent (or the roots).
fn close(stack: &mut Vec<Open>, roots: &mut Vec<Part>) {
    let Some(done) = stack.pop() else { return };
    match stack.last_mut().map(|o| &mut o.part) {
        Some(Part::Row(k) | Part::Col(k) | Part::Frame { kids: k, .. } | Part::Screen { kids: k, .. }) => k.push(done.part),
        Some(Part::Say { tools, .. }) => {
            if let Part::Chips(names) = done.part {
                tools.extend(names);
            }
        }
        Some(_) => {}
        None => roots.push(done.part),
    }
}

/// `{tone} rest` → the tone and the rest.
fn tone(rest: &str) -> (Option<Tone>, &str) {
    let rest = rest.trim_start();
    if let Some(inner) = rest.strip_prefix('{')
        && let Some((word, after)) = inner.split_once('}')
        && let Some(t) = Tone::parse(word.trim())
    {
        return (Some(t), after.trim_start());
    }
    (None, rest)
}

/// `label · detail` → both (the detail after the first middle dot).
fn detail(s: &str) -> (String, Option<String>) {
    match s.split_once('·') {
        Some((l, d)) if !d.trim().is_empty() => (l.trim().to_owned(), Some(d.trim().to_owned())),
        Some((l, _)) => (l.trim().to_owned(), None),
        None => (s.trim().to_owned(), None),
    }
}

fn list(s: &str) -> Vec<String> {
    s.split(',').map(str::trim).filter(|w| !w.is_empty()).map(str::to_owned).collect()
}

fn opt(s: &str) -> Option<String> {
    let s = s.trim();
    (!s.is_empty()).then(|| s.to_owned())
}

/// Reads one line's part.
fn part(line: &str, n: usize) -> Result<(Part, Takes), Problem> {
    let (name, rest) = line.split_once(' ').unwrap_or((line, ""));
    let need = |what: &str| Problem { line: n, what: format!("`{name}` needs {what}") };
    let leaf = |p: Part| Ok((p, Takes::Nothing));
    match name {
        "row" => Ok((Part::Row(Vec::new()), Takes::Anything)),
        "col" => Ok((Part::Col(Vec::new()), Takes::Anything)),
        "box" => Ok((Part::Frame { title: opt(rest), kids: Vec::new() }, Takes::Anything)),
        "screen" => Ok((Part::Screen { title: opt(rest), kids: Vec::new() }, Takes::Anything)),
        "arrow" => leaf(Part::Arrow),
        "rule" => leaf(Part::Rule),
        "title" => leaf(Part::Title(opt(rest).ok_or_else(|| need("words"))?)),
        "text" => leaf(Part::Text(opt(rest).ok_or_else(|| need("words"))?)),
        "item" => {
            let (tone, rest) = tone(rest);
            let (label, detail) = detail(rest);
            if label.is_empty() {
                return Err(need("a label"));
            }
            leaf(Part::Item { tone, label, detail })
        }
        "kv" => {
            let (label, value) = rest.split_once(':').ok_or_else(|| need("`Label: value`"))?;
            let (tone, value) = tone(value);
            let (value, detail) = detail(value);
            leaf(Part::Fact { label: label.trim().to_owned(), tone, value, detail })
        }
        "say" => {
            let (who, words) = rest.split_once(':').ok_or_else(|| need("`Who: words`"))?;
            let (who, how) = match who.split_once('{') {
                Some((w, h)) => (w.trim().to_owned(), opt(h.trim_end().trim_end_matches('}'))),
                None => (who.trim().to_owned(), None),
            };
            Ok((Part::Say { who, how, words: words.trim().to_owned(), tools: Vec::new() }, Takes::Tools))
        }
        "tools" => leaf(Part::Chips(list(rest))),
        "toggle" => {
            let (state, label) = rest.trim_start().split_once(' ').ok_or_else(|| need("`{on}` or `{off}` and a label"))?;
            let on = match state {
                "{on}" => true,
                "{off}" => false,
                _ => return Err(need("`{on}` or `{off}` first")),
            };
            leaf(Part::Toggle { on, label: label.trim().to_owned() })
        }
        "button" => {
            let (tone, label) = tone(rest);
            leaf(Part::Button { primary: tone == Some(Tone::Accent), label: opt(label).ok_or_else(|| need("a label"))? })
        }
        "field" => leaf(Part::Field(rest.trim().to_owned())),
        "chips" => leaf(Part::Chips(list(rest))),
        _ => Err(Problem { line: n, what: format!("`{name}` isn't a part (row, col, box, screen, arrow, title, text, item, kv, say, tools, toggle, button, field, chips, rule)") }),
    }
}
