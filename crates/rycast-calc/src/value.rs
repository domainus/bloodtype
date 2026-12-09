//! What an expression evaluates to. The kinds are closed: plugins can't add one.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::ast::Expr;
use crate::num::Num;
use crate::spec::HoleType;

/// A product of base dimensions with whole exponents (`m/s` is `{length: 1, time: -1}`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Dims(pub BTreeMap<Arc<str>, i32>);

impl Dims {
    pub fn base(dim: &str) -> Dims {
        Dims(BTreeMap::from([(Arc::from(dim), 1)]))
    }

    pub fn is_none(&self) -> bool {
        self.0.is_empty()
    }

    pub fn mul(&self, o: &Dims, sign: i32) -> Dims {
        let mut d = self.0.clone();
        for (k, e) in &o.0 {
            let v = d.get(k).copied().unwrap_or(0) + sign * e;
            if v == 0 {
                d.remove(k);
            } else {
                d.insert(k.clone(), v);
            }
        }
        Dims(d)
    }

    pub fn pow(&self, k: i32) -> Dims {
        Dims(self.0.iter().filter(|_| k != 0).map(|(d, e)| (d.clone(), e * k)).collect())
    }

    /// The one dimension, when this is exactly one dimension to the first power.
    pub fn single(&self) -> Option<&str> {
        match self.0.iter().collect::<Vec<_>>().as_slice() {
            [(d, 1)] => Some(d),
            _ => None,
        }
    }
}

/// How an answer is shown after `to <unit>`: in that unit.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    /// The unit as typed.
    pub label: String,
    /// The unit's size in base units.
    pub factor: Num,
    /// Where zero of the unit sits, in base units (°C).
    pub zero: Option<Num>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Quantity {
    pub num: Num,
    pub dims: Dims,
    /// Set by `to`; arithmetic drops it.
    pub shown: Option<Shown>,
}

impl Quantity {
    pub fn new(num: Num, dims: Dims) -> Quantity {
        Quantity { num, dims, shown: None }
    }

    pub fn number(num: Num) -> Quantity {
        Quantity::new(num, Dims::default())
    }
}

/// How much of a moment's time matters for showing it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Precision {
    /// A date: shown without a time.
    Day,
    /// A date and a clock time.
    Minute,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Moment {
    pub at: jiff::Zoned,
    pub precision: Precision,
}

/// A calendar span: whole months (a year is 12) and whole days (a week is 7). Added to a moment
/// it moves the calendar, keeping the wall clock; converted to a duration, a month is
/// 30.436875 days (the average Gregorian month, 365.2425 / 12; Ryan, Dec 9).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Period {
    pub months: i64,
    pub days: i64,
}

/// Seconds in a day, a month and a year when a period becomes a duration.
pub const DAY_SECONDS: i64 = 86_400;
/// 30.436875 days in seconds.
pub const MONTH_SECONDS: i64 = 2_629_746;

#[derive(Clone, Debug)]
pub enum Func {
    /// A function written into the core (`sqrt`, `hex`, `map`).
    Builtin(crate::builtins::Builtin),
    /// `base(7)`: the base given, waiting for the number.
    Base(u32),
    /// A plugin's `Function` name.
    Named(Arc<str>),
    /// `(a, b) => a + b`, with the names it saw when it was made.
    Lambda(Arc<Lambda>),
}

#[derive(Debug)]
pub struct Lambda {
    pub params: Vec<Arc<str>>,
    pub body: Arc<Expr>,
    pub scope: crate::eval::Scope,
}

#[derive(Clone, Debug)]
pub enum Value {
    Quantity(Quantity),
    Moment(Moment),
    Period(Period),
    Zone(jiff::tz::TimeZone),
    Bool(bool),
    Text(String),
    List(Vec<Value>),
    Func(Func),
}

impl Value {
    pub fn num(n: Num) -> Value {
        Value::Quantity(Quantity::number(n))
    }

    /// The kind's name, for messages and type checks.
    pub fn kind(&self) -> &'static str {
        match self {
            Value::Quantity(q) if q.dims.is_none() => "Number",
            Value::Quantity(_) => "Quantity",
            Value::Moment(_) => "Moment",
            Value::Period(_) => "Period",
            Value::Zone(_) => "Zone",
            Value::Bool(_) => "Bool",
            Value::Text(_) => "Text",
            Value::List(_) => "List",
            Value::Func(_) => "Function",
        }
    }

    pub fn fits(&self, t: HoleType) -> bool {
        match (t, self) {
            (HoleType::Any, _) => true,
            (HoleType::Number, Value::Quantity(q)) => q.dims.is_none(),
            (HoleType::Quantity, Value::Quantity(_))
            | (HoleType::Moment, Value::Moment(_))
            | (HoleType::Period, Value::Period(_))
            | (HoleType::Zone, Value::Zone(_))
            | (HoleType::Bool, Value::Bool(_))
            | (HoleType::Text, Value::Text(_))
            | (HoleType::List, Value::List(_))
            | (HoleType::Function, Value::Func(_)) => true,
            _ => false,
        }
    }

    /// A plain number, or an error naming what it got.
    pub fn as_number(&self, what: &str) -> Result<Num, String> {
        match self {
            Value::Quantity(q) if q.dims.is_none() => Ok(q.num.clone()),
            v => Err(format!("{what} wants a number, got {}", v.kind())),
        }
    }

    pub fn as_quantity(&self, what: &str) -> Result<Quantity, String> {
        match self {
            Value::Quantity(q) => Ok(Quantity { shown: None, ..q.clone() }),
            Value::Period(p) => Ok(p.duration()),
            v => Err(format!("{what} wants a quantity, got {}", v.kind())),
        }
    }
}

impl Period {
    /// The period as seconds of time, with months at their average length.
    pub fn duration(&self) -> Quantity {
        let secs = Num::int(self.months).mul(&Num::int(MONTH_SECONDS)).and_then(|m| m.add(&Num::int(self.days * DAY_SECONDS))).unwrap_or_else(|_| Num::zero());
        Quantity::new(secs, Dims::base(crate::core::TIME))
    }
}
