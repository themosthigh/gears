use super::*;

/// Seeds that cover both HTML and files, found once and shared by the tests.
fn rich_seeds() -> Vec<(u64, Rich)> {
    (0..400u64).map(|s| (s, generate_sample_rich(s, "Hello there\n\n> quoted\n\nBye <b> & co"))).collect()
}

#[test]
fn the_same_seed_gives_the_same_content() {
    for s in 0..20 {
        assert_eq!(generate_sample_rich(s, "x"), generate_sample_rich(s, "x"));
    }
}

#[test]
fn html_and_files_both_show_up_in_a_mailbox() {
    let all = rich_seeds();
    assert!(all.iter().any(|(_, r)| r.html.is_some()));
    assert!(all.iter().any(|(_, r)| r.html.is_none()));
    assert!(all.iter().any(|(_, r)| r.attachments.iter().any(|a| !a.inline)));
    assert!(all.iter().any(|(_, r)| r.attachments.iter().any(|a| a.inline)));
}

#[test]
fn html_is_escaped_and_leaves_quotes_out() {
    let (_, r) = rich_seeds().into_iter().find(|(_, r)| r.html.is_some()).unwrap();
    let html = r.html.unwrap();

    assert!(html.contains("&lt;b&gt; &amp; co"), "{html}");
    assert!(!html.contains("quoted"));
}

#[test]
fn every_inline_image_is_cited_and_sized_like_its_bytes() {
    for (_, r) in rich_seeds() {
        for a in r.attachments.iter().filter(|a| a.inline) {
            let cid = a.content_id.as_deref().unwrap();
            assert!(r.html.as_ref().unwrap().contains(&format!("cid:{cid}")));
            assert_eq!(a.size as usize, sample_bytes(a).len());
        }
        for a in &r.attachments {
            assert_eq!(a.size as usize, sample_bytes(a).len(), "{a:?}");
        }
    }
}

#[test]
fn attachment_ids_are_unique_within_a_message() {
    for (_, r) in rich_seeds() {
        let mut ids: Vec<&String> = r.attachments.iter().map(|a| &a.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), r.attachments.len());
    }
}

#[test]
fn generated_bitmaps_are_valid() {
    let a = Attachment { filename: "logo.bmp".into(), mime: "image/bmp".into(), ..Default::default() };
    let bytes = sample_bytes(&a);

    assert_eq!(&bytes[..2], b"BM");
    assert_eq!(u32::from_le_bytes(bytes[2..6].try_into().unwrap()) as usize, bytes.len());
    assert_eq!(bytes.len(), 54 + 16 * 16 * 3);
}

#[tokio::test]
async fn the_sample_source_serves_every_attachment_it_lists() {
    use crate::auth::Account;
    use crate::mail::{MailSource, PageRequest, SampleSource};

    let acct = Account { email: "me@example.com".into(), name: None };
    let page = SampleSource.messages(&acct, "all", PageRequest { cursor: None, limit: 200, refresh: false }, Default::default()).await.unwrap();

    let mut served = 0;
    for row in page.items {
        for t in SampleSource.message(&acct, &row.id).await.unwrap().thread {
            for a in &t.attachments {
                let bytes = SampleSource.attachment(&acct, &t.id, &a.id).await.unwrap();
                assert_eq!(bytes.len() as u64, a.size);
                served += 1;
            }
        }
    }
    assert!(served > 0, "no sample message has an attachment");
    assert!(SampleSource.attachment(&acct, "nope", "1").await.is_err());
}
