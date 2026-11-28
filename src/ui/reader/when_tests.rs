use chrono::{Duration, NaiveDate, NaiveDateTime};
use fake::Fake;

use super::*;

const LONG: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

fn generate_sample_now() -> NaiveDateTime {
    let (month, day, hour): (u32, u32, u32) = ((1..13).fake(), (1..29).fake(), (0..24).fake());
    NaiveDate::from_ymd_opt(2026, month, day).unwrap().and_hms_opt(hour, (0..60).fake(), 0).unwrap()
}

/// The display string the mail layer writes for `at`.
fn generate_sample_display(at: NaiveDateTime) -> String {
    format!("{}, {} {}, {}", at.format("%A"), LONG[at.month0() as usize], at.day(), at.format("%H:%M"))
}

#[test]
fn the_compact_form_is_month_day_and_twelve_hour_time() {
    let now = NaiveDate::from_ymd_opt(2026, 11, 29).unwrap().and_hms_opt(8, 0, 0).unwrap();
    assert_eq!(label("Saturday, November 28, 21:13", now, false), "Nov 28, 9:13 PM");
    assert_eq!(label("Saturday, November 28, 00:05", now, false), "Nov 28, 12:05 AM");
    assert_eq!(label("Saturday, November 28, 12:30", now, false), "Nov 28, 12:30 PM");
}

#[test]
fn any_generated_moment_round_trips_to_its_own_fields() {
    for _ in 0..200 {
        let (now, back): (NaiveDateTime, i64) = (generate_sample_now(), (1..60 * 24 * 20).fake());
        let at = now - Duration::minutes(back);
        let text = label(&generate_sample_display(at), now, false);

        let (_, hour) = at.hour12();
        assert!(text.starts_with(&format!("{} {}", MONTHS[at.month0() as usize], at.day())), "{text}");
        assert!(text.contains(&format!("{hour}:{:02}", at.minute())), "{text}");
        assert_eq!(text.contains(&at.year().to_string()), at.year() != now.year(), "{text}");
    }
}

#[test]
fn the_relative_hint_shows_only_while_open() {
    let now = NaiveDate::from_ymd_opt(2026, 11, 29).unwrap().and_hms_opt(1, 15, 0).unwrap();
    let shown = "Saturday, November 28, 21:13";

    assert_eq!(label(shown, now, true), "Nov 28, 9:13 PM (4 hours ago)");
    assert!(!label(shown, now, false).contains("ago"));
}

#[test]
fn relative_units_grow_and_agree_with_the_distance() {
    let now = generate_sample_now();
    let at = |d: Duration| relative(now - d, now);

    assert_eq!(at(Duration::seconds(10)).as_deref(), Some("just now"));
    assert_eq!(at(Duration::minutes(1)).as_deref(), Some("1 minute ago"));
    assert_eq!(at(Duration::minutes(59)).as_deref(), Some("59 minutes ago"));
    assert_eq!(at(Duration::hours(1)).as_deref(), Some("1 hour ago"));
    assert_eq!(at(Duration::hours(23)).as_deref(), Some("23 hours ago"));
    assert_eq!(at(Duration::days(2)).as_deref(), Some("2 days ago"));
    assert_eq!(at(Duration::days(40)), None);
    assert_eq!(at(-Duration::hours(2)), None);
}

#[test]
fn a_date_that_would_be_in_the_future_belongs_to_last_year() {
    let now = NaiveDate::from_ymd_opt(2026, 1, 3).unwrap().and_hms_opt(9, 0, 0).unwrap();
    assert_eq!(label("Tuesday, December 30, 10:00", now, false), "Dec 30, 2025, 10:00 AM");
}

#[test]
fn text_that_is_not_a_display_date_is_shown_as_written() {
    let now = generate_sample_now();
    for odd in ["", "yesterday", "Mon, 3 Jan 2030, 10:15", "Friday, Smarch 40, 99:99", "Friday, é, 10:00", "a, b, c, d"] {
        assert_eq!(label(odd, now, true), odd);
    }
}
