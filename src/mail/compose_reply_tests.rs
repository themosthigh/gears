use super::ReplyKind::{Reply, ReplyAll};
use super::*;
use crate::mail::compose_samples_tests::*;

/// One row of the table: who wrote the target, to whom, with whom in Cc.
struct Case {
    name: &'static str,
    kind: ReplyKind,
    /// Indexes into the generated addresses: 0 is me.
    from: usize,
    to: &'static [usize],
    cc: &'static [usize],
    is_me: bool,
    reply_to: Option<usize>,
    want_to: &'static [usize],
    want_cc: &'static [usize],
}

const CASES: &[Case] = &[
    Case { name: "reply goes to the sender", kind: Reply, from: 1, to: &[0, 2], cc: &[3], is_me: false, reply_to: None, want_to: &[1], want_cc: &[] },
    Case { name: "reply honours Reply-To", kind: Reply, from: 1, to: &[0], cc: &[], is_me: false, reply_to: Some(4), want_to: &[4], want_cc: &[] },
    Case { name: "reply all keeps the others and drops me", kind: ReplyAll, from: 1, to: &[0, 2], cc: &[3], is_me: false, reply_to: None, want_to: &[1, 2], want_cc: &[3] },
    Case { name: "reply all keeps the sender next to Reply-To", kind: ReplyAll, from: 1, to: &[0], cc: &[], is_me: false, reply_to: Some(4), want_to: &[4, 1], want_cc: &[] },
    Case { name: "To wins over Cc", kind: ReplyAll, from: 1, to: &[0, 2], cc: &[2, 3, 1], is_me: false, reply_to: None, want_to: &[1, 2], want_cc: &[3] },
    Case { name: "answering my own message goes to its recipients", kind: Reply, from: 0, to: &[1, 2], cc: &[3], is_me: true, reply_to: None, want_to: &[1, 2], want_cc: &[] },
    Case { name: "my own message, reply all", kind: ReplyAll, from: 0, to: &[1], cc: &[3, 0], is_me: true, reply_to: None, want_to: &[1], want_cc: &[3] },
    Case { name: "a message only to me has nobody else", kind: ReplyAll, from: 0, to: &[0], cc: &[], is_me: true, reply_to: None, want_to: &[], want_cc: &[] },
];

#[test]
fn recipients_table() {
    let mut rng = generate_sample_rng(7);
    let a = generate_sample_addrs(&mut rng, 5);
    let pick = |ix: &[usize]| -> Vec<String> { ix.iter().map(|i| a[*i].clone()).collect() };

    for c in CASES {
        let (to, cc) = (pick(c.to), pick(c.cc));
        let (to_s, cc_s): (Vec<&str>, Vec<&str>) = (to.iter().map(String::as_str).collect(), cc.iter().map(String::as_str).collect());
        let mut target = generate_sample_target(&mut rng, &a[c.from], &to_s, &cc_s, c.is_me);
        target.reply_to = c.reply_to.map(|i| a[i].clone()).unwrap_or_default();

        let (got_to, got_cc) = recipients(c.kind, &a[0], &target);
        assert_eq!((got_to, got_cc), (pick(c.want_to), pick(c.want_cc)), "{}", c.name);
    }
}

#[test]
fn addresses_compare_without_case() {
    let mut rng = generate_sample_rng(8);
    let a = generate_sample_addrs(&mut rng, 3);
    let (me_upper, dup) = (a[0].to_uppercase(), a[2].to_uppercase());

    let cc = [a[0].as_str(), dup.as_str(), a[2].as_str()];
    let target = generate_sample_target(&mut rng, &a[1], &[&me_upper, &a[2]], &cc, false);
    let (to, cc) = recipients(ReplyAll, &a[0], &target);
    assert_eq!(to, [a[1].clone(), a[2].clone()]);
    assert!(cc.is_empty());
}

#[test]
fn the_reply_threads_under_its_target() {
    let mut rng = generate_sample_rng(9);
    let a = generate_sample_addrs(&mut rng, 2);
    let target = generate_sample_target(&mut rng, &a[1], &[&a[0]], &[], false);
    let id = target.rfc_id.clone().unwrap();

    let out = reply(Reply, &a[0], &target, "Re: plans", "thanks \n\n", "mine@mail.test".into());
    assert_eq!(out.in_reply_to.as_deref(), Some(id.as_str()));
    assert_eq!(out.references, [target.references.clone(), vec![id.clone()]].concat());
    assert_eq!((out.subject.as_str(), out.body.as_str()), ("Re: plans", "thanks"));
    assert_eq!(out.thread_of.as_deref(), Some(target.id.as_str()));

    // A chain that already cites the target is not extended twice.
    let mut again = target.clone();
    again.references.push(id);
    assert_eq!(reply(Reply, &a[0], &again, "plans", "x", "m@mail.test".into()).references.len(), 3);
    assert_eq!(reply(Reply, &a[0], &again, "plans", "x", "m@mail.test".into()).subject, "Re: plans");
}
