use super::*;

#[test]
fn the_star_icon_follows_the_state() {
    assert_eq!(star_icon(false), icons::message::UNSTARRED);
    assert_eq!(star_icon(true), icons::message::STARRED);
    assert_ne!(star_tip(true), star_tip(false));
}

#[test]
fn the_envelope_is_closed_while_unread_and_open_once_read() {
    assert_eq!(unread_icon(true), "mail-unread-symbolic");
    assert_eq!(unread_icon(false), "mail-read-symbolic");
    assert_eq!(unread_tip(true), "Mark as read");
    assert_eq!(unread_tip(false), "Mark as unread");
}
