//! The compiled grammar: every name and phrase from the core and the plugins' sets, checked as
//! each set is added. A set that fails any check is not added at all, and the caller keeps the
//! last good one ([`Grammar::try_add`] is all or nothing).

use std::collections::HashMap;
use std::sync::Arc;

use crate::ast::Expr;
use crate::eval::{Ctx, Env};
use crate::lex;
use crate::num::Num;
use crate::parse;
use crate::spec::{Def, HoleType, Prefixes, SetSpec};
use crate::value::Value;

/// One part of a phrase pattern.
#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    /// A word or symbol, lowercased.
    Word(String),
    Hole { name: Arc<str>, ty: HoleType },
}

#[derive(Clone, Debug)]
pub struct Phrase {
    pub pattern: String,
    pub parts: Vec<Part>,
    /// The body's readings, best first; the first that evaluates wins.
    pub body: Vec<Arc<Expr>>,
    pub set: usize,
}

/// What a name means, compiled.
#[derive(Clone, Debug)]
pub enum Entry {
    Base { dim: Arc<str> },
    Unit { value: Vec<Arc<Expr>>, zero: Option<Vec<Arc<Expr>>>, decimals: Option<u32> },
    /// A made prefixed name (`km`): `factor` times `of`.
    Prefixed { factor: Num, of: Arc<str> },
    Value { value: Vec<Arc<Expr>> },
    Function { params: Vec<(Arc<str>, HoleType)>, body: Vec<Arc<Expr>> },
    Builtin(crate::builtins::Builtin),
    /// `now`, `today`, `tomorrow`, `yesterday`.
    Clock(crate::builtins::Clock),
    /// A made name for an IANA zone (`tokyo` for `Asia/Tokyo`).
    Zone(Arc<str>),
}

impl Entry {
    /// Whether the name can follow `to` as a unit.
    pub fn is_unit(&self) -> bool {
        matches!(self, Entry::Base { .. } | Entry::Unit { .. } | Entry::Prefixed { .. })
    }
}

#[derive(Clone, Debug)]
pub struct Name {
    pub name: Arc<str>,
    pub set: usize,
    pub entry: Entry,
}

/// Who added a set.
#[derive(Clone, Debug)]
pub struct SetInfo {
    /// The plugin's id, or `core`.
    pub owner: String,
    pub id: String,
    pub as_of: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Grammar {
    /// Names written out by the core or a plugin, by exact text.
    names: HashMap<String, Arc<Name>>,
    /// Made names (prefixed units, zone cities): any written-out name wins over them, and the
    /// first made one wins over a later one.
    made: HashMap<String, Arc<Name>>,
    lower: HashMap<String, Vec<String>>,
    made_lower: HashMap<String, Vec<String>>,
    pub(crate) phrases: Vec<Phrase>,
    /// The base unit's name for each dimension, for showing quantities in base units.
    pub(crate) base_units: HashMap<Arc<str>, Arc<str>>,
    /// Decimals shown for an answer in exactly one dimension (money).
    pub(crate) decimals: HashMap<Arc<str>, u32>,
    pub(crate) sets: Vec<SetInfo>,
}

const SI: [(&str, i32); 14] = [("T", 12), ("G", 9), ("M", 6), ("k", 3), ("h", 2), ("da", 1), ("d", -1), ("c", -2), ("m", -3), ("µ", -6), ("u", -6), ("n", -9), ("p", -12), ("f", -15)];
const BINARY: [(&str, u32); 5] = [("Ki", 10), ("Mi", 20), ("Gi", 30), ("Ti", 40), ("Pi", 50)];

impl Grammar {
    /// The core's names (units, time, built-in functions, zones), with no plugin sets.
    pub fn core() -> Grammar {
        let mut g = Grammar::default();
        crate::core::install(&mut g);
        g
    }

    /// The name `text` means: written-out names first, exact text before any case.
    pub fn lookup(&self, text: &str) -> Option<&Arc<Name>> {
        if let Some(n) = self.names.get(text).or_else(|| self.made.get(text)) {
            return Some(n);
        }
        let low = text.to_lowercase();
        let unique = |index: &HashMap<String, Vec<String>>, table: &HashMap<String, Arc<Name>>| match index.get(&low).map(Vec::as_slice) {
            Some([one]) => table.get(one).cloned(),
            _ => None,
        };
        unique(&self.lower, &self.names).or_else(|| unique(&self.made_lower, &self.made)).and_then(|n| self.names.get(&*n.name).or_else(|| self.made.get(&*n.name)))
    }

