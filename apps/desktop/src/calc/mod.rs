//! The calculator in root search: `rycast-calc` answers the query, and its answer is the first
//! row (↵ copies, ⌘↵ pastes), as Raycast's and Tinycast's calculators are
//! (`Tinycast/Features/Calculator/`). Plugins add names and phrases with `ctx.AddCalc`; the
//! grammar is rebuilt from every plugin's sets whenever the plugins change, never per keystroke.
//! See `docs/calculator.md`.

use std::collections::HashMap;
use std::sync::Arc;

use rycast_calc::{Analysis, Env, Grammar, Outcome, SetSpec, Silence};
use rycast_control::Reply;
use rycast_control::proto::{CalcReading, CalcReport};
use rycast_kernel::{Feature, KernelBuilder, Slot};
use rycast_plugin_runtime::{CalcInfo, Snapshot};

use crate::App;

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

pub static CALC: Slot<CalcState> = Slot::new();

/// Why each of `plugin`'s calculator sets was rejected, as `set: reason`.
pub fn rejected(s: &App, plugin: &str) -> Vec<String> {
    s.kernel.slots.get(&CALC).rejected.iter().filter(|((p, _), _)| p == plugin).map(|((_, id), why)| format!("{id}: {}", why.join("; "))).collect()
}

pub struct CalcFeature;

impl Feature<App> for CalcFeature {
    fn id(&self) -> &'static str {
        "calc"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.register_slot(&CALC);
    }
}

/// The calculator's clock and zone: now, here.
fn env() -> Env {
    Env::new(jiff::Zoned::now())
}

/// Answers `query` with the current grammar (also `rycast calc`).
pub fn analyze(s: &App, query: &str) -> Analysis {
    rycast_calc::analyze(&s.kernel.slots.get(&CALC).grammar, &env(), query)
}

/// Root search's text changed: works out the answer row once, here, not on every redraw.
pub fn typed(s: &mut App, query: &str) {
    let answer = match analyze(s, query).outcome {
        Outcome::Answer(a) => {
            let note = if a.as_of.is_empty() { "Calculator".to_owned() } else { a.as_of.join(" · ") };
            Some((query.to_owned(), Shown { text: a.text, copy: a.copy, note }))
        }
        Outcome::Silent(_) => None,
    };
    s.kernel.slots.get_mut(&CALC).answer = answer;
}

/// `rycast calc`: the answer to `query`, and with `explain` every reading.
pub fn report(s: &App, query: &str, explain: bool) -> Reply {
    let started = std::time::Instant::now();
    let a = analyze(s, query);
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
pub fn moment(s: &App, text: &str) -> Option<(jiff::Zoned, rycast_calc::Precision)> {
    rycast_calc::read_moment(&s.kernel.slots.get(&CALC).grammar, &env(), text)
}

/// The answer row for `query`, if it has one.
pub fn answer(s: &App, query: &str) -> Option<Shown> {
    s.kernel.slots.get(&CALC).answer.as_ref().filter(|(q, _)| q == query).map(|(_, a)| a.clone())
}

/// Rebuilds the grammar from every plugin's sets (the plugins changed). A set that doesn't load
/// is logged and its last good copy used instead. Sets may use each other's names, across
/// plugins, so a set that fails is tried again once another has loaded.
pub fn sync(s: &mut App, snaps: &[Snapshot]) {
    let loaded: Vec<(String, Vec<CalcInfo>)> = snaps.iter().filter(|s| !s.calcs.is_empty()).map(|s| (s.plugin.clone(), s.calcs.clone())).collect();
    let st = s.kernel.slots.get_mut(&CALC);
    if st.loaded == loaded {
        return;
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
    let query = s.launcher.query.text.clone();
    if s.launcher.stack.is_empty() {
        typed(s, &query);
    }
}
