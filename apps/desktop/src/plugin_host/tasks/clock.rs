//! Wall-clock times for background tasks: when an `at` trigger next comes round, and how a run's
//! time reads in Settings. Times are ms since the epoch, in the user's time zone where it matters.

use jiff::tz::TimeZone;
use jiff::{Span, Timestamp, Zoned};
use rycast_plugin_runtime::Days;

/// The first of `times` (minutes after midnight) on one of `days` strictly after `after`.
pub fn next_at(times: &[u16], days: Days, after: u64) -> Option<u64> {
    let tz = TimeZone::system();
    let start = Timestamp::from_millisecond(after as i64).ok()?.to_zoned(tz.clone()).date();
    for d in 0..8i64 {
        let date = start.checked_add(Span::new().days(d)).ok()?;
        if !days.has(date.weekday().to_monday_zero_offset() as u8) {
            continue;
        }
        for &m in times {
            // A time a clock change skips (02:30 the night clocks go forward) runs just after it.
            let at = date.at((m / 60) as i8, (m % 60) as i8, 0, 0).to_zoned(tz.clone()).ok()?.timestamp().as_millisecond();
            if at > after as i64 {
                return Some(at as u64);
            }
        }
    }
    None
}

/// `14:05`, `tomorrow 09:00`, `yesterday 18:30`, `Dec 16 09:00`, as Settings shows a run.
pub fn describe(at: u64, now: u64) -> String {
    let tz = TimeZone::system();
    let zoned = |ms: u64| Timestamp::from_millisecond(ms as i64).ok().map(|t| t.to_zoned(tz.clone()));
    let (Some(at), Some(now)) = (zoned(at), zoned(now)) else { return String::new() };
    let time = at.strftime("%H:%M").to_string();
    let days = day_number(&at) - day_number(&now);
    match days {
        0 => time,
        1 => format!("tomorrow {time}"),
        -1 => format!("yesterday {time}"),
        _ => format!("{} {time}", at.strftime("%b %-d")),
    }
}

fn day_number(z: &Zoned) -> i64 {
    z.date().since(jiff::civil::date(2000, 1, 1)).map_or(0, |s| s.get_days() as i64)
}
