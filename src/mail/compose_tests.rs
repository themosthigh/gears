use super::*;
use crate::mail::compose_samples_tests::*;

#[test]
fn subjects_get_one_re() {
    assert_eq!(reply_subject("Plans"), "Re: Plans");
    assert_eq!(reply_subject("Re: Plans"), "Re: Plans");
    assert_eq!(reply_subject("  RE: Plans "), "RE: Plans");
    assert_eq!(reply_subject(""), "Re: ");
}

#[test]
fn message_ids_are_unique_and_use_the_senders_domain() {
    let mut rng = generate_sample_rng(1);
    let me = generate_sample_addrs(&mut rng, 1).remove(0);
    let domain = me.rsplit_once('@').unwrap().1;

    let (a, b) = (new_message_id(&me), new_message_id(&me));
    assert_ne!(a, b);
    assert!(a.ends_with(&format!("@{domain}")) && !a.contains(['<', '>', ' ']));
    assert!(new_message_id("nodomain").ends_with("@gears.invalid"));
}

#[test]
fn the_envelope_includes_bcc_and_the_sent_copy_does_not_show_it() {
    let out = generate_sample_outgoing(&mut generate_sample_rng(2));
    assert_eq!(out.envelope_to(), [&out.to[0], &out.cc[0], &out.bcc[0]]);

    let shown = sent_message(&out, "now".into());
    assert!(shown.is_me && shown.id.starts_with("INBOX#7.sent-gears-1-2"));
    assert_eq!(shown.rfc_id.as_deref(), Some(out.message_id.as_str()));
    assert!(!format!("{shown:?}").contains(&out.bcc[0]));
    // Same message, same id: a repeated delivery appends once.
    assert_eq!(shown.id, sent_message(&out, "later".into()).id);
}
