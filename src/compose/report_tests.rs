use super::*;
use fake::Fake;
use fake::faker::lorem::en::Sentence;

fn generate_sample_reports(count: usize) -> Vec<(String, i32)> {
    (0..count)
        .map(|_| {
            let text: String = Sentence(2..6).fake();
            let h: i32 = (1..900).fake();
            (text, h)
        })
        .collect()
}

#[test]
fn a_well_formed_report_parses() {
    for (text, h) in generate_sample_reports(8) {
        let json = serde_json::json!({"html": format!("<p>{text}</p>"), "height": h as f64 + 0.4, "state": {"ol": true, "center": true}});
        let r = Report::parse(&json.to_string()).expect("parses");

        assert_eq!(r.html, format!("<p>{text}</p>"));
        assert_eq!(r.height(), h + 1);
        assert!(r.block_attrs().ordered && !r.block_attrs().unordered);
        assert_eq!(r.block_attrs().align, Some(Align::Center));
    }
}

#[test]
fn missing_state_means_no_formatting() {
    let r = Report::parse(r#"{"html":"","height":10}"#).unwrap();
    assert_eq!(r.block_attrs(), Attrs::default());
}

#[test]
fn garbage_and_oversized_reports_are_rejected() {
    assert!(Report::parse("not json").is_none());
    assert!(Report::parse(r#"{"height":1}"#).is_none());
    assert!(Report::parse(&format!(r#"{{"html":"{}","height":1}}"#, "a".repeat(MAX_REPORT_BYTES))).is_none());
}

#[test]
fn heights_are_clamped() {
    let big = Report::parse(r#"{"html":"","height":1e12}"#).unwrap();
    let neg = Report::parse(r#"{"html":"","height":-5}"#).unwrap();
    assert_eq!((big.height(), neg.height()), (MAX_HEIGHT, 0));
}

#[test]
fn quote_and_alignment_are_reported() {
    let r = Report::parse(r#"{"html":"","height":1,"state":{"quote":true,"right":true}}"#).unwrap();
    assert!(r.block_attrs().quote);
    assert_eq!(r.block_attrs().align, Some(Align::Right));
}

#[test]
fn own_text_and_quote_flags_default_to_off() {
    let r = Report::parse(r#"{"html":"","height":1}"#).unwrap();
    assert!(!r.has_text() && !r.has_quote());
    let r = Report::parse(r#"{"html":"","height":1,"own":true,"quote":true}"#).unwrap();
    assert!(r.has_text() && r.has_quote());
}
