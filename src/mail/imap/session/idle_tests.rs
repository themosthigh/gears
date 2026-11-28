// DUMMY
//! Unit tests of the sibling module. The connection itself is not testable
//! without a server; what it decides is.

use std::borrow::Cow;

use async_imap::imap_proto::{AttributeValue, Status};
use fake::Fake;

use super::*;

#[test]
fn what_the_server_announces_maps_to_a_change() {
    let count: u32 = (1..5000).fake();
    assert_eq!(classify(&Response::MailboxData(MailboxDatum::Exists(count))), Change::New);
    assert_eq!(classify(&Response::MailboxData(MailboxDatum::Recent(1))), Change::New);
    assert_eq!(classify(&Response::Expunge(count)), Change::Expunge);
    assert_eq!(classify(&Response::Vanished { earlier: false, uids: vec![count..=count] }), Change::Expunge);
    assert_eq!(classify(&Response::Fetch(count, vec![AttributeValue::Uid(count)])), Change::Flags);
}

#[test]
fn what_is_not_understood_means_look_again() {
    let other = Response::Data { status: Status::Bye, code: None, information: Some(Cow::Borrowed("x")) };
    assert_eq!(classify(&other), Change::Timeout);
}

#[test]
fn mail_that_came_between_two_idles_is_noticed() {
    assert!(!missed_mail(None, 40), "the first wait has nothing to compare with");
    assert!(!missed_mail(Some(40), 40));
    assert!(missed_mail(Some(40), 42));
    assert!(!missed_mail(Some(40), 39), "UIDs never go down within a validity");
}

#[test]
fn an_idle_is_ended_well_before_the_servers_limit() {
    assert!(REIDLE_AFTER < Duration::from_secs(29 * 60));
    assert!(MAX_AGE > REIDLE_AFTER && MAX_AGE < Duration::from_secs(60 * 60));
}
