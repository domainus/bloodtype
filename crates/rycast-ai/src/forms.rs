//! OpenCode's forms: questions a session asks the user and waits on. The model's `question`
//! tool asks one (each question a field, `packages/core/src/tool/plugin/question.ts`), and so
//! does an MCP server that wants input (an elicitation). A form arrives as `form.created`
//! (`packages/schema/src/form.ts`) and is answered with `POST /api/session/:id/form/:formID/reply`
//! (`{ answer: { <key>: value } }`) or cancelled with `DELETE …/form/:formID`. A cancel with a
//! message is passed on to the model as plain feedback, so it goes on; one without ends the
//! step as a dismissal.
//!
//! Read here into [`Form`]; which field to ask next and what the answer looks like is
//! [`Form::next`] and [`Field::value`].

use serde_json::{Map, Value};

/// A form OpenCode is waiting on.
#[derive(Clone, Debug, PartialEq)]
pub struct Form {
    pub id: String,
    pub session: String,
    /// What it's about ("Questions", an MCP server's own title).
    pub title: String,
    /// Its fields in order, hidden ones left out.
    pub fields: Vec<Field>,
}

/// One thing a form asks.
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub key: String,
    /// Its short heading (the `question` tool's `header`).
    pub title: Option<String>,
    /// The question itself.
    pub description: Option<String>,
    pub required: bool,
    /// Asked only when these hold for the answers before it.
    pub when: Vec<When>,
    pub kind: Kind,
}

/// What a field takes.
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// One string: one of `options` when there are any, or the user's own words where `custom`
    /// allows them (always, without options).
    Text { options: Vec<Choice>, custom: bool },
    /// Any number of `options` (and the user's own words where `custom` allows them).
    Several { options: Vec<Choice>, custom: bool },
    /// A number; `whole` for an integer.
    Number { whole: bool },
    Yes,
    /// Something done outside Rycast, at `url` (signing in). Answered by saying it's done.
    Link { url: String },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    /// What the answer sends.
    pub value: String,
    pub label: String,
    pub description: Option<String>,
}

/// A condition on an earlier answer (`Form.When`).
#[derive(Clone, Debug, PartialEq)]
pub struct When {
    pub key: String,
    pub equal: bool,
    pub value: Value,
}

impl Form {
    /// Reads a `Form.Info` (`form.created`'s `form`, or an item of `GET …/form`). `None` for
    /// something that isn't one.
    pub fn read(v: &Value) -> Option<Form> {
        let s = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_owned);
        let fields = v.get("fields")?.as_array()?.iter().filter(|f| f.get("hidden").and_then(Value::as_bool) != Some(true)).filter_map(Field::read).collect();
        Some(Form { id: s("id")?, session: s("sessionID")?, title: s("title").unwrap_or_default(), fields })
    }

    /// The first field from `from` on that applies to `answers` so far, and its index.
    pub fn next(&self, from: usize, answers: &Map<String, Value>) -> Option<(usize, &Field)> {
        self.fields.iter().enumerate().skip(from).find(|(_, f)| f.when.iter().all(|w| w.holds(answers)))
    }
}

impl When {
    fn holds(&self, answers: &Map<String, Value>) -> bool {
        let same = answers.get(&self.key).is_some_and(|a| a == &self.value);
        same == self.equal
    }
}

impl Field {
    fn read(v: &Value) -> Option<Field> {
        let s = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_owned);
        let options = || -> Vec<Choice> {
            v.get("options")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(|o| {
                            let value = o.get("value")?.as_str()?.to_owned();
                            let label = o.get("label").and_then(Value::as_str).map_or_else(|| value.clone(), str::to_owned);
                            Some(Choice { value, label, description: o.get("description").and_then(Value::as_str).map(str::to_owned) })
                        })
                        .collect()
                })
                .unwrap_or_default()
        };
        let custom = v.get("custom").and_then(Value::as_bool).unwrap_or(false);
        let kind = match v.get("type")?.as_str()? {
            "string" => {
                let options = options();
                let custom = custom || options.is_empty();
                Kind::Text { options, custom }
            }
            "multiselect" => Kind::Several { options: options(), custom },
            "number" => Kind::Number { whole: false },
            "integer" => Kind::Number { whole: true },
            "boolean" => Kind::Yes,
            "external" => Kind::Link { url: s("url")? },
            _ => return None,
        };
        let when = v
            .get("when")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|w| Some(When { key: w.get("key")?.as_str()?.to_owned(), equal: w.get("op").and_then(Value::as_str) != Some("neq"), value: w.get("value")?.clone() }))
                    .collect()
            })
            .unwrap_or_default();
        Some(Field { key: s("key")?, title: s("title"), description: s("description"), required: v.get("required").and_then(Value::as_bool).unwrap_or(false), when, kind })
    }

    /// The options it offers (none for numbers, yes/no and links).
    pub fn options(&self) -> &[Choice] {
        match &self.kind {
            Kind::Text { options, .. } | Kind::Several { options, .. } => options,
            Kind::Number { .. } | Kind::Yes | Kind::Link { .. } => &[],
        }
    }

    /// The option `text` names: its label or value, case ignored.
    pub fn choice(&self, text: &str) -> Option<&Choice> {
        let t = text.trim();
        self.options().iter().find(|c| c.label.eq_ignore_ascii_case(t) || c.value.eq_ignore_ascii_case(t))
    }

    /// The answer typed text gives this field, or why it can't be one. Options are matched by
    /// label or value; several are separated by commas.
    pub fn value(&self, text: &str) -> Result<Value, String> {
        let t = text.trim();
        match &self.kind {
            Kind::Text { custom, .. } => match self.choice(t) {
                Some(c) => Ok(Value::String(c.value.clone())),
                None if *custom && !t.is_empty() => Ok(Value::String(t.to_owned())),
                None => Err(format!("Pick one of: {}", self.labels())),
            },
            Kind::Several { custom, .. } => {
                let mut picked = Vec::new();
                for part in t.split(',').map(str::trim).filter(|p| !p.is_empty()) {
                    match self.choice(part) {
                        Some(c) => picked.push(Value::String(c.value.clone())),
                        None if *custom => picked.push(Value::String(part.to_owned())),
                        None => return Err(format!("Pick from: {}", self.labels())),
                    }
                }
                Ok(Value::Array(picked))
            }
            Kind::Number { whole: true } => t.parse::<i64>().map(Value::from).map_err(|_| "Type a whole number".to_owned()),
            Kind::Number { whole: false } => t.parse::<f64>().ok().and_then(serde_json::Number::from_f64).map(Value::Number).ok_or_else(|| "Type a number".to_owned()),
            Kind::Yes => match t.to_ascii_lowercase().as_str() {
                "yes" | "y" | "true" => Ok(Value::Bool(true)),
                "no" | "n" | "false" => Ok(Value::Bool(false)),
                _ => Err("Answer yes or no".to_owned()),
            },
            Kind::Link { .. } => Err("Open the link, then press Done".to_owned()),
        }
    }

    /// Whether the user can type its answer (else they pick).
    pub fn typed(&self) -> bool {
        match &self.kind {
            Kind::Text { custom, .. } | Kind::Several { custom, .. } => *custom,
            Kind::Number { .. } | Kind::Yes => true,
            Kind::Link { .. } => false,
        }
    }

    fn labels(&self) -> String {
        self.options().iter().map(|c| c.label.as_str()).collect::<Vec<_>>().join(", ")
    }

    /// The question in a line: its question, else its heading, else its key.
    pub fn asking(&self) -> &str {
        self.description.as_deref().or(self.title.as_deref()).unwrap_or(&self.key)
    }
}
