use super::*;

fn open(name: &str, attrs: &[(&str, &str)]) -> Tok {
    Tok::Open { name: name.into(), attrs: attrs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect() }
}

#[test]
fn splits_tags_and_text() {
    let t = tokens("<p>a &amp; b</p>");
    assert_eq!(t, vec![open("p", &[]), Tok::Text("a & b".into()), Tok::Close("p".into())]);
}

#[test]
fn reads_quoted_attributes_even_with_a_gt_inside() {
    let t = tokens("<a href=\"https://a.io/?x=1>2\" rel='n'>go</a>");
    assert_eq!(t[0], open("a", &[("href", "https://a.io/?x=1>2"), ("rel", "n")]));
}

#[test]
fn void_tags_and_comments() {
    let t = tokens("a<br/><!-- hi -->b");
    assert_eq!(t, vec![Tok::Text("a".into()), open("br", &[]), Tok::Text("b".into())]);
}

#[test]
fn decodes_numeric_and_named_entities() {
    assert_eq!(decode("&#65;&#x42;&nbsp;&lt;&bogus; &"), "AB <&bogus; &");
}

#[test]
fn an_unclosed_tag_ends_the_input() {
    assert_eq!(tokens("a<b"), vec![Tok::Text("a".into())]);
}
