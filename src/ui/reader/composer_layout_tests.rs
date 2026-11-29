use super::*;
use fake::Fake;
use fake::faker::name::en::Name;

#[test]
fn hints_follow_mode_and_recipient() {
    let name: String = Name().fake();
    assert_eq!(placeholder(Mode::Reply, &name), format!("Reply to {name}\u{2026}"));
    assert_eq!(placeholder(Mode::Reply, ""), "Reply\u{2026}");
    assert_eq!(placeholder(Mode::ReplyAll, &name), "Reply all\u{2026}");
}

#[test]
fn the_editor_grows_from_one_row_to_a_cap() {
    assert_eq!((editor_height(-5), editor_height(0), editor_height(150)), (MIN_HEIGHT, MIN_HEIGHT, 150));
    assert_eq!((editor_height(320), editor_height(5000)), (MAX_HEIGHT, MAX_HEIGHT));
}

#[test]
fn send_state_names_the_first_reason() {
    use SendState::*;
    assert_eq!(SendState::of(false, false, true, true, 0), Ready);
    assert_eq!(SendState::of(true, true, true, true, 0), ReadOnly);
    assert_eq!(SendState::of(false, true, true, true, 0), Busy);
    assert_eq!(SendState::of(false, false, true, false, 0), BadRecipients);
    assert_eq!(SendState::of(false, false, true, true, 2), Attachments);
    assert_eq!(SendState::of(false, false, false, true, 0), NoText);
    assert!(Ready.can_send() && ![Busy, NoText, Attachments, BadRecipients, ReadOnly].iter().any(|s| s.can_send()));
    assert!(Attachments.tip().contains("attachments"));
}

#[test]
fn the_context_gives_each_mode_its_line_and_cc() {
    let ctx = ReplyCtx {
        reply: (vec!["a@x.io".into()], vec![]),
        reply_all: (vec!["a@x.io".into(), "b@x.io".into()], vec!["c@x.io".into()]),
        ..Default::default()
    };
    assert_eq!(ctx.line(Mode::Reply), "a@x.io");
    assert_eq!(ctx.line(Mode::ReplyAll), "a@x.io, b@x.io, c@x.io");
    assert_eq!(ctx.cc(Mode::ReplyAll), ["c@x.io".to_string()]);
}

#[test]
fn the_mode_icon_follows_the_choice() {
    assert_eq!(Mode::Reply.icon(), crate::ui::icons::message::REPLY);
    assert_eq!(Mode::ReplyAll.icon(), crate::ui::icons::message::REPLY_ALL);
    assert_ne!(Mode::Reply.icon(), Mode::ReplyAll.icon());
}
