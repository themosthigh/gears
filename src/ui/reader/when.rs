//! Gmail-like dates for the message header: "Nov 28, 9:13 PM", with
//! "(4 hours ago)" added while the message is open. Pure, `now` is a parameter.

use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime, Timelike};

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// Reads the display date the mail layer writes, "Friday, May 22, 22:31"
/// (full or short month name). The year is not in it: it is the latest one
/// that does not put the moment more than a day in the future.
// NOTE: the display string is all a `ThreadMessage` carries; a real timestamp
// would make this exact. TODO: carry the timestamp through `ThreadMessage`.
fn parse(display: &str, now: NaiveDateTime) -> Option<NaiveDateTime> {
    let mut parts = display.split(", ");
    let (_weekday, day, time) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() {
        return None;
    }

    let (month, day) = day.split_once(' ')?;
    let month = MONTHS.iter().position(|m| month.len() >= 3 && month.is_char_boundary(3) && m.eq_ignore_ascii_case(&month[..3]))? as u32 + 1;
    let day: u32 = day.trim().parse().ok()?;
    let time = NaiveTime::parse_from_str(time.trim(), "%H:%M").ok()?;

    // Feb 29 exists only in some years, so a miss tries the year before.
    (0..2)
        .filter_map(|back| NaiveDate::from_ymd_opt(now.year() - back, month, day).map(|d| d.and_time(time)))
        .find(|t| *t <= now + Duration::days(1))
}

/// "Nov 28, 9:13 PM"; with the year when it is not this year's.
fn compact(at: NaiveDateTime, now: NaiveDateTime) -> String {
    let (pm, hour) = at.hour12();
    let mut out = format!("{} {}", MONTHS[at.month0() as usize], at.day());
    if at.year() != now.year() {
        out.push_str(&format!(", {}", at.year()));
    }

    format!("{out}, {hour}:{:02} {}", at.minute(), if pm { "PM" } else { "AM" })
}

fn plural(n: i64, unit: &str) -> String {
    format!("{n} {unit}{} ago", if n == 1 { "" } else { "s" })
}

/// "4 hours ago"; nothing for a moment in the future or a month back.
fn relative(at: NaiveDateTime, now: NaiveDateTime) -> Option<String> {
    let d = now - at;
    match d.num_minutes() {
        m if m < 0 => None,
        0 => Some("just now".into()),
        m if m < 60 => Some(plural(m, "minute")),
        m if m < 60 * 24 => Some(plural(m / 60, "hour")),
        m if m < 60 * 24 * 30 => Some(plural(m / (60 * 24), "day")),
        _ => None,
    }
}

/// The date label of a header. A date that cannot be read is shown as written.
pub fn label(display: &str, now: NaiveDateTime, open: bool) -> String {
    let Some(at) = parse(display, now) else { return display.to_string() };

    match relative(at, now).filter(|_| open) {
        Some(rel) => format!("{} ({rel})", compact(at, now)),
        None => compact(at, now),
    }
}

#[cfg(test)]
#[path = "when_tests.rs"]
mod tests;
