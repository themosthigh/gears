// DUMMY
//! Tiny date helpers for list group headings, so no date crate is needed.

use std::time::{SystemTime, UNIX_EPOCH};

const MONTHS: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September",
    "October", "November", "December",
];
const WEEKDAYS: [&str; 7] =
    ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

/// Whole days since 1970-01-01 (UTC).
// NOTE: UTC, not local time; good enough for sample data.
pub fn today() -> i64 {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    (secs / 86_400) as i64
}

/// "Friday, May 22" for a day count since the epoch.
pub fn heading(days: i64) -> String {
    // Civil-from-days (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };

    // 1970-01-01 was a Thursday (index 4, Sunday = 0).
    let weekday = (days + 4).rem_euclid(7) as usize;
    let _ = era; // the year is not shown in headings
    format!("{}, {} {}", WEEKDAYS[weekday], MONTHS[(month - 1) as usize], day)
}

/// "Saturday, November 28, 22:31" for this moment (UTC), what a message just sent shows.
pub fn now_label() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs();
    format!("{}, {:02}:{:02}", heading(today()), secs % 86_400 / 3600, secs % 3600 / 60)
}

#[cfg(test)]
mod tests {
    use super::heading;

    #[test]
    fn formats_known_days() {
        assert_eq!(heading(0), "Thursday, January 1");
        assert_eq!(heading(20_785), "Saturday, November 28");
        assert_eq!(heading(20_785 - 7), "Saturday, November 21");
    }
}
