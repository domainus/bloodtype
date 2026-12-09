//! The functions written into the core. A plugin can't redefine these names (a clash is a load
//! error), but it can build on them in its own `Function` names.

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{Signed, ToPrimitive, Zero};

use crate::eval::Ctx;
use crate::num::Num;
use crate::value::{Dims, Func, Moment, Period, Precision, Quantity, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Builtin {
    Sqrt,
    Cbrt,
    Abs,
    Floor,
    Ceil,
    Round,
    Ln,
    Log,
    Exp,
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Atan,
    Min,
    Max,
    Gcd,
    IsPrime,
    Len,
    Sum,
    Map,
    Filter,
    Reduce,
    Range,
    Sort,
    All,
    Any,
    Item,
    Upper,
    Lower,
    Slice,
    Text,
    Date,
    Weekday,
    Year,
    Month,
    Day,
    Period,
    At,
    Wall,
    Zone,
    Hex,
    Bin,
    Oct,
    Base,
    Fraction,
    Mixed,
    Sci,
    Timespan,
    Fail,
}

impl Builtin {
    pub const ALL: [Builtin; 51] = [
        Builtin::Sqrt, Builtin::Cbrt, Builtin::Abs, Builtin::Floor, Builtin::Ceil, Builtin::Round, Builtin::Ln, Builtin::Log, Builtin::Exp, Builtin::Sin, Builtin::Cos, Builtin::Tan,
        Builtin::Asin, Builtin::Acos, Builtin::Atan, Builtin::Min, Builtin::Max, Builtin::Gcd, Builtin::IsPrime, Builtin::Len, Builtin::Sum, Builtin::Map, Builtin::Filter, Builtin::Reduce, Builtin::Range,
        Builtin::Sort, Builtin::All, Builtin::Any, Builtin::Item, Builtin::Upper, Builtin::Lower, Builtin::Slice, Builtin::Text, Builtin::Date, Builtin::Weekday, Builtin::Year,
        Builtin::Month, Builtin::Day, Builtin::Period, Builtin::At, Builtin::Wall, Builtin::Zone, Builtin::Hex, Builtin::Bin, Builtin::Oct, Builtin::Base, Builtin::Fraction, Builtin::Mixed, Builtin::Sci,
        Builtin::Timespan, Builtin::Fail,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Builtin::Sqrt => "sqrt",
            Builtin::Cbrt => "cbrt",
            Builtin::Abs => "abs",
            Builtin::Floor => "floor",
            Builtin::Ceil => "ceil",
            Builtin::Round => "round",
            Builtin::Ln => "ln",
            Builtin::Log => "log",
            Builtin::Exp => "exp",
            Builtin::Sin => "sin",
            Builtin::Cos => "cos",
            Builtin::Tan => "tan",
            Builtin::Asin => "asin",
            Builtin::Acos => "acos",
            Builtin::Atan => "atan",
            Builtin::Min => "min_of",
            Builtin::Max => "max_of",
            Builtin::Gcd => "gcd",
            Builtin::IsPrime => "is_prime",
            Builtin::Len => "len",
            Builtin::Sum => "sum",
            Builtin::Map => "map",
            Builtin::Filter => "filter",
            Builtin::Reduce => "reduce",
            Builtin::Range => "range",
            Builtin::Sort => "sort",
            Builtin::All => "all",
            Builtin::Any => "any",
            Builtin::Item => "item",
            Builtin::Upper => "upper",
            Builtin::Lower => "lower",
            Builtin::Slice => "slice",
            Builtin::Text => "text",
            Builtin::Date => "date",
            Builtin::Weekday => "weekday",
            Builtin::Year => "year_of",
            Builtin::Month => "month_of",
            Builtin::Day => "day_of",
            Builtin::Period => "period",
            Builtin::At => "at",
            Builtin::Wall => "wall",
            Builtin::Zone => "zone",
            Builtin::Hex => "hex",
            Builtin::Bin => "bin",
            Builtin::Oct => "oct",
            Builtin::Base => "base",
            Builtin::Fraction => "fraction",
            Builtin::Mixed => "mixed",
            Builtin::Sci => "sci",
            Builtin::Timespan => "timespan",
            Builtin::Fail => "fail",
        }
    }
}

/// Names read from the caller's [`crate::Env`]: the clock, and the home zone it ticks in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clock {
    Now,
    Today,
    Tomorrow,
    Yesterday,
    /// The home time zone (`at(m, local_zone)` shows a moment at home).
    LocalZone,
}

