//! A question OpenCode is asking (its `question` tool, an MCP server's form), answered in the
//! transcript one field at a time, all from the keyboard (Ryan, Dec 15): the card lists what can
//! be chosen as [`Choosable`] rows (the options, then Yes/No, Done or Skip), ↑↓ move the
//! highlight and ↵ with nothing typed chooses it, 1–9 pick an option, and anything typed in the
//! composer and sent with ↵ is the answer (the `question` tool always takes the user's own
//! words; OpenCode's TUI adds "Type your own answer" for it). Esc dismisses it.
//!
//! [`Asked`] is the [`Run::Asked`](crate::machine::Run::Asked) state's data; [`take`] is its
//! part of the machine's transition. Nothing here touches the network.

use rycast_ai::forms::{Field, Form, Kind};
use serde_json::{Map, Value};

use crate::machine::{Effect, Machine, Run, Service};

/// A form being answered.
#[derive(Clone, Debug, PartialEq)]
pub struct Asked {
    pub form: Form,
    /// The field being asked (an index into `form.fields`).
    pub at: usize,
    /// The answers so far, by field key.
    pub answers: Map<String, Value>,
    /// The options ticked so far, while the field takes several.
    pub picked: Vec<String>,
    /// The highlighted row of [`Asked::rows`].
    pub cursor: usize,
}

/// One row of the card, chosen with ↵ or a click.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Choosable {
    /// Option `n` of the field: picks it, or ticks it where the field takes several.
    Option(usize),
    Yes(bool),
    /// The ticks are the answer, or the link's work is done.
    Done,
    /// Leave an optional field unanswered.
    Skip,
}

/// What the user did on the card or in the composer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input {
    /// Typed in the composer (↵), or `rycast ai answer`: an option's label, or their own words.
    Text(String),
    /// An option pressed on the card (its value).
    Pick(String),
    /// An option ticked or unticked, where the field takes several.
    Toggle(String),
    /// Yes or No, for a yes/no field.
    Yes(bool),
    /// Leave an optional field unanswered.
    Skip,
    /// The ticked options are the answer; or, for a link, it's done.
    Done,
    /// Move the highlight up (-1) or down (+1).
    Move(i32),
    /// Choose the highlighted row (↵ with nothing typed).
    Choose,
}

/// Where answering a field leaves the form.
pub enum Next {
    /// Another field to ask (or the same one, with a tick changed).
    Ask(Asked),
    /// That wasn't an answer: ask again, saying why.
    Wrong(Asked, String),
    /// Every field that applies is answered: send this.
    Reply { form: Form, answer: Value },
}

impl Asked {
    /// Starts on `form`'s first field that applies; a form with none is answered at once.
    pub fn start(form: Form) -> Next {
        advance(Asked { form, at: 0, answers: Map::new(), picked: Vec::new(), cursor: 0 }, 0)
    }

    pub fn field(&self) -> Option<&Field> {
        self.form.fields.get(self.at)
    }

    /// The rows the card offers for the field being asked, in order.
    pub fn rows(&self) -> Vec<Choosable> {
        let Some(f) = self.field() else { return Vec::new() };
        let mut rows: Vec<Choosable> = (0..f.options().len()).map(Choosable::Option).collect();
        match f.kind {
            Kind::Yes => rows.extend([Choosable::Yes(true), Choosable::Yes(false)]),
            Kind::Several { .. } | Kind::Link { .. } => rows.push(Choosable::Done),
            Kind::Text { .. } | Kind::Number { .. } => {}
        }
        if !f.required && !matches!(f.kind, Kind::Several { .. }) {
            rows.push(Choosable::Skip);
        }
        rows
    }

    /// The question in a line, with its options, for `rycast ai status`.
    pub fn summary(&self) -> String {
        let Some(f) = self.field() else { return self.form.title.clone() };
        let labels: Vec<&str> = f.options().iter().map(|c| c.label.as_str()).collect();
        match (labels.is_empty(), &f.kind) {
            (true, Kind::Yes) => format!("{} (yes/no)", f.asking()),
            (true, _) => f.asking().to_owned(),
            (false, _) => format!("{} ({})", f.asking(), labels.join(" / ")),
        }
    }
}

