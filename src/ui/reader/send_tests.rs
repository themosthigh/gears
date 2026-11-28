use super::*;
use fake::Fake;
use crate::mail::compose_samples_tests::*;

#[test]
fn a_retry_of_the_same_reply_keeps_its_message_id() {
    let mut rng = generate_sample_rng(40);
    let a = generate_sample_addrs(&mut rng, 1).remove(0);
    let mut slot = None;

    let print = fingerprint(&a, "INBOX#1", ReplyKind::Reply, "hello");
    let first = stable_id(&mut slot, print, || "one@mail.test".into());
    let retry = stable_id(&mut slot, print, || "two@mail.test".into());
    assert_eq!((first.as_str(), retry.as_str()), ("one@mail.test", "one@mail.test"));
}

#[test]
fn an_edited_reply_is_a_new_message() {
    let mut slot = None;
    let ids: Vec<String> = [("hello", ReplyKind::Reply), ("hello!", ReplyKind::Reply), ("hello!", ReplyKind::ReplyAll)]
        .iter()
        .enumerate()
        .map(|(n, (text, kind))| stable_id(&mut slot, fingerprint("me@x.io", "INBOX#1", *kind, text), || format!("id{n}@mail.test")))
        .collect();
    assert_eq!(ids, ["id0@mail.test", "id1@mail.test", "id2@mail.test"]);
}

#[test]
fn the_fingerprint_tells_threads_and_accounts_apart() {
    let base = fingerprint("me@x.io", "INBOX#1", ReplyKind::Reply, "hi");
    assert_eq!(base, fingerprint("me@x.io", "INBOX#1", ReplyKind::Reply, "hi"));
    assert_ne!(base, fingerprint("me@x.io", "INBOX#2", ReplyKind::Reply, "hi"));
    assert_ne!(base, fingerprint("you@x.io", "INBOX#1", ReplyKind::Reply, "hi"));
}

fn generate_sample_original() -> ThreadMessage {
    let mut rng = generate_sample_rng(41);
    let from = generate_sample_addrs(&mut rng, 1).remove(0);
    let mut m = generate_sample_target(&mut rng, &from, &["me@x.io"], &[], false);
    m.from = fake::faker::name::en::Name().fake();
    m.date = "Mon, 3 Mar 2025".into();
    m.body = fake::faker::lorem::en::Paragraph(2..3).fake();
    m
}

#[test]
fn the_final_body_is_sanitized_whatever_the_editor_sent() {
    let words: String = fake::faker::lorem::en::Sentence(3..5).fake();
    let hostile = format!("<p onclick=\"x()\">{words}</p><script>alert(1)</script><img src=\"http://evil.test/a.png\">");

    let (html, plain) = final_body(&hostile);

    assert!(html.contains(&words));
    assert!(!html.contains("script") && !html.contains("onclick") && !html.contains("<img") && !html.contains("evil.test"));
    // NOTE: the text part wraps lines, so compare words rather than raw text.
    let flat = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(flat.contains(&words) && !plain.contains("<p>") && !plain.contains("<script"), "{plain}");
}

#[test]
fn the_context_quotes_the_original_html_or_falls_back_to_its_text() {
    let mut target = generate_sample_original();
    target.html = Some("<p>rich <b>original</b></p>".into());
    let ctx = reply_ctx("me@x.io", &target, "Hello");
    assert!(ctx.draft.starts_with("<p><br></p><blockquote><div>On ") && ctx.draft.contains("<p>rich <b>original</b></p></blockquote>"));

    target.html = None;
    assert!(reply_ctx("me@x.io", &target, "Hello").draft.contains("<br>"));

    // A huge original is quoted as text, not as markup.
    target.html = Some(format!("<p>{}</p>", "x".repeat(QUOTE_HTML_LIMIT)));
    assert!(!reply_ctx("me@x.io", &target, "Hello").draft.contains("xxxx"));
}

#[test]
fn the_context_lists_recipients_for_both_modes() {
    let target = generate_sample_original();
    let ctx = reply_ctx("me@x.io", &target, "Hello");
    assert_eq!(ctx.reply.0, [target.from_addr.clone()]);
    assert!(ctx.reply_all.0.contains(&target.from_addr) && ctx.me == "me@x.io");
}

#[test]
fn a_hostile_original_cannot_get_markup_into_the_message() {
    let mut target = generate_sample_original();
    target.html = Some("<script>alert(1)</script><img src=x onerror=1><p>ok</p>".into());
    target.from = "<img src=x onerror=1>".into();

    let (html, _) = final_body(&reply_ctx("me@x.io", &target, "s").draft);
    assert!(!html.contains("<script") && !html.contains("<img") && html.contains("ok"));
}

#[test]
fn a_reply_goes_out_as_text_and_html_with_threading_intact() {
    let target = generate_sample_original();
    let (html, plain) = final_body(&format!("<p>thanks</p>{}", reply_ctx("me@x.io", &target, "Hello").draft));
    let mut out = mail::reply(ReplyKind::Reply, "me@x.io", &target, "Hello", &plain, "id-1@mail.test".into());
    out.html = Some(html);

    let raw = String::from_utf8(mail::compose_build::build(&out).unwrap().raw).unwrap();
    assert!(raw.contains("multipart/alternative") && raw.contains("text/plain") && raw.contains("text/html"));
    assert!(raw.contains("Message-ID: <id-1@mail.test>") && raw.contains("In-Reply-To: <"));
    assert!(raw.contains("Subject: Re: Hello"));
}

#[test]
fn an_unchanged_html_draft_keeps_its_id_and_an_edit_gets_a_new_one() {
    let mut slot = None;
    let p = |html: &str| fingerprint("me@x.io", "INBOX#1", ReplyKind::Reply, html);
    let a = stable_id(&mut slot, p("<p>a</p>"), || "one@mail.test".into());
    let again = stable_id(&mut slot, p("<p>a</p>"), || "two@mail.test".into());
    let edited = stable_id(&mut slot, p("<p>a!</p>"), || "three@mail.test".into());
    assert_eq!((a.as_str(), again.as_str(), edited.as_str()), ("one@mail.test", "one@mail.test", "three@mail.test"));
}
