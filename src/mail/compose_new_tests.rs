use super::*;
use crate::compose::check::parse_fields;
use crate::mail::compose_samples_tests::*;

#[test]
fn a_new_message_has_no_parent_and_keeps_its_parts() {
    let mut rng = generate_sample_rng(60);
    let a = generate_sample_addrs(&mut rng, 4);
    let to = parse_fields(&a[1], &a[2], &a[3]).unwrap();
    let file = generate_sample_file(&mut rng);

    let out = new_message(&a[0], to, " Hi\r\n there ", "text\n\n", "<p>text</p>".into(), vec![file.clone()], "id-1@mail.test".into());

    assert_eq!((out.from.as_str(), out.to.as_slice(), out.cc.as_slice(), out.bcc.as_slice()), (a[0].as_str(), &a[1..2], &a[2..3], &a[3..4]));
    assert_eq!(out.subject, "Hi there");
    assert_eq!(out.body, "text");
    assert_eq!(out.html.as_deref(), Some("<p>text</p>"));
    assert_eq!(out.attachments, [file]);
    assert!(out.in_reply_to.is_none() && out.references.is_empty() && out.thread_of.is_none());
    assert_eq!(out.message_id, "id-1@mail.test");
}
