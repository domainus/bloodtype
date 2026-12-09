//! The core's own names: SI and data units, time, calendar periods, temperature, `%`, the
//! built-in functions and clocks, and a name for every IANA time zone city. Everything else
//! (imperial units, currency, percent phrases, finance, dates phrases) is a built-in plugin.

use crate::builtins::{Builtin, Clock};
use crate::grammar::{Entry, Grammar};
use crate::spec::{Def, NameSpec, Prefixes, SetSpec};

/// The time dimension: `s` is its base unit, and moments move by it.
pub const TIME: &str = "time";

fn base(name: &str, dimension: &str, prefixes: Prefixes, aliases: &[&str]) -> NameSpec {
    NameSpec { name: name.into(), aliases: aliases.iter().map(|a| (*a).into()).collect(), def: Def::BaseUnit { dimension: dimension.into(), prefixes, decimals: None } }
}

fn unit(name: &str, value: &str, prefixes: Prefixes, aliases: &[&str]) -> NameSpec {
    NameSpec { name: name.into(), aliases: aliases.iter().map(|a| (*a).into()).collect(), def: Def::Unit { value: value.into(), prefixes, zero: None, decimals: None } }
}

fn offset(name: &str, value: &str, zero: &str, aliases: &[&str]) -> NameSpec {
    NameSpec { name: name.into(), aliases: aliases.iter().map(|a| (*a).into()).collect(), def: Def::Unit { value: value.into(), prefixes: Prefixes::None, zero: Some(zero.into()), decimals: None } }
}

fn value(name: &str, value: &str) -> NameSpec {
    NameSpec { name: name.into(), aliases: Vec::new(), def: Def::Value { value: value.into() } }
}

fn spec() -> SetSpec {
    use Prefixes::{Binary, None as No, Si};
    let names = vec![
        base("m", "length", Si, &["meter", "meters", "metre", "metres"]),
        base("g", "mass", Si, &["gram", "grams"]),
        base("s", TIME, Si, &["sec", "secs", "second", "seconds"]),
        base("A", "current", Si, &["amp", "amps", "ampere"]),
        base("K", "temperature", Si, &["kelvin"]),
        base("mol", "amount", Si, &[]),
        base("cd", "luminosity", No, &["candela"]),
        base("B", "data", Binary, &["byte", "bytes"]),
        unit("bit", "B / 8", Binary, &["bits"]),
        unit("min", "60 s", No, &["mins", "minute", "minutes"]),
        unit("h", "60 min", No, &["hr", "hrs", "hour", "hours"]),
        unit("day", "period(0, 1)", No, &["days", "d"]),
        unit("week", "period(0, 7)", No, &["weeks", "wk", "wks"]),
        unit("month", "period(1, 0)", No, &["months", "mo"]),
        unit("year", "period(12, 0)", No, &["years", "yr", "yrs"]),
        unit("l", "dm^3", Si, &["L", "liter", "liters", "litre", "litres"]),
        unit("N", "kg m / s^2", Si, &["newton", "newtons"]),
        unit("J", "N m", Si, &["joule", "joules"]),
        unit("W", "J / s", Si, &["watt", "watts"]),
        unit("Pa", "N / m^2", Si, &["pascal"]),
        unit("Hz", "1 / s", Si, &["hertz"]),
        unit("V", "W / A", Si, &["volt", "volts"]),
        unit("%", "1 / 100", No, &[]),
        unit("rad", "1", No, &["radian", "radians"]),
        unit("deg", "pi / 180", No, &["degree", "degrees"]),
        offset("°C", "K", "273.15 K", &["degC", "celsius"]),
        offset("°F", "5 K / 9", "459.67 K * 5 / 9", &["degF", "fahrenheit"]),
        value("pi", "acos(-1)"),
        value("e", "exp(1)"),
    ];
    SetSpec { id: "core".into(), as_of: None, names, phrases: Vec::new() }
}

/// Puts the core's names into an empty grammar.
pub fn install(g: &mut Grammar) {
    let set = g.new_set("core", "builtins", None);
    let mut errors: Vec<String> = Vec::new();
    for b in Builtin::ALL {
        errors.extend(g.insert(b.name(), set, Entry::Builtin(b)).err());
    }
    for c in Clock::ALL {
        errors.extend(g.insert(c.name(), set, Entry::Clock(c)).err());
    }
    errors.extend(g.try_add("core", &spec()).err().into_iter().flatten());
    for e in errors {
        eprintln!("rycast-calc: core: {e}");
    }
    let zones = g.new_set("core", "zones", None);
    for id in jiff::tz::db().available() {
        let id = id.as_str();
        let Some((area, city)) = id.rsplit_once('/') else { continue };
        if area.starts_with("Etc") || area.starts_with("SystemV") {
            continue;
        }
        g.insert_made(city, zones, Entry::Zone(id.into()));
    }
    g.insert_made("UTC", zones, Entry::Zone("UTC".into()));
}