/// The asked form after `input`.
pub fn take(mut a: Asked, input: Input) -> Next {
    let Some(field) = a.field().cloned() else { return advance(a, usize::MAX) };
    let input = match input {
        Input::Move(by) => {
            let last = a.rows().len().saturating_sub(1);
            a.cursor = a.cursor.saturating_add_signed(by as isize).min(last);
            return Next::Ask(a);
        }
        // ↵ with nothing typed chooses the highlighted row.
        Input::Text(t) if t.trim().is_empty() => Input::Choose,
        other => other,
    };
    let input = match input {
        Input::Choose => match a.rows().get(a.cursor) {
            Some(Choosable::Option(n)) => {
                let value = field.options()[*n].value.clone();
                if matches!(field.kind, Kind::Several { .. }) { Input::Toggle(value) } else { Input::Pick(value) }
            }
            Some(Choosable::Yes(y)) => Input::Yes(*y),
            Some(Choosable::Done) => Input::Done,
            Some(Choosable::Skip) => Input::Skip,
            None => return Next::Wrong(a, "Type your answer, then press ↵".into()),
        },
        other => other,
    };
    let value = match (input, &field.kind) {
        (Input::Toggle(v), Kind::Several { .. }) => {
            match a.picked.iter().position(|p| *p == v) {
                Some(n) => {
                    a.picked.remove(n);
                }
                None => a.picked.push(v),
            }
            return Next::Ask(a);
        }
        (Input::Done, Kind::Several { .. }) => Some(Value::Array(a.picked.iter().cloned().map(Value::String).collect())),
        (Input::Done, Kind::Link { .. }) => None,
        (Input::Pick(v), _) => Some(Value::String(v)),
        (Input::Yes(y), _) => Some(Value::Bool(y)),
        (Input::Skip, _) if field.required => return Next::Wrong(a, "This one needs an answer".into()),
        (Input::Skip | Input::Done | Input::Toggle(_) | Input::Move(_) | Input::Choose, _) => None,
        (Input::Text(t), _) => match field.value(&t) {
            Ok(v) => Some(v),
            Err(why) => return Next::Wrong(a, why),
        },
    };
    if let Some(v) = value {
        a.answers.insert(field.key.clone(), v);
    }
    let from = a.at + 1;
    advance(a, from)
}

/// Moves to the first field from `from` on that applies, or replies.
fn advance(mut a: Asked, from: usize) -> Next {
    a.picked.clear();
    a.cursor = 0;
    match a.form.next(from, &a.answers).map(|(i, _)| i) {
        Some(i) => {
            a.at = i;
            Next::Ask(a)
        }
        None => Next::Reply { answer: Value::Object(std::mem::take(&mut a.answers)), form: a.form },
    }
}

/// The chat's session asks a question: show it, or answer at once when none of it applies.
pub fn start_in_chat(m: &mut Machine, form: Form) -> Vec<Effect> {
    let (Service::Ready(server), Some(session)) = (&m.service, m.chat.session.clone()) else { return vec![] };
    let server = server.clone();
    match Asked::start(form) {
        Next::Ask(a) | Next::Wrong(a, _) => {
            m.run = Run::Asked(a);
            vec![]
        }
        Next::Reply { form, answer } => vec![Effect::ReplyForm { server, session, form: form.id, answer }],
    }
}

/// An answer on the card or in the composer: the next field, or the form's reply.
pub fn answer(m: &mut Machine, input: Input) -> Vec<Effect> {
    match (std::mem::replace(&mut m.run, Run::Answering), &m.service, m.chat.session.clone()) {
        (Run::Asked(asked), Service::Ready(server), Some(session)) => {
            let server = server.clone();
            match take(asked, input) {
                Next::Ask(a) => {
                    m.run = Run::Asked(a);
                    vec![]
                }
                Next::Wrong(a, why) => {
                    m.run = Run::Asked(a);
                    vec![Effect::Toast(why)]
                }
                Next::Reply { form, answer } => vec![Effect::ReplyForm { server, session, form: form.id, answer }],
            }
        }
        (other, ..) => {
            m.run = other;
            vec![]
        }
    }
}

/// Esc on the card: the question is cancelled, and the model reads it as dismissed.
pub fn dismiss(m: &mut Machine) -> Vec<Effect> {
    match (std::mem::replace(&mut m.run, Run::Answering), &m.service, m.chat.session.clone()) {
        (Run::Asked(asked), Service::Ready(server), Some(session)) => vec![Effect::CancelForm { server: server.clone(), session, form: asked.form.id, message: None }],
        (other, ..) => {
            m.run = other;
            vec![]
        }
    }
}
