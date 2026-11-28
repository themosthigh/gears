// DUMMY
use super::*;

fn uids() -> Vec<u32> {
    vec![90, 80, 70, 60, 50, 40, 30]
}

#[test]
fn the_first_page_starts_at_the_newest() {
    let (page, next) = slice(&uids(), None, 3).unwrap();
    assert_eq!(page, [90, 80, 70]);
    assert_eq!(next.as_deref(), Some("70"));
}

#[test]
fn the_cursor_continues_after_the_last_uid() {
    let (page, next) = slice(&uids(), Some("70"), 3).unwrap();
    assert_eq!(page, [60, 50, 40]);
    assert_eq!(next.as_deref(), Some("40"));

    let (page, next) = slice(&uids(), Some("40"), 3).unwrap();
    assert_eq!(page, [30]);
    assert_eq!(next, None);
}

#[test]
fn an_exact_fit_ends_without_an_empty_page() {
    let (page, next) = slice(&uids(), Some("60"), 3).unwrap();
    assert_eq!(page, [50, 40, 30]);
    assert_eq!(next, None);
}

#[test]
fn a_cursor_for_a_uid_that_vanished_still_works() {
    // 65 is not in the list (deleted meanwhile): continue with what is older.
    let (page, _) = slice(&uids(), Some("65"), 2).unwrap();
    assert_eq!(page, [60, 50]);
}

#[test]
fn walking_the_cursors_visits_every_uid_once() {
    let all: Vec<u32> = (1..=95).rev().collect();
    let (mut seen, mut cursor) = (Vec::new(), None);
    loop {
        let (page, next) = slice(&all, cursor.as_deref(), 30).unwrap();
        seen.extend(page);
        if next.is_none() {
            break;
        }
        cursor = next;
    }
    assert_eq!(seen, all);
}

#[test]
fn empty_lists_and_bad_cursors() {
    assert_eq!(slice(&[], None, 30).unwrap(), (vec![], None));
    assert!(slice(&uids(), Some("abc"), 3).is_err());
}
