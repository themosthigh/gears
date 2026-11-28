// DUMMY
//! Dates for the list and the reader, in the user's local time.

use chrono::{DateTime, Datelike, Local, NaiveDate, TimeZone, Timelike};

use crate::mail::calendar;

/// Days since 1970-01-01 of a calendar date, as `calendar::heading` wants.
fn days_of(d: NaiveDate) -> i64 {
    i64::from(d.num_days_from_ce()) - 719_163
}

/// (day number, "HH:MM") of a moment in its own time zone.
fn parts<Tz: TimeZone>(t: DateTime<Tz>) -> (i64, String) {
    (days_of(t.date_naive()), format!("{:02}:{:02}", t.hour(), t.minute()))
}

fn local(ts: i64) -> Option<DateTime<Local>> {
    Local.timestamp_opt(ts, 0).single()
}

/// List group heading and row time: ("Friday, May 22", "22:31").
pub fn list_parts(ts: Option<i64>) -> (String, String) {
    match ts.and_then(local) {
        Some(t) => {
            let (days, time) = parts(t);
            (calendar::heading(days), time)
        }
        None => (String::new(), String::new()),
    }
}

/// "Friday, May 22, 22:31".
pub fn full(ts: Option<i64>) -> String {
    let (day, time) = list_parts(ts);
    if day.is_empty() { String::new() } else { format!("{day}, {time}") }
}

/// Today's local date the way IMAP writes it in SEARCH (`28-Nov-2026`).
// NOTE: the server compares it with the internal date's calendar day, "disregarding
// time and timezone", so "today" can differ by a few hours near midnight.
pub fn imap_today() -> String {
    imap_date(Local::now().date_naive())
}

pub fn imap_date(d: NaiveDate) -> String {
    // `%b` is always English in chrono, which is what the protocol needs.
    format!("{}-{}-{}", d.day(), d.format("%b"), d.year())
}

#[cfg(test)]
mod tests {
    use chrono::FixedOffset;

    use super::*;

    #[test]
    fn splits_a_moment_in_its_own_zone() {
        let t = FixedOffset::east_opt(2 * 3600).unwrap().with_ymd_and_hms(2026, 11, 28, 23, 5, 0).unwrap();
        let (days, time) = parts(t);
        assert_eq!(calendar::heading(days), "Saturday, November 28");
        assert_eq!(time, "23:05");
    }

    #[test]
    fn writes_imap_dates() {
        assert_eq!(imap_date(NaiveDate::from_ymd_opt(2026, 11, 8).unwrap()), "8-Nov-2026");
        assert_eq!(imap_date(NaiveDate::from_ymd_opt(2026, 1, 31).unwrap()), "31-Jan-2026");
    }

    #[test]
    fn unknown_dates_are_empty() {
        assert_eq!(full(None), "");
    }
}
