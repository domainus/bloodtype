//! Numbers: exact fractions for `+ - * /`, powers with whole exponents and unit factors, so
//! `0.1 + 0.2` is exactly `0.3` and `1 / 3 * 3` is `1` (Ryan, Dec 9). Anything that leaves the
//! rationals (`sqrt(2)`, trig, logs, a fractional power) becomes a 64-bit float, and stays one.

use std::cmp::Ordering;

use num_bigint::BigInt;
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{Signed, ToPrimitive, Zero};

/// A number, exact or approximate.
#[derive(Clone, Debug)]
pub enum Num {
    Exact(BigRational),
    Approx(f64),
}

/// The largest whole exponent computed exactly; a bigger one goes through floats.
const EXACT_POW_LIMIT: u32 = 4096;

impl Num {
    pub fn int(i: i64) -> Num {
        Num::Exact(BigRational::from_integer(BigInt::from(i)))
    }

    pub fn ratio(n: i64, d: i64) -> Num {
        Num::Exact(BigRational::new(BigInt::from(n), BigInt::from(d)))
    }

    pub fn zero() -> Num {
        Num::int(0)
    }

    pub fn one() -> Num {
        Num::int(1)
    }

    /// A float, kept exact when it is a whole number.
    pub fn float(f: f64) -> Num {
        if f.is_finite() && f.fract() == 0.0 && f.abs() < 9.0e15 {
            Num::int(f as i64)
        } else {
            Num::Approx(f)
        }
    }

    /// Reads a decimal literal: `12`, `1.5`, `.5`, `1_000`, `1e3`, `2.5e-3`.
    pub fn parse_decimal(text: &str) -> Option<Num> {
        let s: String = text.chars().filter(|c| *c != '_').collect();
        let (mantissa, exp) = match s.find(['e', 'E']) {
            Some(i) => (&s[..i], s[i + 1..].parse::<i32>().ok()?),
            None => (s.as_str(), 0),
        };
        let (whole, frac) = mantissa.split_once('.').unwrap_or((mantissa, ""));
        if whole.is_empty() && frac.is_empty() {
            return None;
        }
        if !whole.chars().chain(frac.chars()).all(|c| c.is_ascii_digit()) || exp.unsigned_abs() > 400 {
            return None;
        }
        let digits: BigInt = format!("{whole}{frac}").parse().ok()?;
        let scale = exp - frac.len() as i32;
        let ten = BigInt::from(10);
        let value = if scale >= 0 {
            BigRational::from_integer(digits * num_traits::pow(ten, scale as usize))
        } else {
            BigRational::new(digits, num_traits::pow(ten, scale.unsigned_abs() as usize))
        };
        Some(Num::Exact(value))
    }

    /// Reads a whole number in `radix` (for `0x`, `0b` and `0o` literals).
    pub fn parse_radix(digits: &str, radix: u32) -> Option<Num> {
        let d: String = digits.chars().filter(|c| *c != '_').collect();
        BigInt::parse_bytes(d.as_bytes(), radix).map(|i| Num::Exact(BigRational::from_integer(i)))
    }

    pub fn to_f64(&self) -> f64 {
        match self {
            Num::Exact(r) => r.to_f64().unwrap_or(f64::NAN),
            Num::Approx(f) => *f,
        }
    }

    pub fn is_exact(&self) -> bool {
        matches!(self, Num::Exact(_))
    }

    pub fn is_zero(&self) -> bool {
        match self {
            Num::Exact(r) => r.is_zero(),
            Num::Approx(f) => *f == 0.0,
        }
    }

    pub fn is_negative(&self) -> bool {
        match self {
            Num::Exact(r) => r.is_negative(),
            Num::Approx(f) => *f < 0.0,
        }
    }

    /// The number as a whole number, when it is one.
    pub fn integer(&self) -> Option<BigInt> {
        match self {
            Num::Exact(r) if r.is_integer() => Some(r.to_integer()),
            Num::Approx(f) if f.fract() == 0.0 && f.is_finite() => BigInt::from_f64_exact(*f),
            _ => None,
        }
    }

    /// The number as an `i64`, when it is a whole number that fits.
    pub fn small_int(&self) -> Option<i64> {
        self.integer().and_then(|i| i.to_i64())
    }

    pub fn rational(&self) -> Option<&BigRational> {
        match self {
            Num::Exact(r) => Some(r),
            Num::Approx(_) => None,
        }
    }

    fn approx(f: f64) -> Result<Num, String> {
        if f.is_finite() { Ok(Num::Approx(f)) } else { Err("the result is not a finite number".into()) }
    }

    pub fn add(&self, o: &Num) -> Result<Num, String> {
        match (self, o) {
            (Num::Exact(a), Num::Exact(b)) => Ok(Num::Exact(a + b)),
            _ => Num::approx(self.to_f64() + o.to_f64()),
        }
    }

    pub fn sub(&self, o: &Num) -> Result<Num, String> {
        self.add(&o.neg())
    }

    pub fn mul(&self, o: &Num) -> Result<Num, String> {
        match (self, o) {
            (Num::Exact(a), Num::Exact(b)) => Ok(Num::Exact(a * b)),
            _ => Num::approx(self.to_f64() * o.to_f64()),
        }
    }

    pub fn div(&self, o: &Num) -> Result<Num, String> {
        if o.is_zero() {
            return Err("divide by zero".into());
        }
        match (self, o) {
            (Num::Exact(a), Num::Exact(b)) => Ok(Num::Exact(a / b)),
            _ => Num::approx(self.to_f64() / o.to_f64()),
        }
    }

