//! A query in, an answer row (or a reason for none) out. Readings are ranked by phrase words
//! matched (most first), then phrases used (fewest first); a remaining tie goes to the first
//! reading found (Ryan, Dec 9), which is the order the sets were added and, inside a set, the
//! order its phrases are listed.

use std::sync::Arc;

use crate::ast::Expr;
use crate::eval::{Ctx, Env, Scope};
use crate::grammar::Grammar;
use crate::lex;
use crate::num::Num;
use crate::parse;
use crate::value::{Dims, Precision, Quantity, Value};

/// Decimals an answer shows unless its unit says otherwise.
pub const DECIMALS: u32 = 6;

/// The answer row.
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    /// As shown: `1,628.89 usd`.
    pub text: String,
    /// What ↵ copies: the same without thousands separators.
    pub copy: String,
    /// The value's kind (`Quantity`, `Moment`, `Text`, …).
    pub kind: &'static str,
    /// "fx as of 2026-12-09" for each dated set the answer used.
    pub as_of: Vec<String>,
}

/// Why a query gets no answer row.
#[derive(Clone, Debug, PartialEq)]
pub enum Silence {
    Empty,
    /// It doesn't read as an expression.
    Unreadable(String),
    /// A number, a name, a date or `5 m` alone: an ordinary app search.
    NothingToDo,
    /// Every reading failed; the first one's error.
    Failed(String),
    /// The answer is a function or a bare zone (`new york` alone), which have nothing to show.
    NotShowable(&'static str),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    Answer(Answer),
    Silent(Silence),
}

/// One reading, for `rycast calc --explain`.
#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    pub text: String,
    pub phrase_words: usize,
    pub phrases: usize,
    pub result: Result<String, String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Analysis {
    pub tokens: Vec<String>,
    /// Ranked: the first `Ok` one is the answer.
    pub readings: Vec<Reading>,
    pub outcome: Outcome,
}

/// Answers `query`.
pub fn analyze(g: &Grammar, env: &Env, query: &str) -> Analysis {
    let toks = match lex::tokenize(query) {
        Ok(t) => t,
        Err(e) => return Analysis { tokens: Vec::new(), readings: Vec::new(), outcome: Outcome::Silent(Silence::Unreadable(e)) },
    };
    let tokens = toks.iter().map(|t| t.text.clone()).collect();
    if toks.is_empty() {
        return Analysis { tokens, readings: Vec::new(), outcome: Outcome::Silent(Silence::Empty) };
    }
    let mut rs = parse::readings(&toks, &g.phrases);
    rs.sort_by_key(|r| {
        let (w, c) = r.score(&g.phrases);
        (std::cmp::Reverse(w), c)
    });
    let ctx = Ctx::new(g, env);
    let mut readings = Vec::new();
    let mut winner: Option<(Arc<Expr>, Value)> = None;
    for r in &rs {
        let (phrase_words, phrases) = r.score(&g.phrases);
        let result = ctx.eval(r, &Scope::default());
        readings.push(Reading { text: r.show(&g.phrases), phrase_words, phrases, result: result.as_ref().map(|v| show(g, v, None).text).map_err(Clone::clone) });
        if let (Ok(v), None) = (result, &winner) {
            winner = Some((r.clone(), v));
        }
    }
    let outcome = match winner {
        None if rs.is_empty() => Outcome::Silent(Silence::Unreadable("no way to read it".into())),
        None => Outcome::Silent(Silence::Failed(readings.first().and_then(|r| r.result.clone().err()).unwrap_or_default())),
        Some((r, _)) if !r.does_something() => Outcome::Silent(Silence::NothingToDo),
        Some((_, Value::Func(_))) => Outcome::Silent(Silence::NotShowable("Function")),
        Some((_, Value::Zone(_))) => Outcome::Silent(Silence::NotShowable("Zone")),
        Some((r, v)) => {
            let shown = show(g, &v, Some(&r));
            let as_of = ctx.used.borrow().iter().filter_map(|&s| g.sets()[s].as_of.as_ref().map(|d| format!("{} as of {d}", g.sets()[s].id))).collect();
            Outcome::Answer(Answer { text: shown.text, copy: shown.copy, kind: v.kind(), as_of })
        }
    };
    Analysis { tokens, readings, outcome }
}

/// Reads `query` as a moment, for a form's date field (`tomorrow`, `dec 24 9am`, `fri`): the
/// first reading, in the same rank order as [`analyze`], that evaluates to one. A lone date is
/// enough here, unlike the answer row, which stays silent for it.
pub fn read_moment(g: &Grammar, env: &Env, query: &str) -> Option<(jiff::Zoned, Precision)> {
    let toks = lex::tokenize(query).ok()?;
    let mut rs = parse::readings(&toks, &g.phrases);
    rs.sort_by_key(|r| {
        let (w, c) = r.score(&g.phrases);
        (std::cmp::Reverse(w), c)
    });
    let ctx = Ctx::new(g, env);
    rs.iter().find_map(|r| match ctx.eval(r, &Scope::default()) {
        Ok(Value::Moment(m)) => Some((m.at, m.precision)),
        _ => None,
    })
}

pub struct Shown {
    pub text: String,
    pub copy: String,
}

/// A number with up to `places` decimals (exactly `places` when `fixed`), or scientific when
/// it is too big or too small to read that way (below 0.0001, or below the last fixed decimal
/// when more than 4 are fixed: `0.00001075 btc`).
fn number(n: &Num, places: u32, fixed: bool, group: bool) -> String {
    let a = n.abs().to_f64();
    let tiny = if fixed { 1e-4_f64.min(10f64.powi(-(places as i32))) } else { 1e-4 };
    if a >= 1e15 || (a != 0.0 && a < tiny) {
        return n.scientific(6);
    }
    let s = n.fixed(places, group);
    if !fixed || places == 0 {
        return s;
    }
    let decimals = s.split_once('.').map_or(0, |(_, f)| f.len());
    let pad = places as usize - decimals.min(places as usize);
    let dot = if decimals == 0 { "." } else { "" };
    format!("{s}{dot}{}", "0".repeat(pad))
}

/// Quantity dims written with base unit names: `m/s`, `kg·m^2`.
pub fn base_units(g: &Grammar, d: &Dims) -> String {
    if d.is_none() {
        return "number".into();
    }
    let name = |dim: &str| g.base_units.get(dim).map_or_else(|| dim.to_owned(), |n| n.to_string());
    let part = |dim: &str, e: i32| if e.abs() == 1 { name(dim) } else { format!("{}^{}", name(dim), e.abs()) };
    let up: Vec<String> = d.0.iter().filter(|(_, e)| **e > 0).map(|(k, e)| part(k, *e)).collect();
    let down: Vec<String> = d.0.iter().filter(|(_, e)| **e < 0).map(|(k, e)| part(k, *e)).collect();
    let up = if up.is_empty() { "1".to_owned() } else { up.join("·") };
    if down.is_empty() { up } else { format!("{up}/{}", down.join("·")) }
}

/// The unit to show a quantity in when no `to` chose one: the first unit the reading typed
/// with exactly these dims (`19 m + 47%` shows `m`, `15% tip on 80 usd` shows `usd`), else one
/// built from the first unit typed for each dimension (`100 km / 2 h` shows `km/h`), else none
/// (base units). Returns the label and the unit's size in base units.
fn display_unit(g: &Grammar, reading: &Expr, dims: &Dims) -> Option<(String, Num)> {
    let mut names: Vec<(usize, Arc<str>)> = Vec::new();
    // A phrase's own words and its body's names (`{x:Number} l / 100 km to mpg` answering in
    // mpg): candidates only for an exact match, after everything typed in a hole.
    let mut worded: Vec<Arc<str>> = Vec::new();
    reading.walk(&mut |e| match e {
        Expr::Name { text, pos } => names.push((*pos, text.clone())),
        Expr::Phrase { id, .. } => {
            if let Some(ph) = g.phrases.get(*id) {
                worded.extend(ph.parts.iter().filter_map(|p| match p {
                    crate::grammar::Part::Word(w) => Some(Arc::from(w.as_str())),
                    crate::grammar::Part::Hole { .. } => None,
                }));
                if let Some(body) = ph.body.first() {
                    body.walk(&mut |b| {
                        if let Expr::Name { text, .. } = b {
                            worded.push(text.clone());
                        }
                    });
                }
            }
        }
        _ => {}
    });
    names.sort_by_key(|(p, _)| *p);
    let env = Env::fixed();
    let ctx = Ctx::new(g, &env);
    let unit = |text: &Arc<str>| -> Option<(String, Quantity)> {
        let n = g.lookup(text)?;
        if !n.entry.is_unit() || matches!(&n.entry, crate::grammar::Entry::Unit { zero: Some(_), .. }) {
            return None;
        }
        match ctx.name_value(n).ok()? {
            Value::Quantity(q) if !q.dims.is_none() => Some((text.to_string(), q)),
            _ => None,
        }
    };
    let typed: Vec<(String, Quantity)> = names.iter().filter_map(|(_, text)| unit(text)).collect();
    let exact = typed.iter().find(|(_, q)| &q.dims == dims).cloned().or_else(|| worded.iter().filter_map(unit).find(|(_, q)| &q.dims == dims));
    if let Some((label, q)) = exact {
        return Some((label, q.num));
    }
    let mut factor = Num::one();
    let mut used = false;
    let (mut up, mut down) = (Vec::new(), Vec::new());
    for (dim, e) in &dims.0 {
        let (label, size) = match typed.iter().find(|(_, q)| q.dims == Dims::base(dim)) {
            Some((l, q)) => {
                used = true;
                (l.clone(), q.num.clone())
            }
            None => (g.base_units.get(dim).map_or_else(|| dim.to_string(), |n| n.to_string()), Num::one()),
        };
        factor = factor.mul(&size.pow(&Num::int((*e).into())).ok()?).ok()?;
        let part = if e.abs() == 1 { label } else { format!("{label}^{}", e.abs()) };
        if *e > 0 { up.push(part) } else { down.push(part) }
    }
    if !used {
        return None;
    }
    let up = if up.is_empty() { "1".to_owned() } else { up.join("·") };
    let label = if down.is_empty() { up } else { format!("{up}/{}", down.join("·")) };
    Some((label, factor))
}

/// Fixed decimals for an answer shown in `label`: the unit's own (`btc`), else its dimension's
/// (money), else none.
fn decimals_for(g: &Grammar, dims: &Dims, label: Option<&str>) -> Option<u32> {
    let own = label.and_then(|l| g.lookup(l)).and_then(|n| match &n.entry {
        crate::grammar::Entry::Unit { decimals, .. } => *decimals,
        _ => None,
    });
    own.or_else(|| dims.single().and_then(|d| g.decimals.get(d)).copied())
}

fn quantity(g: &Grammar, q: &Quantity, reading: Option<&Expr>, group: bool) -> String {
    if let Some(s) = &q.shown {
        let fixed = decimals_for(g, &q.dims, Some(&s.label));
        let places = fixed.unwrap_or(DECIMALS);
        let v = match &s.zero {
            Some(z) => q.num.sub(z).and_then(|x| x.div(&s.factor)),
            None => q.num.div(&s.factor),
        };
        return match v {
            Ok(v) => join(number(&v, places, fixed.is_some(), group), &s.label),
            Err(e) => e,
        };
    }
    if q.dims.is_none() {
        return number(&q.num, DECIMALS, false, group);
    }
    if let Some((label, factor)) = reading.and_then(|r| display_unit(g, r, &q.dims))
        && let Ok(v) = q.num.div(&factor)
    {
        let fixed = decimals_for(g, &q.dims, Some(&label));
        let places = fixed.unwrap_or(DECIMALS);
        return join(number(&v, places, fixed.is_some(), group), &label);
    }
    let fixed = decimals_for(g, &q.dims, None);
    format!("{} {}", number(&q.num, fixed.unwrap_or(DECIMALS), fixed.is_some(), group), base_units(g, &q.dims))
}

/// A number and its unit: `12.5%`, `73.4 °F`.
fn join(n: String, unit: &str) -> String {
    if unit == "%" { format!("{n}%") } else { format!("{n} {unit}") }
}

fn moment(m: &crate::value::Moment) -> String {
    let fmt = match m.precision {
        Precision::Day => "%a %-d %b %Y",
        Precision::Minute => "%a %-d %b %Y, %H:%M",
    };
    m.at.strftime(fmt).to_string()
}

fn period(p: &crate::value::Period) -> String {
    let mut parts = Vec::new();
    let plural = |n: i64, w: &str| if n.abs() == 1 { format!("{n} {w}") } else { format!("{n} {w}s") };
    let (y, mo) = (p.months / 12, p.months % 12);
    if y != 0 {
        parts.push(plural(y, "year"));
    }
    if mo != 0 {
        parts.push(plural(mo, "month"));
    }
    if p.days != 0 && p.days % 7 == 0 {
        parts.push(plural(p.days / 7, "week"));
    } else if p.days != 0 {
        parts.push(plural(p.days, "day"));
    }
    if parts.is_empty() { "0 days".into() } else { parts.join(" ") }
}

/// A value as the answer row shows it, and as ↵ copies it.
pub fn show(g: &Grammar, v: &Value, reading: Option<&Expr>) -> Shown {
    let text = |group: bool| -> String {
        match v {
            Value::Quantity(q) => quantity(g, q, reading, group),
            Value::Moment(m) => moment(m),
            Value::Period(p) => period(p),
            Value::Zone(z) => z.iana_name().unwrap_or("zone").to_owned(),
            Value::Bool(b) => b.to_string(),
            Value::Text(t) => t.clone(),
            Value::List(xs) => format!("[{}]", xs.iter().map(|x| show(g, x, None).text).collect::<Vec<_>>().join(", ")),
            Value::Func(_) => "a function".into(),
        }
    };
    Shown { text: text(true), copy: text(false) }
}
