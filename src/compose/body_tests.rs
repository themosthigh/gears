use super::*;
use crate::compose::address::tests::generate_sample_addresses;
use fake::faker::lorem::en::{Paragraph, Sentence};
use fake::Fake;

fn generate_sample_original() -> (Original, Address) {
    let a = generate_sample_addresses(5);
    let o = Original {
        from: a[0].clone(),
        reply_to: None,
        to: vec![a[1].clone(), a[2].clone()],
        cc: vec![a[3].clone()],
        subject: Sentence(2..4).fake(),
        date: "Mon, 3 Nov 2025".into(),
        text: Paragraph(1..2).fake(),
    };
    (o, a[1].clone())
}

#[test]
fn subject_does_not_stack() {
    use ComposeKind::*;

    assert_eq!(subject_for(Reply, "Hello"), "Re: Hello");
    assert_eq!(subject_for(Reply, "RE: Hello"), "RE: Hello");
    assert_eq!(subject_for(ReplyAll, "re : Hello"), "re : Hello");
    assert_eq!(subject_for(Forward, "Hello"), "Fwd: Hello");
    assert_eq!(subject_for(Forward, "FW: Hello"), "FW: Hello");
    assert_eq!(subject_for(Forward, "Fwd: Hello"), "Fwd: Hello");
    assert_eq!(subject_for(Forward, "Re: Hello"), "Fwd: Re: Hello");
    assert_eq!(subject_for(Reply, "Reunion"), "Re: Reunion");
    assert_eq!(subject_for(Reply, ""), "Re: ");
}

#[test]
fn subject_cannot_carry_header_breaks() {
    let s = subject_for(ComposeKind::Reply, "Hi\r\nBcc: e@example.com");

    assert!(!s.contains(['\r', '\n']));
}

#[test]
fn new_message_is_empty() {
    let (o, me) = generate_sample_original();

    assert_eq!(prefill(ComposeKind::New, Some(&o), &me), Prefill::default());
    assert_eq!(prefill(ComposeKind::Reply, None, &me), Prefill::default());
}

#[test]
fn reply_goes_to_sender_or_reply_to() {
    let (mut o, me) = generate_sample_original();

    let p = prefill(ComposeKind::Reply, Some(&o), &me);
    assert_eq!(p.to, vec![o.from.clone()]);
    assert!(p.cc.is_empty() && p.quote_html.contains("<blockquote>"));

    o.reply_to = Some(Address::new("", "list@example.com"));
    assert_eq!(prefill(ComposeKind::Reply, Some(&o), &me).to[0].email, "list@example.com");
}

#[test]
fn replying_to_my_own_message_targets_its_recipients() {
    let (mut o, me) = generate_sample_original();
    o.from = me.clone();

    let p = prefill(ComposeKind::Reply, Some(&o), &me);

    assert_eq!(p.to, vec![o.to[1].clone()]);
}

#[test]
fn reply_all_drops_me_and_dedupes() {
    let (mut o, me) = generate_sample_original();
    o.cc.push(Address::new("", &o.from.email.to_uppercase()));
    o.cc.push(Address::new("", &me.email.to_uppercase()));
    o.cc.push(o.cc[0].clone());

    let p = prefill(ComposeKind::ReplyAll, Some(&o), &me);

    let emails: Vec<_> = p.to.iter().map(|a| a.email.to_lowercase()).collect();
    assert_eq!(emails, vec![o.from.email.to_lowercase(), o.to[1].email.to_lowercase()]);
    assert!(!p.cc.iter().any(|a| a.email.eq_ignore_ascii_case(&me.email)));
    assert_eq!(p.cc.len(), 1);
    assert_eq!(p.cc[0].email, o.cc[0].email);
    assert!(p.subject.starts_with("Re: "));
}

#[test]
fn reply_all_only_to_myself_leaves_to_empty() {
    let me = Address::new("", "me@example.com");
    let o = Original { from: me.clone(), to: vec![me.clone()], ..Default::default() };

    assert!(prefill(ComposeKind::ReplyAll, Some(&o), &me).to.is_empty());
}

#[test]
fn forward_has_no_recipients_and_a_forward_block() {
    let (o, me) = generate_sample_original();

    let p = prefill(ComposeKind::Forward, Some(&o), &me);

    assert!(p.to.is_empty() && p.cc.is_empty());
    assert!(p.subject.starts_with("Fwd: ") && p.quote_html.contains("Forwarded message"));
}

#[test]
fn hostile_original_is_escaped_in_the_quote() {
    let me = Address::new("", "me@example.com");
    let o = Original {
        from: Address::new("<script>x</script>", "a@example.com"),
        text: "<img src=x onerror=y>".into(),
        subject: "<b>".into(),
        ..Default::default()
    };

    for k in [ComposeKind::Reply, ComposeKind::Forward] {
        let q = prefill(k, Some(&o), &me).quote_html;
        assert!(!q.contains("<script") && !q.contains("<img"), "{q}");
    }
}
