use fake::Fake;
use super::html::fold;
use super::samples::*;
use crate::ui::reader::sanitize;

const CHIP: &str = "<details class=\"gears-fold\">";

/// Folds what the reader would: the sanitised markup of the message.
fn folded(raw: &str) -> String {
    fold(&sanitize::clean(raw).html)
}

fn at(html: &str, needle: &str) -> usize {
    html.find(needle).unwrap_or_else(|| panic!("{needle:?} missing from {html}"))
}

/// Whether `needle` lies between the chip and its end.
fn inside_fold(html: &str, needle: &str) -> bool {
    let (open, close) = (at(html, CHIP), at(html, "</details>"));
    (open..close).contains(&at(html, needle))
}

#[test]
fn a_gmail_reply_folds_below_the_new_text() {
    let (mine, old) = (generate_sample_words(), generate_sample_words());
    let out = folded(&format!("<div>{mine}</div><br>{}", generate_sample_gmail_quote(&old)));

    assert_eq!(out.matches(CHIP).count(), 1);
    assert!(!inside_fold(&out, &mine));
    assert!(inside_fold(&out, &old));
    assert!(inside_fold(&out, "wrote:"), "the attribution folds with its quote");
}

#[test]
fn a_plain_blockquote_takes_the_attribution_before_it() {
    let (mine, old) = (generate_sample_words(), generate_sample_words());
    let out = folded(&format!("<p>{mine}</p>{}", generate_sample_plain_quote(&old)));

    assert!(inside_fold(&out, "wrote:") && inside_fold(&out, &old) && !inside_fold(&out, &mine));
}

#[test]
fn a_bare_attribution_line_joins_the_quote() {
    let (mine, old) = (generate_sample_words(), generate_sample_words());
    let out = folded(&format!("<div>{mine}<br>{}<br><blockquote>{old}</blockquote></div>", generate_sample_attribution()));

    assert!(inside_fold(&out, "wrote:") && inside_fold(&out, &old) && !inside_fold(&out, &mine));
}

#[test]
fn bottom_posting_keeps_the_answer_visible() {
    let (mine, old) = (generate_sample_words(), generate_sample_words());
    let out = folded(&format!("{}<p>{mine}</p>", generate_sample_gmail_quote(&old)));

    assert!(inside_fold(&out, &old));
    assert!(at(&out, &mine) > at(&out, "</details>"));
}

#[test]
fn nested_quotes_fold_once() {
    let (mine, old, older) = (generate_sample_words(), generate_sample_words(), generate_sample_words());
    let inner = generate_sample_gmail_quote(&older);
    let out = folded(&format!("<p>{mine}</p>{}", generate_sample_gmail_quote(&format!("{old}{inner}"))));

    assert_eq!(out.matches(CHIP).count(), 1);
    assert!(inside_fold(&out, &old) && inside_fold(&out, &older));
}

#[test]
fn inline_replies_between_quotes_stay_visible() {
    let (q1, q2, a1, a2) = (generate_sample_words(), generate_sample_words(), generate_sample_words(), generate_sample_words());
    let raw = format!("<div>{}</div><blockquote>{q1}</blockquote><p>{a1}</p><blockquote>{q2}</blockquote><p>{a2}</p>", generate_sample_attribution());
    let clean = sanitize::clean(&raw).html;

    assert_eq!(fold(&clean), clean, "an answer between two quotes must not be hidden");
}

#[test]
fn a_message_that_is_only_a_quote_is_not_folded() {
    let old = generate_sample_words();
    let clean = sanitize::clean(&generate_sample_gmail_quote(&old)).html;

    assert_eq!(fold(&clean), clean);
}

#[test]
fn an_empty_quote_gets_no_chip() {
    let out = folded(&format!("<p>{}</p><blockquote><br></blockquote>", generate_sample_words()));
    assert!(!out.contains(CHIP));
}

#[test]
fn outlook_web_folds_from_the_rule() {
    let (mine, old) = (generate_sample_words(), generate_sample_words());
    let out = folded(&format!("<div>{mine}</div>{}", generate_sample_outlook_quote(&old)));

    assert!(inside_fold(&out, "From:") && inside_fold(&out, &old) && !inside_fold(&out, &mine));
    assert!(at(&out, "<hr") > at(&out, CHIP), "the rule goes inside the fold");
}