impl Clock {
    pub const ALL: [Clock; 5] = [Clock::Now, Clock::Today, Clock::Tomorrow, Clock::Yesterday, Clock::LocalZone];

    pub fn name(self) -> &'static str {
        match self {
            Clock::Now => "now",
            Clock::Today => "today",
            Clock::Tomorrow => "tomorrow",
            Clock::Yesterday => "yesterday",
            Clock::LocalZone => "local_zone",
        }
    }
}

fn arity(b: Builtin, args: &[Value], ok: &[usize]) -> Result<(), String> {
    if ok.contains(&args.len()) {
        Ok(())
    } else {
        Err(format!("{} takes {} value(s), got {}", b.name(), ok.iter().map(usize::to_string).collect::<Vec<_>>().join(" or "), args.len()))
    }
}

fn float1(args: &[Value], name: &str, f: fn(f64) -> f64) -> Result<Value, String> {
    let x = args[0].as_number(name)?.to_f64();
    let y = f(x);
    if y.is_finite() { Ok(Value::num(Num::Approx(y))) } else { Err(format!("{name} of {x} is not a number")) }
}

/// The exact square or cube root of a rational, when there is one.
fn exact_root(r: &BigRational, k: u32) -> Option<BigRational> {
    if r.is_negative() && k.is_multiple_of(2) {
        return None;
    }
    let root = |i: &BigInt| -> Option<BigInt> {
        let c = i.abs().nth_root(k);
        (num_traits::pow(c.clone(), k as usize) == i.abs()).then(|| if i.is_negative() { -c } else { c })
    };
    Some(BigRational::new(root(r.numer())?, root(r.denom())?))
}

fn root(args: &[Value], k: u32, name: &str) -> Result<Value, String> {
    let Value::Quantity(q) = &args[0] else { return Err(format!("{name} wants a quantity")) };
    if q.dims.0.values().any(|e| e % k as i32 != 0) {
        return Err(format!("{name} of this unit has no whole unit"));
    }
    let dims = Dims(q.dims.0.iter().map(|(d, e)| (d.clone(), e / k as i32)).collect());
    let num = match q.num.rational().and_then(|r| exact_root(r, k)) {
        Some(r) => Num::Exact(r),
        None => {
            let x = q.num.to_f64();
            if x < 0.0 && k == 2 {
                return Err("sqrt of a negative number".into());
            }
            Num::Approx(if k == 2 { x.sqrt() } else { x.cbrt() })
        }
    };
    Ok(Value::Quantity(Quantity::new(num, dims)))
}

/// Miller-Rabin with the first 13 primes as witnesses: exact below 3.3e24, and wrong above
/// that only for numbers built to fool these witnesses. Microseconds where trial division by
/// `range` took seconds (or hit range's length cap) for 12-digit numbers.
fn is_prime(n: &BigInt) -> bool {
    const SMALL: [u32; 13] = [2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41];
    if *n < BigInt::from(2) {
        return false;
    }
    for p in SMALL {
        let p = BigInt::from(p);
        if *n == p {
            return true;
        }
        if (n % &p).is_zero() {
            return false;
        }
    }
    let one = BigInt::from(1);
    let less = n - &one;
    let twos = less.trailing_zeros().unwrap_or(0);
    let d = &less >> twos;
    'witness: for a in SMALL {
        let mut x = BigInt::from(a).modpow(&d, n);
        if x == one || x == less {
            continue;
        }
        for _ in 1..twos {
            x = x.modpow(&BigInt::from(2), n);
            if x == less {
                continue 'witness;
            }
        }
        return false;
    }
    true
}

/// A list given as one list value or as several values.
fn items(args: &[Value]) -> Vec<Value> {
    match args {
        [Value::List(xs)] => xs.clone(),
        _ => args.to_vec(),
    }
}

fn list<'v>(v: &'v Value, name: &str) -> Result<&'v Vec<Value>, String> {
    match v {
        Value::List(xs) => Ok(xs),
        v => Err(format!("{name} wants a list, got {}", v.kind())),
    }
}

fn text_of(v: &Value, name: &str) -> Result<String, String> {
    match v {
        Value::Text(t) => Ok(t.clone()),
        v => Err(format!("{name} wants text, got {}", v.kind())),
    }
}

