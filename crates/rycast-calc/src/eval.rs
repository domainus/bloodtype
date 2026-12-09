//! Evaluates one reading. Every evaluation runs with a step budget and a depth limit, so a
//! plugin function that never ends just fails its reading: it can't hang the launcher.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::sync::Arc;

use jiff::{Span, Zoned};

use crate::ast::{BinOp, Expr, MomentLit};
use crate::grammar::{Entry, Grammar, Name};
use crate::num::Num;
use crate::value::{Dims, Func, Lambda, Moment, Period, Precision, Quantity, Shown, Value};

/// The steps one query may take, every reading together.
const STEPS: u32 = 300_000;
/// How deep names, phrases and function calls may nest.
const DEPTH: u32 = 48;

/// What a query is evaluated against: the clock and the home zone (in `now`).
#[derive(Clone, Debug)]
pub struct Env {
    pub now: Zoned,
}

impl Env {
    pub fn new(now: Zoned) -> Env {
        Env { now }
    }

    /// A fixed clock (1 Jan 2026, UTC), for checking definitions when a set is added.
    pub fn fixed() -> Env {
        let now = jiff::civil::date(2026, 1, 1).at(0, 0, 0, 0).to_zoned(jiff::tz::TimeZone::UTC).unwrap_or_else(|_| Zoned::now());
        Env { now }
    }
}

/// The names a reading sees besides the grammar's: phrase holes, parameters and `let`s.
#[derive(Clone, Debug, Default)]
pub struct Scope(Option<Arc<Frame>>);

#[derive(Debug)]
struct Frame {
    name: Arc<str>,
    value: Value,
    /// A hole's text as typed (the label `to <hole>` shows).
    label: Option<Arc<str>>,
    parent: Scope,
}

impl Scope {
    pub fn with(&self, name: Arc<str>, value: Value, label: Option<Arc<str>>) -> Scope {
        Scope(Some(Arc::new(Frame { name, value, label, parent: self.clone() })))
    }

    fn get(&self, text: &str) -> Option<(&Value, Option<&Arc<str>>)> {
        let mut at = &self.0;
        while let Some(f) = at {
            if &*f.name == text {
                return Some((&f.value, f.label.as_ref()));
            }
            at = &f.parent.0;
        }
        None
    }
}

pub struct Ctx<'g> {
    g: &'g Grammar,
    env: &'g Env,
    steps: Cell<u32>,
    depth: Cell<u32>,
    /// Names being evaluated, to catch one defined in terms of itself.
    visiting: RefCell<Vec<Arc<str>>>,
    /// The sets with an `asOf` whose names were used.
    pub(crate) used: RefCell<BTreeSet<usize>>,
}

struct Deeper<'c, 'g>(&'c Ctx<'g>);

impl Drop for Deeper<'_, '_> {
    fn drop(&mut self) {
        self.0.depth.set(self.0.depth.get().saturating_sub(1));
    }
}

fn dims_text(g: &Grammar, d: &Dims) -> String {
    crate::answer::base_units(g, d)
}

