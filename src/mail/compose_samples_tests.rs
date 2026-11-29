//! Generated people and messages for the compose tests (faker only).

use fake::Fake;
use fake::faker::internet::en::SafeEmail;
use fake::faker::lorem::en::{Paragraph, Sentence};
use fake::rand::SeedableRng;
use fake::rand::rngs::StdRng;

use super::{OutFile, Outgoing, ThreadMessage};

pub fn generate_sample_rng(seed: u64) -> StdRng {
    StdRng::seed_from_u64(seed)
}

/// `n` distinct generated addresses.
pub fn generate_sample_addrs(rng: &mut StdRng, n: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    while out.len() < n {
        let a: String = SafeEmail().fake_with_rng(rng);
        if !out.iter().any(|o| o.eq_ignore_ascii_case(&a)) {
            out.push(a);
        }
    }
    out
}

/// A thread message with the given addressing and a generated Message-ID chain.
pub fn generate_sample_target(rng: &mut StdRng, from: &str, to: &[&str], cc: &[&str], is_me: bool) -> ThreadMessage {
    let id: String = fake::faker::lorem::en::Word().fake_with_rng(rng);
    ThreadMessage {
        id: format!("INBOX#{}", (1..900u32).fake_with_rng::<u32, _>(rng)),
        from_addr: from.into(),
        to: to.join(", "),
        cc: cc.join(", "),
        is_me,
        rfc_id: Some(format!("{id}-3@mail.test")),
        references: vec![format!("{id}-1@mail.test"), format!("{id}-2@mail.test")],
        ..Default::default()
    }
}

pub fn generate_sample_outgoing(rng: &mut StdRng) -> Outgoing {
    let addrs = generate_sample_addrs(rng, 4);
    let subject: String = Sentence(3..6).fake_with_rng(rng);
    let body: String = Paragraph(2..3).fake_with_rng(rng);
    Outgoing {
        from: addrs[0].clone(),
        to: vec![addrs[1].clone()],
        cc: vec![addrs[2].clone()],
        bcc: vec![addrs[3].clone()],
        subject,
        body,
        html: None,
        attachments: Vec::new(),
        in_reply_to: Some("parent-3@mail.test".into()),
        references: vec!["parent-1@mail.test".into(), "parent-3@mail.test".into()],
        message_id: "gears-1-2@mail.test".into(),
        thread_of: Some("INBOX#7".into()),
    }
}

/// A generated attachment: a word-like name with a known extension and some bytes.
pub fn generate_sample_file(rng: &mut StdRng) -> OutFile {
    let stem: String = fake::faker::lorem::en::Word().fake_with_rng(rng);
    let ext = ["pdf", "txt", "png", "zip", "xyz"][(0..5usize).fake_with_rng::<usize, _>(rng)];
    let len: usize = (50..400usize).fake_with_rng(rng);
    let bytes = (0..len).map(|_| (0..=255u8).fake_with_rng::<u8, _>(rng)).collect();
    let name = format!("{stem}.{ext}");
    OutFile { path: name.clone().into(), mime: crate::compose::mime::guess_mime(&name).into(), name, bytes }
}
