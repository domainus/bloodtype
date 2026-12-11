//! The calculator in root search: `rycast-calc` answers the query, and its answer is the first
//! row (↵ copies, ⌘↵ pastes), as Raycast's and Tinycast's calculators are
//! (`Tinycast/Features/Calculator/`). Plugins add names and phrases with `ctx.AddCalc`; the
//! grammar is rebuilt from every plugin's sets whenever the plugins change, never per keystroke.
//! See `docs/calculator.md`.
//!
//! The engine is `crates/rycast-calc` (headless, no Rune); this crate keeps the grammar built
//! from the plugins' sets and the answer row, behind [`CalculatorHost`]. Its desktop adapter is
//! `apps/desktop/src/surfaces/calculator.rs`.

#![forbid(unsafe_code)]

use std::collections::HashMap;
use std::sync::Arc;

use rycast_calc::{Analysis, Env, Grammar, Outcome, SetSpec, Silence};
use rycast_control::Reply;
use rycast_control::proto::{CalcReading, CalcReport};
use rycast_plugin_runtime::{CalcInfo, Snapshot};


/// The answer row's text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    /// As shown: `1,628.89 usd`.
    pub text: String,
    /// What ↵ copies: `1628.89 usd`.
    pub copy: String,
    /// "Calculator", or the dated tables it used ("fx as of 2026-12-09").
    pub note: String,
}

/// One set as a plugin added it.
type SetKey = (String, String);

/// What the calculator needs from the app: its state.
pub trait CalculatorHost {
    fn calculator(&self) -> &CalcState;
    fn calculator_mut(&mut self) -> &mut CalcState;
}

pub struct CalcState {
    grammar: Arc<Grammar>,
    /// The last copy of each set that loaded: kept when a newer copy is rejected.
    good: HashMap<SetKey, SetSpec>,
    /// Every plugin's sets as last loaded: a plugin change that leaves them alone (a clipboard
    /// copy re-adding history rows) rebuilds nothing.
    loaded: Vec<(String, Vec<CalcInfo>)>,
    /// The answer for the query last typed in root search.
    answer: Option<(String, Shown)>,
    /// Sets rejected by the last rebuild, and why (for `rycast plugins save`).
    rejected: Vec<(SetKey, Vec<String>)>,
}

impl Default for CalcState {
    fn default() -> Self {
        CalcState { grammar: Arc::new(Grammar::core()), good: HashMap::new(), loaded: Vec::new(), answer: None, rejected: Vec::new() }
    }
}

/// Why each of `plugin`'s calculator sets was rejected, as `set: reason`.
pub fn rejected(h: &dyn CalculatorHost, plugin: &str) -> Vec<String> {
    h.calculator().rejected.iter().filter(|((p, _), _)| p == plugin).map(|((_, id), why)| format!("{id}: {}", why.join("; "))).collect()
}

/// The calculator's clock and zone: now, here.
fn env() -> Env {
    Env::new(jiff::Zoned::now())
}

/// Answers `query` with the current grammar (also `rycast calc`).
pub fn analyze(h: &dyn CalculatorHost, query: &str) -> Analysis {
    rycast_calc::analyze(&h.calculator().grammar, &env(), query)
}

/// Root search's text changed: works out the answer row once, here, not on every redraw.
pub fn typed(h: &mut dyn CalculatorHost, query: &str) {
    let answer = match analyze(h, query).outcome {
        Outcome::Answer(a) => {
            let note = if a.as_of.is_empty() { "Calculator".to_owned() } else { a.as_of.join(" · ") };
            Some((query.to_owned(), Shown { text: a.text, copy: a.copy, note }))
        }
        Outcome::Silent(_) => None,
    };
    h.calculator_mut().answer = answer;
}

