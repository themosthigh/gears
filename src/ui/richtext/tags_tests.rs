use super::*;
use crate::compose::rich::Layout;

#[test]
fn layout_names_round_trip() {
    for list in [List::None, List::Bullet, List::Number] {
        let l = Layout { list, quote: 2, indent: 3 };
        assert_eq!(parse_layout(&layout_name(l)), Some(l));
    }
    assert_eq!(parse_layout("para:x:0:0"), None);
    assert_eq!(parse_layout("bold"), None);
}

#[test]
fn align_names_round_trip() {
    for a in [Align::Left, Align::Center, Align::Right, Align::Justify] {
        assert_eq!(parse_align(&align_name(a)), Some(a));
    }
}

#[test]
fn only_character_formatting_counts_as_character() {
    for n in ["bold", "fg:red", "link:https://a.io", "size:3"] {
        assert!(is_char(n), "{n}");
    }
    for n in ["marker", "hidden", "para:n:0:0", "align:left"] {
        assert!(!is_char(n), "{n}");
    }
}