impl<'g> Ctx<'g> {
    pub fn new(g: &'g Grammar, env: &'g Env) -> Ctx<'g> {
        Ctx { g, env, steps: Cell::new(0), depth: Cell::new(0), visiting: RefCell::new(Vec::new()), used: RefCell::new(BTreeSet::new()) }
    }

    pub fn grammar(&self) -> &'g Grammar {
        self.g
    }

    fn deeper(&self) -> Result<Deeper<'_, 'g>, String> {
        let d = self.depth.get() + 1;
        if d > DEPTH {
            return Err("nested too deep (a function that never stops calling itself?)".into());
        }
        self.depth.set(d);
        Ok(Deeper(self))
    }

    /// The first of `readings` that evaluates, or the last error.
    pub fn eval_any(&self, readings: &[Arc<Expr>], scope: &Scope) -> Result<Value, String> {
        let mut last = String::from("nothing to evaluate");
        for r in readings {
            match self.eval(r, scope) {
                Ok(v) => return Ok(v),
                Err(e) => last = e,
            }
        }
        Err(last)
    }

    pub fn name_value(&self, n: &Name) -> Result<Value, String> {
        if self.g.sets()[n.set].as_of.is_some() {
            self.used.borrow_mut().insert(n.set);
        }
        let _d = self.deeper()?;
        Ok(match &n.entry {
            Entry::Base { dim } => Value::Quantity(Quantity::new(Num::one(), Dims::base(dim))),
            Entry::Unit { value, .. } | Entry::Value { value } => {
                if self.visiting.borrow().contains(&n.name) {
                    return Err(format!("“{}” refers to itself", n.name));
                }
                self.visiting.borrow_mut().push(n.name.clone());
                let v = self.eval_any(value, &Scope::default());
                self.visiting.borrow_mut().pop();
                v?
            }
            Entry::Prefixed { factor, of } => {
                let base = self.g.lookup(of).ok_or_else(|| format!("unknown unit “{of}”"))?.clone();
                match self.name_value(&base)? {
                    Value::Quantity(q) => Value::Quantity(Quantity::new(q.num.mul(factor)?, q.dims)),
                    v => return Err(format!("“{of}” is a {}, so it takes no prefix", v.kind())),
                }
            }
            Entry::Function { .. } => Value::Func(Func::Named(n.name.clone())),
            Entry::Builtin(b) => Value::Func(Func::Builtin(*b)),
            Entry::Clock(c) => self.clock(*c)?,
            Entry::Zone(id) => Value::Zone(jiff::tz::db().get(id).map_err(|e| e.to_string())?),
        })
    }

    fn clock(&self, c: crate::builtins::Clock) -> Result<Value, String> {
        use crate::builtins::Clock;
        let now = &self.env.now;
        match c {
            Clock::Now => return Ok(Value::Moment(Moment { at: now.clone(), precision: Precision::Minute })),
            Clock::LocalZone => return Ok(Value::Zone(now.time_zone().clone())),
            _ => {}
        }
        let today = now.date();
        let day = match c {
            Clock::Tomorrow => today.tomorrow(),
            Clock::Yesterday => today.yesterday(),
            _ => Ok(today),
        }
        .map_err(|e| e.to_string())?;
        self.day(day.year().into(), day.month().into(), day.day().into()).map(Value::Moment)
    }

    /// Midnight of a day in the home zone.
    pub fn day(&self, y: i64, m: i64, d: i64) -> Result<Moment, String> {
        let bad = || format!("{y}-{m}-{d} is not a date");
        let date = jiff::civil::Date::new(i16::try_from(y).map_err(|_| bad())?, i8::try_from(m).map_err(|_| bad())?, i8::try_from(d).map_err(|_| bad())?).map_err(|_| bad())?;
        let at = date.to_zoned(self.env.now.time_zone().clone()).map_err(|e| e.to_string())?;
        Ok(Moment { at, precision: Precision::Day })
    }

    /// A zone by IANA id (`Asia/Tokyo`) or city (`tokyo`).
    pub fn zone(&self, text: &str) -> Result<jiff::tz::TimeZone, String> {
        if let Ok(z) = jiff::tz::db().get(text) {
            return Ok(z);
        }
        let city = text.trim().replace(' ', "_");
        match self.g.lookup(&city).map(|n| &n.entry) {
            Some(Entry::Zone(id)) => jiff::tz::db().get(id).map_err(|e| e.to_string()),
            _ => Err(format!("unknown time zone “{text}”")),
        }
    }

    fn moment_lit(&self, lit: &MomentLit) -> Result<Value, String> {
        match lit {
            MomentLit::Date { year: Some(y), month, day } => self.day((*y).into(), (*month).into(), (*day).into()).map(Value::Moment),
            MomentLit::Date { year: None, month, day } => {
                // The nearest such day: three days back is likelier meant than a year ahead
                // (`Tinycast/Features/Calculator/Model/CalcDateTime.swift`, "nearest" bias).
                let today = self.env.now.date();
                let mut best: Option<(i64, Moment)> = None;
                for y in [today.year() - 1, today.year(), today.year() + 1] {
                    let Ok(m) = self.day(y.into(), (*month).into(), (*day).into()) else { continue };
                    let gap = (m.at.date() - today).get_days().abs().into();
                    if best.as_ref().is_none_or(|(g, _)| gap < *g) {
                        best = Some((gap, m));
                    }
                }
                best.map(|(_, m)| Value::Moment(m)).ok_or_else(|| format!("{month}/{day} is not a date"))
            }
            MomentLit::Clock { h, m, s } => {
                let at = self.env.now.date().at(*h, *m, *s, 0).to_zoned(self.env.now.time_zone().clone()).map_err(|e| e.to_string())?;
                Ok(Value::Moment(Moment { at, precision: Precision::Minute }))
            }
        }
    }

    pub fn eval(&self, e: &Expr, scope: &Scope) -> Result<Value, String> {
        let steps = self.steps.get() + 1;
        if steps > STEPS {
            return Err("step budget used up".into());
        }
        self.steps.set(steps);
        match e {
            Expr::Num(n) => Ok(Value::num(n.clone())),
            Expr::Text(t) => Ok(Value::Text(t.clone())),
            Expr::Bool(b) => Ok(Value::Bool(*b)),
            Expr::Name { text, .. } => match scope.get(text) {
                Some((v, _)) => Ok(v.clone()),
                None => {
                    let n = self.g.lookup(text).ok_or_else(|| format!("unknown name “{text}”"))?.clone();
                    self.name_value(&n)
                }
            },
            Expr::Moment(lit) => self.moment_lit(lit),
            Expr::List(xs) => Ok(Value::List(xs.iter().map(|x| self.eval(x, scope)).collect::<Result<_, _>>()?)),
            Expr::Neg(x) => match self.eval(x, scope)? {
                Value::Quantity(q) => Ok(Value::Quantity(Quantity::new(q.num.neg(), q.dims))),
                Value::Period(p) => Ok(Value::Period(Period { months: -p.months, days: -p.days })),
                v => Err(format!("can't negate a {}", v.kind())),
            },
            Expr::Not(x) => match self.eval(x, scope)? {
                Value::Bool(b) => Ok(Value::Bool(!b)),
                v => Err(format!("not wants true or false, got {}", v.kind())),
            },
            // `and`/`or` stop at the left side when it decides, so `n > 1 and f(n)` never calls
            // `f` for n <= 1.
            Expr::Binary(op @ (BinOp::And | BinOp::Or), a, b) => match self.eval(a, scope)? {
                Value::Bool(x) if x == (*op == BinOp::Or) => Ok(Value::Bool(x)),
                Value::Bool(_) => match self.eval(b, scope)? {
                    Value::Bool(y) => Ok(Value::Bool(y)),
                    v => Err(format!("{} wants true or false, got {}", op.symbol(), v.kind())),
                },
                v => Err(format!("{} wants true or false, got {}", op.symbol(), v.kind())),
            },
            Expr::Binary(op, a, b) => {
                let (va, vb) = (self.eval(a, scope)?, self.eval(b, scope)?);
                self.binary(*op, va, vb)
            }
            Expr::Implicit(a, b) => {
                if let Expr::Name { text, .. } = &**b
                    && scope.get(text).is_none()
                    && let Some(n) = self.g.lookup(text).cloned()
                    && let Entry::Unit { zero: Some(zero), .. } = &n.entry
                {
                    // `n °C` is an absolute temperature.
                    let x = self.eval(a, scope)?.as_number("a temperature")?;
                    let scale = self.name_value(&n)?.as_quantity("a unit")?;
                    let z = self.eval_any(zero, &Scope::default())?.as_quantity("a unit's zero")?;
                    return Ok(Value::Quantity(Quantity::new(x.mul(&scale.num)?.add(&z.num)?, scale.dims)));
                }
                let (va, vb) = (self.eval(a, scope)?, self.eval(b, scope)?);
                self.binary(BinOp::Mul, va, vb)
            }
            Expr::To(a, b, label) => self.convert(a, b, label, scope),
            Expr::Call(f, args) => {
                let Value::Func(func) = self.eval(f, scope)? else { return Err("only a function can be called".into()) };
                let args = args.iter().map(|x| self.eval(x, scope)).collect::<Result<Vec<_>, _>>()?;
                self.apply(&func, args)
            }
            Expr::Lambda(params, body) => Ok(Value::Func(Func::Lambda(Arc::new(Lambda { params: params.clone(), body: body.clone(), scope: scope.clone() })))),
            Expr::Let(name, v, body) => {
                let value = self.eval(v, scope)?;
                self.eval(body, &scope.with(name.clone(), value, None))
            }
            Expr::If(c, a, b) => match self.eval(c, scope)? {
                Value::Bool(true) => self.eval(a, scope),
                Value::Bool(false) => self.eval(b, scope),
                v => Err(format!("if wants true or false, got {}", v.kind())),
            },
            Expr::Phrase { id, holes } => {
                let p = &self.g.phrases[*id];
                let mut sc = Scope::default();
                let names = p.parts.iter().filter_map(|part| match part {
                    crate::grammar::Part::Hole { name, ty } => Some((name, *ty)),
                    crate::grammar::Part::Word(_) => None,
                });
                for ((name, ty), (expr, text)) in names.zip(holes) {
                    let v = self.eval(expr, scope)?;
                    if !v.fits(ty) {
                        return Err(format!("{{{name}:{}}} got {}", ty.name(), v.kind()));
                    }
                    sc = sc.with(name.clone(), v, Some(text.clone()));
                }
                let _d = self.deeper()?;
                self.eval_any(&p.body, &sc)
            }
        }
    }

    /// Checks that `b` names only units (or a function to apply), then converts.
    fn convert(&self, a: &Expr, b: &Expr, label: &Arc<str>, scope: &Scope) -> Result<Value, String> {
        let mut bad = None;
        b.walk(&mut |e| {
            if let Expr::Name { text, .. } = e
                && scope.get(text).is_none()
                && let Some(n) = self.g.lookup(text)
                && matches!(n.entry, Entry::Value { .. } | Entry::Clock(_) | Entry::Zone(_))
            {
                bad.get_or_insert_with(|| format!("“{text}” is not a unit, so it can't follow “to”"));
            }
        });
        if let Some(e) = bad {
            return Err(e);
        }
        let va = self.eval(a, scope)?;
        let vb = self.eval(b, scope)?;
        if let Value::Func(f) = &vb {
            return self.apply(f, vec![va]);
        }
        let left = va.as_quantity("to")?;
        let target = vb.as_quantity("to")?;
        if left.dims != target.dims {
            return Err(format!("can't convert {} to {}", dims_text(self.g, &left.dims), dims_text(self.g, &target.dims)));
        }
        let (label, zero) = match b {
            Expr::Name { text, .. } => match scope.get(text) {
                Some((_, Some(l))) => (l.clone(), None),
                Some((_, None)) => (label.clone(), None),
                None => {
                    let zero = match self.g.lookup(text).map(|n| &n.entry) {
                        Some(Entry::Unit { zero: Some(z), .. }) => Some(self.eval_any(z, &Scope::default())?.as_quantity("a unit's zero")?.num),
                        _ => None,
                    };
                    (label.clone(), zero)
                }
            },
            _ => (label.clone(), None),
        };
        Ok(Value::Quantity(Quantity { num: left.num, dims: left.dims, shown: Some(Shown { label: label.to_string(), factor: target.num, zero }) }))
    }

    pub fn apply(&self, f: &Func, args: Vec<Value>) -> Result<Value, String> {
        let _d = self.deeper()?;
        match f {
            Func::Builtin(b) => crate::builtins::call(self, *b, args),
            Func::Base(r) => {
                let mut args = args;
                args.push(Value::num(Num::int((*r).into())));
                crate::builtins::call(self, crate::builtins::Builtin::Base, args)
            }
            Func::Named(name) => {
                let n = self.g.lookup(name).ok_or_else(|| format!("unknown function “{name}”"))?;
                let Entry::Function { params, body } = &n.entry else { return Err(format!("“{name}” is not a function")) };
                if params.len() != args.len() {
                    return Err(format!("{name} takes {} value(s), got {}", params.len(), args.len()));
                }
                let mut sc = Scope::default();
                for ((p, ty), v) in params.iter().zip(args) {
                    if !v.fits(*ty) {
                        return Err(format!("{name}: “{p}” wants {}, got {}", ty.name(), v.kind()));
                    }
                    sc = sc.with(p.clone(), v, None);
                }
                self.eval_any(body, &sc)
            }
            Func::Lambda(l) => {
                if l.params.len() != args.len() {
                    return Err(format!("this function takes {} value(s), got {}", l.params.len(), args.len()));
                }
                let mut sc = l.scope.clone();
                for (p, v) in l.params.iter().zip(args) {
                    sc = sc.with(p.clone(), v, None);
                }
                self.eval(&l.body, &sc)
            }
        }
    }

    fn binary(&self, op: BinOp, a: Value, b: Value) -> Result<Value, String> {
        use BinOp::*;
        use Value as V;
        let g = self.g;
        match (op, a, b) {
            (And | Or, V::Bool(x), V::Bool(y)) => Ok(V::Bool(if op == And { x && y } else { x || y })),
            (And | Or, x, y) => Err(format!("{} wants true or false, got {} and {}", op.symbol(), x.kind(), y.kind())),
            (Eq | Ne, V::Bool(x), V::Bool(y)) => Ok(V::Bool((x == y) == (op == Eq))),
            (Eq | Ne, V::Text(x), V::Text(y)) => Ok(V::Bool((x == y) == (op == Eq))),
            (Eq | Ne | Lt | Le | Gt | Ge, V::Moment(x), V::Moment(y)) => Ok(V::Bool(compare(op, x.at.timestamp().cmp(&y.at.timestamp())))),
            (Eq | Ne | Lt | Le | Gt | Ge, x, y) => {
                let (x, y) = (x.as_quantity(op.symbol())?, y.as_quantity(op.symbol())?);
                if x.dims != y.dims {
                    return Err(format!("can't compare {} and {}", dims_text(g, &x.dims), dims_text(g, &y.dims)));
                }
                Ok(V::Bool(compare(op, x.num.cmp(&y.num))))
            }
            (Add, V::Text(x), V::Text(y)) => Ok(V::Text(x + &y)),
            (Add, V::List(mut x), V::List(y)) => {
                x.extend(y);
                Ok(V::List(x))
            }
            (Add | Sub, V::Moment(m), V::Period(p)) => {
                let k = if op == Add { 1 } else { -1 };
                let span = Span::new().try_months(k * p.months).and_then(|s| s.try_days(k * p.days)).map_err(|e| e.to_string())?;
                let at = m.at.checked_add(span).map_err(|e| e.to_string())?;
                Ok(V::Moment(Moment { at, precision: m.precision }))
            }
            (Add, V::Period(p), V::Moment(m)) => self.binary(Add, V::Moment(m), V::Period(p)),
            (Add | Sub, V::Moment(m), V::Quantity(q)) => {
                if q.dims != Dims::base(crate::core::TIME) {
                    return Err(format!("can't add {} to a moment", dims_text(g, &q.dims)));
                }
                let secs = if op == Add { q.num } else { q.num.neg() };
                let d = jiff::SignedDuration::try_from_secs_f64(secs.to_f64()).map_err(|e| e.to_string())?;
                let at = m.at.checked_add(d).map_err(|e| e.to_string())?;
                let whole_days = secs.rem(&Num::int(crate::value::DAY_SECONDS)).is_ok_and(|r| r.is_zero());
                let precision = if m.precision == Precision::Day && whole_days { Precision::Day } else { Precision::Minute };
                Ok(V::Moment(Moment { at, precision }))
            }
            (Sub, V::Moment(x), V::Moment(y)) => {
                let d = x.at.timestamp().duration_since(y.at.timestamp());
                let secs = Num::int(d.as_secs()).add(&Num::ratio(d.subsec_nanos().into(), 1_000_000_000))?;
                Ok(V::Quantity(Quantity::new(secs, Dims::base(crate::core::TIME))))
            }
            (Add | Sub, V::Period(x), V::Period(y)) => {
                let k = if op == Add { 1 } else { -1 };
                Ok(V::Period(Period { months: x.months + k * y.months, days: x.days + k * y.days }))
            }
            (Mul, V::Period(p), V::Quantity(q)) | (Mul, V::Quantity(q), V::Period(p)) if q.dims.is_none() && q.num.small_int().is_some() => {
                let k = q.num.small_int().unwrap_or(1);
                Ok(V::Period(Period { months: p.months * k, days: p.days * k }))
            }
            (op @ (Add | Sub | Mul | Div | Mod | Pow), x, y) => {
                let (x, y) = (x.as_quantity(op.symbol())?, y.as_quantity(op.symbol())?);
                let q = match op {
                    Add | Sub => {
                        if x.dims != y.dims {
                            let verb = if op == Add { "add" } else { "subtract" };
                            return Err(format!("can't {verb} {} and {}", dims_text(g, &x.dims), dims_text(g, &y.dims)));
                        }
                        Quantity::new(if op == Add { x.num.add(&y.num)? } else { x.num.sub(&y.num)? }, x.dims)
                    }
                    Mul => Quantity::new(x.num.mul(&y.num)?, x.dims.mul(&y.dims, 1)),
                    Div => Quantity::new(x.num.div(&y.num)?, x.dims.mul(&y.dims, -1)),
                    Mod => {
                        if x.dims != y.dims {
                            return Err("mod needs one unit".into());
                        }
                        Quantity::new(x.num.rem(&y.num)?, x.dims)
                    }
                    _ => {
                        if !y.dims.is_none() {
                            return Err("a power must be a plain number".into());
                        }
                        let dims = if x.dims.is_none() {
                            Dims::default()
                        } else {
                            let k = y.num.small_int().filter(|k| k.abs() <= 64).ok_or("a unit can only take a whole power")?;
                            x.dims.pow(k as i32)
                        };
                        Quantity::new(x.num.pow(&y.num)?, dims)
                    }
                };
                Ok(V::Quantity(q))
            }
        }
    }
}

fn compare(op: BinOp, o: std::cmp::Ordering) -> bool {
    match op {
        BinOp::Eq => o.is_eq(),
        BinOp::Ne => o.is_ne(),
        BinOp::Lt => o.is_lt(),
        BinOp::Le => o.is_le(),
        BinOp::Gt => o.is_gt(),
        _ => o.is_ge(),
    }
}