fn whole(v: &Value, name: &str) -> Result<i64, String> {
    v.as_number(name)?.small_int().ok_or_else(|| format!("{name} wants a whole number"))
}

fn moment(v: &Value, name: &str) -> Result<jiff::Zoned, String> {
    match v {
        Value::Moment(m) => Ok(m.at.clone()),
        v => Err(format!("{name} wants a moment, got {}", v.kind())),
    }
}

fn integer_text(v: &Value, name: &str, radix: u32, prefix: &str) -> Result<Value, String> {
    let n = v.as_number(name)?.integer().ok_or_else(|| format!("{name} wants a whole number"))?;
    let digits = n.abs().to_str_radix(radix);
    let sign = if n.is_negative() { "-" } else { "" };
    Ok(Value::Text(format!("{sign}{prefix}{digits}")))
}

/// `1 3/4`: the whole part and the remaining fraction.
fn fraction_text(n: &Num, mixed: bool) -> Result<String, String> {
    let r = n.rational().ok_or("this number is not an exact fraction")?;
    if r.is_integer() {
        return Ok(r.to_integer().to_string());
    }
    if !mixed || r.abs() < BigRational::from_integer(1.into()) {
        return Ok(format!("{}/{}", r.numer(), r.denom()));
    }
    let whole = r.trunc();
    let rest = (r - &whole).abs();
    Ok(format!("{} {}/{}", whole.to_integer(), rest.numer(), rest.denom()))
}

/// `22 h 13 min 20 s`.
pub fn timespan(secs: &Num) -> String {
    let total = secs.round().integer().unwrap_or_default();
    let sign = if total.is_negative() { "-" } else { "" };
    let mut t = total.abs().to_u64().unwrap_or(u64::MAX);
    let mut parts = Vec::new();
    for (size, unit) in [(86_400, "d"), (3_600, "h"), (60, "min"), (1, "s")] {
        let k = t / size;
        t %= size;
        if k > 0 {
            parts.push(format!("{k} {unit}"));
        }
    }
    if parts.is_empty() { "0 s".into() } else { format!("{sign}{}", parts.join(" ")) }
}

