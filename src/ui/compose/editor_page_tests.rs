use super::*;
use fake::Fake;
use fake::faker::lorem::en::Sentence;

fn generate_sample_text() -> String {
    Sentence(3..6).fake()
}

#[test]
fn the_policy_precedes_the_content_and_allows_no_network() {
    let text = generate_sample_text();
    let doc = document(&format!("<p>{text}</p>"), false, "", false);

    assert!(doc.find("Content-Security-Policy").unwrap() < doc.find(&text).unwrap());
    assert!(doc.contains("default-src 'none'") && doc.contains("img-src data:") && doc.contains("script-src 'none'"));
    assert!(!doc.contains("http:") && !CSP.contains("https"));
}

#[test]
fn theme_is_chosen_by_the_flag_and_both_palettes_exist() {
    assert!(document("", true, "", false).contains("data-theme=\"dark\""));
    assert!(document("", false, "", false).contains("data-theme=\"light\""));
    assert!(document("", false, "", false).contains(":root[data-theme=dark]"));
}

#[test]
fn the_script_reports_to_the_handler_with_html_height_and_state() {
    let js = report_script();
    for part in [HANDLER, ROOT_ID, "html:r.innerHTML", "height:", "state:st", SNAPSHOT, "queryCommandState", "setTimeout"] {
        assert!(js.contains(part), "missing {part}");
    }
}

#[test]
fn the_script_cleans_pastes_and_stops_file_drops() {
    let js = report_script();
    assert!(js.contains("'paste'") && js.contains("insertHTML") && js.contains("script,style,img"));
    assert!(js.contains("'Files'") && js.contains("'drop'") && js.contains("preventDefault"));
}

#[test]
fn theme_switches_are_constants_not_built_strings() {
    assert!(SET_DARK.contains("'dark'") && SET_LIGHT.contains("'light'"));
}

#[test]
fn the_placeholder_is_escaped_and_the_quote_fold_follows_the_flag() {
    let doc = document("", false, "a \"<b>\" & c", true);
    assert!(doc.contains("data-placeholder=\"a &quot;&lt;b&gt;&quot; &amp; c\"") && !doc.contains("<b>\""));
    assert!(doc.contains("data-quote=\"hidden\"") && document("", false, "", false).contains("data-quote=\"shown\""));
    assert!(doc.contains("blockquote:last-child{display:none}"));
}

#[test]
fn the_script_reports_own_text_and_the_quote() {
    let js = report_script();
    assert!(js.contains("own:own") && js.contains("quote:!!r.querySelector") && js.contains("data-empty"));
    assert!(SHOW_QUOTE.contains("'shown'") && HIDE_QUOTE.contains("'hidden'"));
}