/// `rycast calc`: the answer to `query`, and with `explain` every reading.
pub fn report(h: &dyn CalculatorHost, query: &str, explain: bool) -> Reply {
    let started = std::time::Instant::now();
    let a = analyze(h, query);
    let micros = started.elapsed().as_micros() as u64;
    let (answer, copy, as_of, silence) = match a.outcome {
        Outcome::Answer(x) => (Some(x.text), Some(x.copy), x.as_of, None),
        Outcome::Silent(why) => (None, None, Vec::new(), Some(silence(why))),
    };
    let (tokens, readings) = if explain {
        let readings = a.readings.into_iter().map(|r| CalcReading { text: r.text, phrase_words: r.phrase_words, phrases: r.phrases, result: r.result }).collect();
        (a.tokens, readings)
    } else {
        (Vec::new(), Vec::new())
    };
    Reply::Calc(Box::new(CalcReport { query: query.to_owned(), answer, copy, as_of, silence, tokens, readings, micros }))
}

fn silence(why: Silence) -> String {
    match why {
        Silence::Empty => "empty".into(),
        Silence::Unreadable(e) => format!("doesn't read as an expression: {e}"),
        Silence::NothingToDo => "nothing to do (a lone number, name or quantity)".into(),
        Silence::Failed(e) => e,
        Silence::NotShowable(kind) => format!("a {kind} has nothing to show"),
    }
}

/// `text` read as a moment, for a form's date field.
pub fn moment(h: &dyn CalculatorHost, text: &str) -> Option<(jiff::Zoned, rycast_calc::Precision)> {
    rycast_calc::read_moment(&h.calculator().grammar, &env(), text)
}

/// The answer row for `query`, if it has one.
pub fn answer(h: &dyn CalculatorHost, query: &str) -> Option<Shown> {
    h.calculator().answer.as_ref().filter(|(q, _)| q == query).map(|(_, a)| a.clone())
}

/// Rebuilds the grammar from every plugin's sets (the plugins changed). A set that doesn't load
/// is logged and its last good copy used instead. Sets may use each other's names, across
/// plugins, so a set that fails is tried again once another has loaded. Whether it rebuilt
/// (the answer row then needs working out again).
pub fn sync(h: &mut dyn CalculatorHost, snaps: &[Snapshot]) -> bool {
    let loaded: Vec<(String, Vec<CalcInfo>)> = snaps.iter().filter(|s| !s.calcs.is_empty()).map(|s| (s.plugin.clone(), s.calcs.clone())).collect();
    let st = h.calculator_mut();
    if st.loaded == loaded {
        return false;
    }
    let started = std::time::Instant::now();
    let mut pending: Vec<(SetKey, Result<SetSpec, String>)> = Vec::new();
    for snap in snaps {
        for set in &snap.calcs {
            let spec = serde_json::from_value::<SetSpec>(set.spec.to_json()).map_err(|e| e.to_string());
            pending.push(((snap.plugin.clone(), set.id.clone()), spec));
        }
    }
    let mut g = Grammar::core();
    let mut good = HashMap::new();
    let mut errors: Vec<(SetKey, Vec<String>)> = Vec::new();
    loop {
        let before = pending.len();
        errors.clear();
        pending.retain(|(key, spec)| {
            let tries = [spec.as_ref().ok(), st.good.get(key)];
            let mut why = match spec {
                Ok(_) => Vec::new(),
                Err(e) => vec![e.clone()],
            };
            for spec in tries.into_iter().flatten() {
                match g.try_add(&key.0, spec) {
                    Ok(()) => {
                        good.insert(key.clone(), spec.clone());
                        return false;
                    }
                    Err(e) if why.is_empty() => why = e,
                    Err(_) => {}
                }
            }
            errors.push((key.clone(), why));
            true
        });
        if pending.is_empty() || pending.len() == before {
            break;
        }
    }
    for ((plugin, id), why) in &errors {
        eprintln!("rycast: calculator set {plugin}/{id} not loaded: {}", why.join("; "));
    }
    st.rejected = errors;
    st.grammar = Arc::new(g);
    st.good = good;
    st.loaded = loaded;
    st.answer = None;
    eprintln!("rycast: calculator: {} sets in {:.1} ms", st.grammar.sets().len(), started.elapsed().as_secs_f64() * 1000.0);
    true
}