pub fn call(ctx: &Ctx<'_>, b: Builtin, args: Vec<Value>) -> Result<Value, String> {
    use Builtin as B;
    let n = b.name();
    match b {
        B::Sqrt | B::Cbrt | B::Abs | B::Floor | B::Ceil | B::Ln | B::Exp | B::Sin | B::Cos | B::Tan | B::Asin | B::Acos | B::Atan | B::Upper | B::Lower | B::Text | B::Weekday | B::Year
        | B::Month | B::Day | B::Zone | B::Hex | B::Bin | B::Oct | B::Fraction | B::Mixed | B::Sci | B::Timespan | B::Len | B::Sort | B::IsPrime | B::Fail => arity(b, &args, &[1])?,
        B::Round | B::Log => arity(b, &args, &[1, 2])?,
        B::Base => arity(b, &args, &[1, 2])?,
        B::Range => arity(b, &args, &[1, 2])?,
        B::Map | B::Filter | B::All | B::Any | B::Item | B::Gcd | B::Period | B::At | B::Wall => arity(b, &args, &[2])?,
        B::Reduce | B::Date => arity(b, &args, &[3])?,
        B::Slice => arity(b, &args, &[2, 3])?,
        B::Min | B::Max | B::Sum => {}
    }
    match b {
        B::Sqrt => root(&args, 2, n),
        B::Cbrt => root(&args, 3, n),
        B::Abs => {
            let q = args[0].as_quantity(n)?;
            Ok(Value::Quantity(Quantity::new(q.num.abs(), q.dims)))
        }
        B::Floor | B::Ceil => {
            let q = args[0].as_quantity(n)?;
            let num = if b == B::Floor { q.num.floor() } else { q.num.ceil() };
            Ok(Value::Quantity(Quantity::new(num, q.dims)))
        }
        B::Round => {
            let q = args[0].as_quantity(n)?;
            match args.get(1) {
                None => Ok(Value::Quantity(Quantity::new(q.num.round(), q.dims))),
                Some(step) => {
                    let s = step.as_quantity(n)?;
                    if s.dims != q.dims {
                        return Err("round's step must have the same unit".into());
                    }
                    let k = q.num.div(&s.num)?.round();
                    Ok(Value::Quantity(Quantity::new(k.mul(&s.num)?, q.dims)))
                }
            }
        }
        B::Ln => float1(&args, n, f64::ln),
        B::Exp => float1(&args, n, f64::exp),
        B::Sin => float1(&args, n, f64::sin),
        B::Cos => float1(&args, n, f64::cos),
        B::Tan => float1(&args, n, f64::tan),
        B::Asin => float1(&args, n, f64::asin),
        B::Acos => float1(&args, n, f64::acos),
        B::Atan => float1(&args, n, f64::atan),
        B::Log => {
            let x = args[0].as_number(n)?.to_f64();
            let base = match args.get(1) {
                Some(v) => v.as_number(n)?.to_f64(),
                None => 10.0,
            };
            let y = x.ln() / base.ln();
            if y.is_finite() { Ok(Value::num(Num::float(y))) } else { Err("log of a number that has none".into()) }
        }
        B::Min | B::Max => {
            let xs = items(&args);
            let mut best: Option<Quantity> = None;
            for v in &xs {
                let q = v.as_quantity(n)?;
                if let Some(bq) = &best {
                    if bq.dims != q.dims {
                        return Err(format!("{n} needs one unit"));
                    }
                    let better = if b == B::Min { q.num.cmp(&bq.num).is_lt() } else { q.num.cmp(&bq.num).is_gt() };
                    if better {
                        best = Some(q);
                    }
                } else {
                    best = Some(q);
                }
            }
            best.map(Value::Quantity).ok_or_else(|| format!("{n} of nothing"))
        }
        B::Gcd => Ok(Value::num(args[0].as_number(n)?.gcd(&args[1].as_number(n)?)?)),
        B::IsPrime => {
            let x = args[0].as_number(n)?;
            Ok(Value::Bool(x.rational().filter(|r| r.is_integer()).is_some_and(|r| is_prime(r.numer()))))
        }
        // A Function's own error: `if n < 0 then fail("no factorial below 0") else …`.
        B::Fail => Err(text_of(&args[0], n)?),
        B::Len => match &args[0] {
            Value::List(xs) => Ok(Value::num(Num::int(xs.len() as i64))),
            Value::Text(t) => Ok(Value::num(Num::int(t.chars().count() as i64))),
            v => Err(format!("len wants a list or text, got {}", v.kind())),
        },
        B::Sum => {
            let mut total: Option<Quantity> = None;
            for v in items(&args) {
                let q = v.as_quantity(n)?;
                total = Some(match total {
                    None => q,
                    Some(t) if t.dims == q.dims => Quantity::new(t.num.add(&q.num)?, t.dims),
                    Some(_) => return Err("sum needs one unit".into()),
                });
            }
            Ok(Value::Quantity(total.unwrap_or_else(|| Quantity::number(Num::zero()))))
        }
        B::Map | B::Filter | B::All | B::Any => {
            let xs = list(&args[0], n)?.clone();
            let Value::Func(f) = &args[1] else { return Err(format!("{n} wants a function second")) };
            let mut out = Vec::new();
            for x in xs {
                let r = ctx.apply(f, vec![x.clone()])?;
                match b {
                    B::Map => out.push(r),
                    _ => {
                        let Value::Bool(keep) = r else { return Err(format!("{n}'s function must give true or false")) };
                        match b {
                            B::Filter if keep => out.push(x),
                            B::All if !keep => return Ok(Value::Bool(false)),
                            B::Any if keep => return Ok(Value::Bool(true)),
                            _ => {}
                        }
                    }
                }
            }
            Ok(match b {
                B::All => Value::Bool(true),
                B::Any => Value::Bool(false),
                _ => Value::List(out),
            })
        }
        B::Reduce => {
            let xs = list(&args[0], n)?.clone();
            let Value::Func(f) = &args[1] else { return Err("reduce wants a function second".into()) };
            let mut acc = args[2].clone();
            for x in xs {
                acc = ctx.apply(f, vec![acc, x])?;
            }
            Ok(acc)
        }
        B::Range => {
            let (a, z) = match args.as_slice() {
                [z] => (0, whole(z, n)?),
                [a, z] => (whole(a, n)?, whole(z, n)?),
                _ => return Err("range takes one or two numbers".into()),
            };
            if z - a > 100_000 {
                return Err("range is too long".into());
            }
            Ok(Value::List((a..z).map(|k| Value::num(Num::int(k))).collect()))
        }
        B::Sort => {
            let mut xs = list(&args[0], n)?.clone();
            let mut err = None;
            xs.sort_by(|a, b| match (a, b) {
                (Value::Quantity(x), Value::Quantity(y)) if x.dims == y.dims => x.num.cmp(&y.num),
                (Value::Text(x), Value::Text(y)) => x.cmp(y),
                _ => {
                    err = Some("sort needs numbers of one unit, or texts");
                    std::cmp::Ordering::Equal
                }
            });
            match err {
                Some(e) => Err(e.into()),
                None => Ok(Value::List(xs)),
            }
        }
        B::Item => {
            let xs = list(&args[0], n)?;
            let k = whole(&args[1], n)?;
            let i = if k < 0 { xs.len() as i64 + k } else { k };
            xs.get(i as usize).filter(|_| i >= 0).cloned().ok_or_else(|| format!("item {k} of a list of {}", xs.len()))
        }
        B::Upper => Ok(Value::Text(text_of(&args[0], n)?.to_uppercase())),
        B::Lower => Ok(Value::Text(text_of(&args[0], n)?.to_lowercase())),
        B::Slice => {
            let t: Vec<char> = text_of(&args[0], n)?.chars().collect();
            let a = whole(&args[1], n)?.clamp(0, t.len() as i64) as usize;
            let z = match args.get(2) {
                Some(v) => whole(v, n)?.clamp(a as i64, t.len() as i64) as usize,
                None => t.len(),
            };
            Ok(Value::Text(t[a..z].iter().collect()))
        }
        B::Text => Ok(Value::Text(crate::answer::show(ctx.grammar(), &args[0], None).text)),
        B::Date => {
            let (y, m, d) = (whole(&args[0], n)?, whole(&args[1], n)?, whole(&args[2], n)?);
            ctx.day(y, m, d).map(Value::Moment)
        }
        B::Weekday => Ok(Value::num(Num::int(moment(&args[0], n)?.weekday().to_monday_one_offset().into()))),
        B::Year => Ok(Value::num(Num::int(moment(&args[0], n)?.year().into()))),
        B::Month => Ok(Value::num(Num::int(moment(&args[0], n)?.month().into()))),
        B::Day => Ok(Value::num(Num::int(moment(&args[0], n)?.day().into()))),
        B::Period => Ok(Value::Period(Period { months: whole(&args[0], n)?, days: whole(&args[1], n)? })),
        B::At => {
            let Value::Moment(m) = &args[0] else { return Err("at wants a moment first".into()) };
            let Value::Zone(z) = &args[1] else { return Err("at wants a zone second".into()) };
            Ok(Value::Moment(Moment { at: m.at.with_time_zone(z.clone()), precision: Precision::Minute }))
        }
        B::Wall => {
            // The same wall-clock date and time, read in another zone (`5pm ldn`).
            let Value::Moment(m) = &args[0] else { return Err("wall wants a moment first".into()) };
            let Value::Zone(z) = &args[1] else { return Err("wall wants a zone second".into()) };
            let at = m.at.datetime().to_zoned(z.clone()).map_err(|e| e.to_string())?;
            Ok(Value::Moment(Moment { at, precision: m.precision }))
        }
        B::Zone => {
            let t = text_of(&args[0], n)?;
            ctx.zone(&t).map(Value::Zone)
        }
        B::Hex => integer_text(&args[0], n, 16, "0x"),
        B::Bin => integer_text(&args[0], n, 2, "0b"),
        B::Oct => integer_text(&args[0], n, 8, "0o"),
        B::Base => {
            let radix = whole(args.last().unwrap_or(&args[0]), n)?;
            if !(2..=36).contains(&radix) {
                return Err("base must be 2 to 36".into());
            }
            match args.as_slice() {
                [_] => Ok(Value::Func(Func::Base(radix as u32))),
                [x, _] => integer_text(x, n, radix as u32, ""),
                _ => Err("base takes one or two numbers".into()),
            }
        }
        B::Fraction => Ok(Value::Text(fraction_text(&args[0].as_number(n)?, false)?)),
        B::Mixed => Ok(Value::Text(fraction_text(&args[0].as_number(n)?, true)?)),
        B::Sci => Ok(Value::Text(args[0].as_number(n)?.scientific(10))),
        B::Timespan => {
            let q = args[0].as_quantity(n)?;
            if q.dims != Dims::base(crate::core::TIME) {
                return Err("timespan wants a time".into());
            }
            Ok(Value::Text(timespan(&q.num)))
        }
    }
}
