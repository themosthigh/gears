use super::*;

#[test]
fn checkbox_slot_rules() {
    assert!(!check_visible(false, false, false));
    assert!(check_visible(true, false, false));
    assert!(check_visible(false, true, false));
    assert!(check_visible(false, false, true));
}

#[test]
fn thread_count_only_for_conversations() {
    let mut m = MessageSummary { from: "Ana Silva".into(), participants: "Ana, me".into(), ..Default::default() };
    m.thread_count = 1;
    assert_eq!(sender_text(&m), "Ana Silva");
    m.thread_count = 3;
    assert_eq!(sender_text(&m), "Ana, me (3)");
}
