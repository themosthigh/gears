use fake::Fake;
use fake::faker::internet::en::SafeEmail;
use fake::faker::name::en::FirstName;

use super::*;

fn generate_sample_person() -> (String, String) {
    (FirstName().fake(), SafeEmail().fake())
}

fn msg(from: &str, addr: &str, to: &str, me: bool) -> ThreadMessage {
    ThreadMessage { from: from.into(), from_addr: addr.into(), to: to.into(), is_me: me, ..Default::default() }
}

#[test]
fn received_mail_is_addressed_to_me() {
    let (name, addr) = generate_sample_person();
    let (_, mine) = generate_sample_person();
    assert_eq!(recipient_line(&msg(&name, &addr, &mine, false)), "to me");
}

#[test]
fn sent_mail_names_the_recipient() {
    let (name, addr) = generate_sample_person();
    let (_, other) = generate_sample_person();
    assert_eq!(recipient_line(&msg(&name, &addr, &other, true)), format!("to {other}"));
}

#[test]
fn the_address_is_not_repeated_when_it_is_the_name() {
    let (name, addr) = generate_sample_person();
    assert_eq!(sender_line(&msg(&name, &addr, "", false)), format!("{name} <{addr}>"));
    assert_eq!(sender_line(&msg(&addr, &addr, "", false)), addr);
}
