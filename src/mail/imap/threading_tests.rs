use mail_parser::MessageParser;

use super::*;

fn parse(raw: &str) -> Headers {
    of(&MessageParser::default().parse(raw.as_bytes()).unwrap())
}

#[test]
fn ids_and_addresses_are_read_without_brackets() {
    let h = parse(
        "From: a@x.io\r\nTo: b@x.io\r\nCc: c@x.io, d@x.io\r\nReply-To: r@x.io\r\nMessage-ID: <m3@x.io>\r\n\
         References: <m1@x.io> <m2@x.io>\r\nIn-Reply-To: <m2@x.io>\r\nSubject: s\r\n\r\nbody",
    );
    assert_eq!(h.rfc_id.as_deref(), Some("m3@x.io"));
    assert_eq!(h.references, ["m1@x.io", "m2@x.io"]);
    assert_eq!(h.cc, "c@x.io, d@x.io");
    assert_eq!(h.reply_to, "r@x.io");
}

#[test]
fn in_reply_to_stands_in_for_missing_references() {
    let h = parse("From: a@x.io\r\nIn-Reply-To: <p@x.io>\r\nSubject: s\r\n\r\nbody");
    assert_eq!(h.references, ["p@x.io"]);
    assert_eq!(h.rfc_id, None);
    assert_eq!(h.cc, "");
}
