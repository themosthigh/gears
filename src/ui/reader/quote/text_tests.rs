use super::marks::*;
use super::samples::*;
use super::text::{Seg, segments};

#[test]
fn a_quote_with_its_attribution_folds_below_the_text() {
    let (mine, old) = (generate_sample_words(), generate_sample_words());
    let body = format!("{mine}\n\n{}", generate_sample_text_quote(&[&old, ""]));
    let segs = segments(&body);

    assert_eq!(segs.len(), 2);
    assert_eq!(segs[0], Seg::Text(mine));
    assert!(matches!(&segs[1], Seg::Folded(t) if t.contains("wrote:") && t.contains(&old) && !t.contains("\n>") && !t.starts_with('>')));
}

#[test]
fn bottom_posting_keeps_the_answer_visible() {
    let (mine, old) = (generate_sample_words(), generate_sample_words());
    let body = format!("{}\n\n{mine}", generate_sample_text_quote(&[&old]));
    let segs = segments(&body);

    assert!(matches!(&segs[0], Seg::Folded(t) if t.contains(&old)));
    assert_eq!(segs[1], Seg::Text(mine));
}

#[test]
fn inline_answers_between_quotes_are_not_folded() {
    let (q1, q2, a1, a2) = (generate_sample_words(), generate_sample_words(), generate_sample_words(), generate_sample_words());
    let body = format!("{}\n{a1}\n> {q2}\n{a2}", generate_sample_text_quote(&[&q1]));
    let segs = segments(&body);

    assert!(segs.iter().all(|s| !matches!(s, Seg::Folded(_))), "{segs:?}");
    assert!(segs.contains(&Seg::Text(a1)) && segs.contains(&Seg::Text(a2)));
}

#[test]
fn a_body_that_is_all_quote_stays_open() {
    let old = generate_sample_words();
    let segs = segments(&format!("> {old}\n> more"));
    assert!(matches!(&segs[..], [Seg::Quote(t)] if t.starts_with(&old)));
}

#[test]
fn an_attribution_wrapped_over_two_lines_is_taken() {
    let (mine, old) = (generate_sample_words(), generate_sample_words());
    let body = format!("{mine}\n\nOn Mon, Nov 3, 2025 at 10:15 AM Some Long Name\n<a@b.co> wrote:\n> {old}");
    let segs = segments(&body);

    assert_eq!(segs[0], Seg::Text(mine));
    assert!(matches!(&segs[1], Seg::Folded(t) if t.starts_with("On Mon")));
}

#[test]
fn blank_lines_inside_a_quote_do_not_split_it() {
    let (mine, a, b) = (generate_sample_words(), generate_sample_words(), generate_sample_words());
    let segs = segments(&format!("{mine}\n\n> {a}\n\n> {b}"));
    assert_eq!(segs.len(), 2);
    assert!(matches!(&segs[1], Seg::Folded(t) if t.contains(&a) && t.contains(&b)));
}

#[test]
fn forwarded_and_original_message_headers_fold_to_the_end() {
    let (note, old) = (generate_sample_words(), generate_sample_words());
    for marker in ["---------- Forwarded message ---------", "-----Original Message-----", "Begin forwarded message:"] {
        let segs = segments(&format!("{note}\n\n{marker}\nFrom: x\n\n{old}"));
        assert!(matches!(&segs[..], [Seg::Text(_), Seg::Folded(t)] if t.contains(&old)), "{marker}: {segs:?}");
    }
}

#[test]
fn a_signature_above_the_quote_stays_visible() {
    let (mine, sig, old) = (generate_sample_words(), generate_sample_words(), generate_sample_words());
    let segs = segments(&format!("{mine}\n-- \n{sig}\n\n{}", generate_sample_text_quote(&[&old])));

    assert!(matches!(&segs[0], Seg::Text(t) if t.contains(&sig)));
}

#[test]
fn plain_text_without_quotes_is_one_segment() {
    let text = generate_sample_words();
    assert_eq!(segments(&text), vec![Seg::Text(text)]);
    assert!(segments("").is_empty());
}

#[test]
fn attributions_in_several_languages_are_recognised() {
    for line in [
        "On Mon, Nov 3, 2025 at 10:15 AM Ana <a@x.io> wrote:",
        "Le 3 nov. 2025 à 10:15, Ana <a@x.io> a écrit :",
        "Am 03.11.2025 um 10:15 schrieb Ana <a@x.io>:",
        "El lun, 3 nov 2025 a las 10:15, Ana <a@x.io> escribió:",
    ] {
        assert!(is_attribution(line), "{line}");
    }
    assert!(is_attribution("Am 03.11.2025 um 10:15 Uhr schrieb Ana:"));
    assert!(!is_attribution("On second thought, she wrote a book"));
    assert!(!is_attribution(&format!("On {} wrote:", "x".repeat(400))));
}

#[test]
fn only_dashed_headers_are_forward_markers() {
    assert!(is_forward_marker("---------- Forwarded message ---------"));
    assert!(!is_forward_marker("Original message of the year"));
}