    /// The remainder with the sign of the divisor (`-1 mod 3` is `2`).
    pub fn rem(&self, o: &Num) -> Result<Num, String> {
        if o.is_zero() {
            return Err("mod by zero".into());
        }
        match (self, o) {
            (Num::Exact(a), Num::Exact(b)) => {
                let q = (a / b).floor();
                Ok(Num::Exact(a - b * q))
            }
            _ => {
                let (a, b) = (self.to_f64(), o.to_f64());
                Num::approx(a - b * (a / b).floor())
            }
        }
    }

    pub fn neg(&self) -> Num {
        match self {
            Num::Exact(r) => Num::Exact(-r),
            Num::Approx(f) => Num::Approx(-f),
        }
    }

    pub fn abs(&self) -> Num {
        if self.is_negative() { self.neg() } else { self.clone() }
    }

    /// `self ^ e`: exact for a whole exponent up to [`EXACT_POW_LIMIT`], else a float.
    pub fn pow(&self, e: &Num) -> Result<Num, String> {
        if let (Num::Exact(base), Some(k)) = (self, e.small_int())
            && k.unsigned_abs() <= u64::from(EXACT_POW_LIMIT)
        {
            if base.is_zero() && k < 0 {
                return Err("divide by zero".into());
            }
            let p = num_traits::pow(base.clone(), k.unsigned_abs() as usize);
            return Ok(Num::Exact(if k < 0 { p.recip() } else { p }));
        }
        let (b, x) = (self.to_f64(), e.to_f64());
        if b < 0.0 && x.fract() != 0.0 {
            return Err("a negative number has no real fractional power".into());
        }
        Num::approx(b.powf(x))
    }

    /// The nearest whole number, halves away from zero.
    pub fn round(&self) -> Num {
        match self {
            Num::Exact(r) => Num::Exact(r.round()),
            Num::Approx(f) => Num::float(f.round()),
        }
    }

    pub fn floor(&self) -> Num {
        match self {
            Num::Exact(r) => Num::Exact(r.floor()),
            Num::Approx(f) => Num::float(f.floor()),
        }
    }

    pub fn ceil(&self) -> Num {
        match self {
            Num::Exact(r) => Num::Exact(r.ceil()),
            Num::Approx(f) => Num::float(f.ceil()),
        }
    }

    pub fn cmp(&self, o: &Num) -> Ordering {
        match (self, o) {
            (Num::Exact(a), Num::Exact(b)) => a.cmp(b),
            _ => self.to_f64().partial_cmp(&o.to_f64()).unwrap_or(Ordering::Equal),
        }
    }

    pub fn gcd(&self, o: &Num) -> Result<Num, String> {
        match (self.integer(), o.integer()) {
            (Some(a), Some(b)) => Ok(Num::Exact(BigRational::from_integer(a.gcd(&b)))),
            _ => Err("gcd takes whole numbers".into()),
        }
    }

    /// The number written in decimal with at most `places` decimals (rounded half away from
    /// zero), trailing zeros dropped, and commas between thousands when `group` is set.
    pub fn fixed(&self, places: u32, group: bool) -> String {
        let r = match self {
            Num::Exact(r) => r.clone(),
            Num::Approx(f) => match BigRational::from_float(*f) {
                Some(r) => r,
                None => return f.to_string(),
            },
        };
        let scale = num_traits::pow(BigInt::from(10), places as usize);
        let scaled = (r.abs() * BigRational::from_integer(scale.clone())).round().to_integer();
        let (whole, frac) = scaled.div_rem(&scale);
        let mut frac_s = format!("{:0>width$}", frac.to_string(), width = places as usize);
        while frac_s.ends_with('0') {
            frac_s.pop();
        }
        let whole_s = whole.to_string();
        let whole_s = if group { group_thousands(&whole_s) } else { whole_s };
        let negative = r.is_negative() && !(whole.is_zero() && frac_s.is_empty());
        let sign = if negative { "-" } else { "" };
        if frac_s.is_empty() { format!("{sign}{whole_s}") } else { format!("{sign}{whole_s}.{frac_s}") }
    }

    /// Scientific notation with up to `digits` significant digits: `1.234567e6`.
    pub fn scientific(&self, digits: usize) -> String {
        let f = self.to_f64();
        if f == 0.0 {
            return "0".into();
        }
        let s = format!("{:.*e}", digits.saturating_sub(1), f);
        let (m, e) = s.split_once('e').unwrap_or((&s, "0"));
        let m = if m.contains('.') { m.trim_end_matches('0').trim_end_matches('.') } else { m };
        format!("{m}e{e}")
    }
}

fn group_thousands(digits: &str) -> String {
    let n = digits.len();
    let mut out = String::with_capacity(n + n / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (n - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

trait FromF64Exact: Sized {
    fn from_f64_exact(f: f64) -> Option<Self>;
}

impl FromF64Exact for BigInt {
    fn from_f64_exact(f: f64) -> Option<Self> {
        num_traits::FromPrimitive::from_f64(f)
    }
}

impl PartialEq for Num {
    fn eq(&self, o: &Num) -> bool {
        self.cmp(o) == Ordering::Equal
    }
}

impl From<BigInt> for Num {
    fn from(i: BigInt) -> Num {
        Num::Exact(BigRational::from_integer(i))
    }
}
