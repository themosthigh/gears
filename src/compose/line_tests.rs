use super::*;
use fake::Fake;
use fake::faker::internet::en::SafeEmail;

fn generate_sample_emails(count: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    while out.len() < count {
        let e: String = SafeEmail().fake();
        if !out.contains(&e) {
            out.push(e);
        }
    }
    out
}

#[test]
fn the_line_round_trips_to_and_cc() {
    let e = generate_sample_emails(3);
    let line = show(&e[..2], &e[2..]);
    assert_eq!(parse(&line, &e[2..]), Ok((e[..2].to_vec(), e[2..].to_vec())));
}

#[test]
fn names_are_dropped_and_duplicates_collapse() {
    let e = generate_sample_emails(2);
    let line = format!("Ana <{}>, {}, {}", e[0], e[0].to_uppercase(), e[1]);
    assert_eq!(parse(&line, &[]).unwrap().0.len(), 2);
}

#[test]
fn invalid_or_empty_lines_are_refused() {
    let e = generate_sample_emails(1);
    assert_eq!(parse("  ,; ", &[]), Err(LineError::Empty));
    assert_eq!(parse(&format!("{}, not-an-address", e[0]), &[]), Err(LineError::Invalid("not-an-address".into())));
    assert!(matches!(parse("a@b", &[]), Err(LineError::Invalid(_))));
}

#[test]
fn someone_always_stays_in_to() {
    let e = generate_sample_emails(1);
    assert_eq!(parse(&e[0], &e), Ok((e.clone(), vec![])));
}