    pub fn phrases(&self) -> &[Phrase] {
        &self.phrases
    }

    pub fn sets(&self) -> &[SetInfo] {
        &self.sets
    }

    pub(crate) fn insert(&mut self, name: &str, set: usize, entry: Entry) -> Result<(), String> {
        if lex::KEYWORDS.contains(&name.to_lowercase().as_str()) {
            return Err(format!("“{name}” is a reserved word"));
        }
        if let Some(prev) = self.names.get(name) {
            let owner = &self.sets[prev.set].owner;
            return Err(format!("“{name}” is defined by both {owner} and {}", self.sets[set].owner));
        }
        self.names.insert(name.to_owned(), Arc::new(Name { name: name.into(), set, entry }));
        self.lower.entry(name.to_lowercase()).or_default().push(name.to_owned());
        Ok(())
    }

    pub(crate) fn insert_made(&mut self, name: &str, set: usize, entry: Entry) {
        if self.made.contains_key(name) {
            return;
        }
        self.made.insert(name.to_owned(), Arc::new(Name { name: name.into(), set, entry }));
        self.made_lower.entry(name.to_lowercase()).or_default().push(name.to_owned());
    }

    pub(crate) fn new_set(&mut self, owner: &str, id: &str, as_of: Option<String>) -> usize {
        self.sets.push(SetInfo { owner: owner.to_owned(), id: id.to_owned(), as_of });
        self.sets.len() - 1
    }

    /// Adds `spec` from `owner`, or, when any check fails, changes nothing and says why.
    pub fn try_add(&mut self, owner: &str, spec: &SetSpec) -> Result<(), Vec<String>> {
        let mut next = self.clone();
        let errors = next.add(owner, spec);
        if errors.is_empty() {
            *self = next;
            Ok(())
        } else {
            Err(errors)
        }
    }

    fn add(&mut self, owner: &str, spec: &SetSpec) -> Vec<String> {
        let set = self.new_set(owner, &spec.id, spec.as_of.clone());
        let mut errors = Vec::new();
        let mut defined: Vec<(String, bool)> = Vec::new();
        for n in &spec.names {
            let name = n.name.trim();
            if name.is_empty() || name.chars().any(char::is_whitespace) {
                errors.push(format!("name “{}” must be one word", n.name));
                continue;
            }
            match self.compile(&n.def) {
                Ok(entry) => {
                    let (is_unit, prefixes) = match &n.def {
                        Def::BaseUnit { prefixes, dimension, decimals } => {
                            if let Some(prev) = self.base_units.get(dimension.as_str()) {
                                errors.push(format!("dimension “{dimension}” already has the base unit “{prev}”"));
                            }
                            self.base_units.insert(dimension.as_str().into(), name.into());
                            if let Some(d) = decimals {
                                self.decimals.insert(dimension.as_str().into(), *d);
                            }
                            (true, *prefixes)
                        }
                        Def::Unit { prefixes, .. } => (true, *prefixes),
                        _ => (false, Prefixes::None),
                    };
                    for alias in std::iter::once(name).chain(n.aliases.iter().map(|a| a.trim())) {
                        if let Err(e) = self.insert(alias, set, entry.clone()) {
                            errors.push(e);
                        }
                    }
                    if is_unit {
                        self.prefix(name, set, prefixes);
                        defined.push((name.to_owned(), true));
                    } else {
                        defined.push((name.to_owned(), false));
                    }
                }
                Err(e) => errors.push(format!("“{name}”: {e}")),
            }
        }
        for p in &spec.phrases {
            match self.compile_phrase(&p.pattern, &p.body, set) {
                Ok(phrase) => self.phrases.push(phrase),
                Err(e) => errors.push(format!("phrase “{}”: {e}", p.pattern)),
            }
        }
        if errors.is_empty() {
            errors.extend(self.check(&defined));
        }
        errors
    }

    /// Made prefixed names for unit `name`.
    fn prefix(&mut self, name: &str, set: usize, prefixes: Prefixes) {
        let si = |g: &mut Grammar| {
            for (p, e) in SI {
                let factor = Num::int(10).pow(&Num::int(e.into())).unwrap_or_else(|_| Num::one());
                g.insert_made(&format!("{p}{name}"), set, Entry::Prefixed { factor, of: name.into() });
            }
        };
        match prefixes {
            Prefixes::None => {}
            Prefixes::Si => si(self),
            Prefixes::Binary => {
                si(self);
                for (p, e) in BINARY {
                    let factor = Num::int(2).pow(&Num::int(e.into())).unwrap_or_else(|_| Num::one());
                    self.insert_made(&format!("{p}{name}"), set, Entry::Prefixed { factor, of: name.into() });
                }
            }
        }
    }