#[test]
fn outlook_desktop_folds_from_the_bordered_header() {
    let (mine, old) = (generate_sample_words(), generate_sample_words());
    let out = folded(&format!("<p>{mine}</p>{}", generate_sample_outlook_desktop_quote(&old)));

    assert!(inside_fold(&out, "From:") && inside_fold(&out, &old) && !inside_fold(&out, &mine));
}

#[test]
fn forwarded_headers_fold_with_what_follows() {
    let (note, old) = (generate_sample_words(), generate_sample_words());
    let out = folded(&format!("<div>{note}</div>{}", generate_sample_forward(&old)));

    assert!(inside_fold(&out, "Forwarded message") && inside_fold(&out, &old) && !inside_fold(&out, &note));
}

#[test]
fn a_forward_marker_between_line_breaks_folds() {
    let (note, old) = (generate_sample_words(), generate_sample_words());
    let out = folded(&format!("<div>{note}<br>-----Original Message-----<br>From: x<br>{old}</div>"));

    assert!(inside_fold(&out, "Original Message") && inside_fold(&out, &old) && !inside_fold(&out, &note));
}

#[test]
fn a_signature_above_the_quote_stays_and_one_inside_folds() {
    let (mine, sig, old, old_sig) = (generate_sample_words(), generate_sample_words(), generate_sample_words(), generate_sample_words());
    let quoted = format!("{old}<div>-- <br>{old_sig}</div>");
    let out = folded(&format!("<p>{mine}</p><div>-- <br>{sig}</div>{}", generate_sample_gmail_quote(&quoted)));

    assert!(!inside_fold(&out, &sig) && inside_fold(&out, &old_sig));
}

#[test]
fn a_sentence_ending_in_wrote_is_not_a_quote() {
    let html = format!("<p>{}</p><p>On Monday she wrote:</p><p>{}</p>", generate_sample_words(), generate_sample_words());
    assert_eq!(fold(&html), html);
}

#[test]
fn quotes_in_a_table_are_left_alone() {
    let html = format!("<p>{}</p><table><tbody><tr><blockquote>{}</blockquote></tr></tbody></table>", generate_sample_words(), generate_sample_words());
    assert!(!fold(&html).contains(CHIP), "a details inside a table would be thrown out by the parser");
}

#[test]
fn hostile_markup_never_panics_and_keeps_every_byte() {
    let soup = ["<", ">", "\"", "'", "/", "=", " ", "div", "blockquote", "class", "gmail_quote", "<!--", "-->", "</", "id=divRplyFwdMsg", "wrote:", "On "];
    for _ in 0..300 {
        let n: usize = (1..40).fake();
        let html: String = (0..n).map(|_| soup[(0..soup.len()).fake::<usize>()]).collect();
        let out = fold(&html);
        let plain = out.replace(&format!("{}<summary title=\"Show trimmed content\" aria-label=\"Show trimmed content\">\u{2022}\u{2022}\u{2022}</summary>", CHIP), "").replace("</details>", "");
        assert_eq!(plain, html);
    }
}

#[test]
fn very_deep_nesting_is_survived() {
    let depth = 3000;
    let html = format!("<p>{}</p>{}x{}", generate_sample_words(), "<div>".repeat(depth), "</div>".repeat(depth));
    let _ = fold(&html);
}

#[test]
fn quote_classes_from_content_cannot_borrow_the_readers_own() {
    let out = sanitize::clean("<div class=\"gears-fold evil gmail_quote\" id=\"gears-root\">x</div>").html;

    assert!(out.contains("class=\"gmail_quote\"") && !out.contains("gears") && !out.contains("evil"));
}

#[test]
fn message_scripts_are_still_removed_by_the_sanitiser() {
    let out = folded(&format!("<script>alert(1)</script><p>{}</p><div onclick=\"x()\" class=\"gmail_quote\">q</div>", generate_sample_words()));
    assert!(!out.contains("script") && !out.contains("onclick"));
}
