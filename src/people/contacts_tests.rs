use super::*;
use fake::{Fake, faker::internet::en::SafeEmail};
use serde_json::json;

fn generate_sample_people(count: usize) -> (Vec<String>, String) {
    let emails: Vec<String> = (0..count).map(|_| SafeEmail().fake()).collect();
    let people: Vec<_> = emails
        .iter()
        .enumerate()
        .map(|(i, e)| {
            json!({
                "emailAddresses": [{ "value": e.to_uppercase() }],
                "photos": [{ "url": format!("https://lh3.googleusercontent.com/c/{i}=s100") }],
            })
        })
        .collect();

    (emails, json!({ "otherContacts": people, "nextPageToken": "next" }).to_string())
}

#[test]
fn pages_give_lowercase_addresses_and_the_next_token() {
    let (emails, body) = generate_sample_people(5);
    let page = parse_page(&body).unwrap();

    assert_eq!(page.photos.len(), 5);
    assert_eq!(page.next_page.as_deref(), Some("next"));
    for (i, (address, url)) in page.photos.iter().enumerate() {
        assert_eq!(address, &emails[i].to_lowercase());
        assert!(url.ends_with(&format!("/{i}=s100")));
    }
}

#[test]
fn defaults_and_unsafe_urls_are_skipped() {
    let body = json!({ "connections": [
        { "emailAddresses": [{ "value": "a@x.io" }], "photos": [{ "url": "https://lh3.googleusercontent.com/a", "default": true }] },
        { "emailAddresses": [{ "value": "b@x.io" }], "photos": [{ "url": "http://lh3.googleusercontent.com/b" }] },
        { "emailAddresses": [{ "value": "c@x.io" }], "photos": [{ "url": "https://127.0.0.1/c" }] },
        { "emailAddresses": [{ "value": "no-at" }], "photos": [{ "url": "https://lh3.googleusercontent.com/d" }] },
        { "photos": [{ "url": "https://lh3.googleusercontent.com/e" }] },
        { "emailAddresses": [{ "value": "f@x.io" }, { "value": "g@x.io" }], "photos": [{ "url": "https://lh3.googleusercontent.com/f" }] },
    ]});
    let page = parse_page(&body.to_string()).unwrap();

    let addresses: Vec<_> = page.photos.iter().map(|(a, _)| a.as_str()).collect();
    assert_eq!(addresses, ["f@x.io", "g@x.io"]);
    assert_eq!(page.next_page, None);
}

#[test]
fn empty_and_broken_responses_are_handled() {
    assert!(parse_page("{}").unwrap().photos.is_empty());
    assert!(parse_page("<html>").is_err());
}

#[test]
fn saved_contacts_win_over_other_contacts() {
    let mut index = Index::default();
    index.absorb(vec![("a@x.io".into(), "https://h.example/saved".into())]);
    index.absorb(vec![("a@x.io".into(), "https://h.example/other".into())]);

    assert_eq!(index.photos["a@x.io"], "https://h.example/saved");
}

#[test]
fn the_index_is_fresh_for_a_day() {
    let index = Index { fetched_at: 1_000_000, photos: HashMap::new() };

    assert!(index.fresh(1_000_000 + REFRESH_AFTER_SECS - 1));
    assert!(!index.fresh(1_000_000 + REFRESH_AFTER_SECS));
    assert!(!index.fresh(999_999));
}