    fn compile(&self, def: &Def) -> Result<Entry, String> {
        Ok(match def {
            Def::BaseUnit { dimension, .. } => {
                if dimension.trim().is_empty() {
                    return Err("a BaseUnit needs a `dimension`".into());
                }
                Entry::Base { dim: dimension.trim().into() }
            }
            Def::Unit { value, zero, decimals, .. } => Entry::Unit { value: self.body(value)?, zero: zero.as_deref().map(|z| self.body(z)).transpose()?, decimals: *decimals },
            Def::Value { value } => Entry::Value { value: self.body(value)? },
            Def::Function { params, body } => {
                let mut ps = Vec::new();
                for p in params {
                    let n = p.name.trim();
                    if n.is_empty() || ps.iter().any(|(x, _): &(Arc<str>, HoleType)| &**x == n) {
                        return Err(format!("parameter “{n}” is empty or repeated"));
                    }
                    ps.push((n.into(), p.ty));
                }
                Entry::Function { params: ps, body: self.body(body)? }
            }
        })
    }

    /// Every reading of an expression written in a definition, best first.
    pub(crate) fn body(&self, text: &str) -> Result<Vec<Arc<Expr>>, String> {
        let toks = lex::tokenize(text)?;
        let mut rs = parse::readings(&toks, &self.phrases);
        if rs.is_empty() {
            return Err(format!("can't read “{text}”"));
        }
        rs.sort_by_key(|r| {
            let (w, c) = r.score(&self.phrases);
            (std::cmp::Reverse(w), c)
        });
        Ok(rs)
    }

    fn compile_phrase(&self, pattern: &str, body: &str, set: usize) -> Result<Phrase, String> {
        let mut parts = Vec::new();
        let mut rest = pattern;
        while !rest.is_empty() {
            if let Some(open) = rest.find('{') {
                parts.extend(words(&rest[..open])?);
                let close = rest[open..].find('}').ok_or("a `{` has no `}`")? + open;
                let inner = &rest[open + 1..close];
                let (name, ty) = inner.split_once(':').unwrap_or((inner, "Any"));
                let ty = HoleType::parse(ty.trim()).ok_or_else(|| format!("hole {{{inner}}}: the type must be Any, Number, Quantity, Moment, Period, Zone, Bool, Text, List or Function"))?;
                let name = name.trim();
                if name.is_empty() || parts.iter().any(|p| matches!(p, Part::Hole { name: n, .. } if &**n == name)) {
                    return Err(format!("hole {{{inner}}} needs a name used once"));
                }
                parts.push(Part::Hole { name: name.into(), ty });
                rest = &rest[close + 1..];
            } else {
                parts.extend(words(rest)?);
                rest = "";
            }
        }
        if !parts.iter().any(|p| matches!(p, Part::Word(_))) {
            return Err("the pattern needs at least one word".into());
        }
        let key = |ps: &[Part]| ps.iter().map(|p| match p { Part::Word(w) => w.clone(), Part::Hole { ty, .. } => format!("{{{}}}", ty.name()) }).collect::<Vec<_>>().join(" ");
        if let Some(dup) = self.phrases.iter().find(|q| key(&q.parts) == key(&parts)) {
            return Err(format!("the same pattern is already defined by {}", self.sets[dup.set].owner));
        }
        Ok(Phrase { pattern: pattern.to_owned(), parts, body: self.body(body)?, set })
    }

    /// Evaluates every unit and value just defined, so a bad one fails the set now.
    fn check(&self, defined: &[(String, bool)]) -> Vec<String> {
        let env = Env::fixed();
        let ctx = Ctx::new(self, &env);
        let mut errors = Vec::new();
        for (name, is_unit) in defined {
            let Some(n) = self.lookup(name) else { continue };
            match ctx.name_value(n) {
                Ok(Value::Quantity(q)) if *is_unit && q.num.is_zero() => errors.push(format!("unit “{name}” is zero")),
                Ok(Value::Quantity(_) | Value::Period(_)) => {}
                Ok(v) if *is_unit => errors.push(format!("unit “{name}” must be a quantity, got {}", v.kind())),
                Ok(_) => {}
                Err(e) => errors.push(format!("“{name}”: {e}")),
            }
        }
        errors
    }
}

/// The words of a pattern piece, lowercased.
fn words(text: &str) -> Result<Vec<Part>, String> {
    Ok(lex::tokenize(text)?.into_iter().map(|t| Part::Word(t.lower)).collect())
}
