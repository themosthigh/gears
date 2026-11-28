//! HTML bodies and attachments for the sample mail, generated with faker, so
//! the reader's web view, image banner and attachment chips can be tried
//! with `GEARS_SAMPLE_DATA=1`.

use fake::Fake;
use fake::faker::lorem::en::{Paragraph, Sentence, Word};
use fake::rand::rngs::StdRng;
use fake::rand::{RngExt, SeedableRng};

use super::Attachment;

/// Extensions of the generated files and their MIME types; all plain text so
/// the system's default viewer can open them.
const FILE_KINDS: [(&str, &str); 3] = [("txt", "text/plain"), ("csv", "text/csv"), ("md", "text/markdown")];

/// Side of the generated inline bitmap, in pixels. 16 * 3 bytes is already a
/// multiple of 4, so rows need no padding.
const BITMAP_SIDE: u32 = 16;

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// What a sample message gets besides its plain text.
#[derive(Debug, Default, PartialEq)]
pub struct Rich {
    pub html: Option<String>,
    pub attachments: Vec<Attachment>,
}

/// About 4 in 10 messages have an HTML body, about 1 in 4 carry files. `seed`
/// must not depend on the listing's own randomness (see `generate_sample_thread`).
pub fn generate_sample_rich(seed: u64, text: &str) -> Rich {
    let mut rng = StdRng::seed_from_u64(seed ^ 0xA77A_C4ED);
    let mut rich = Rich::default();

    if rng.random_bool(0.25) {
        for n in 0..rng.random_range(1..=2u32) {
            rich.attachments.push(generate_sample_file(&mut rng, n));
        }
    }

    if rng.random_bool(0.4) {
        let mut html = String::new();
        let heading: String = Sentence(2..5).fake_with_rng(&mut rng);
        html.push_str(&format!("<h2>{}</h2>", escape(&heading)));
        for p in text.split("\n\n").filter(|p| !p.starts_with('>')) {
            html.push_str(&format!("<p>{}</p>", escape(p).replace('\n', "<br>")));
        }

        let link: String = Word().fake_with_rng(&mut rng);
        html.push_str(&format!("<p><a href=\"https://{link}.example.com/\">{link}</a></p>"));
        if rng.random_bool(0.5) {
            // A remote image: stays blocked until the user allows images.
            html.push_str(&format!("<img src=\"https://images.example.com/{}.png\" width=\"240\" height=\"80\" alt=\"banner\">", rng.random_range(1..999)));
        }
        // A tracking pixel, which is never loaded even when images are allowed.
        html.push_str("<img src=\"https://track.example.com/open.gif\" width=\"1\" height=\"1\">");

        if rng.random_bool(0.5) {
            let cid = format!("logo-{}@gears", rng.random_range(1..999));
            html.push_str(&format!("<p><img src=\"cid:{cid}\" width=\"64\" height=\"64\" alt=\"logo\"></p>"));
            let mut logo = Attachment {
                id: (rich.attachments.len() + 1).to_string(),
                filename: "logo.bmp".into(),
                mime: "image/bmp".into(),
                content_id: Some(cid),
                inline: true,
                ..Default::default()
            };
            logo.size = sample_bytes(&logo).len() as u64;
            rich.attachments.push(logo);
        }
        rich.html = Some(html);
    }
    rich
}

fn generate_sample_file(rng: &mut StdRng, n: u32) -> Attachment {
    let (ext, mime) = FILE_KINDS[rng.random_range(0..FILE_KINDS.len())];
    let word: String = Word().fake_with_rng(rng);
    let mut a = Attachment { id: (n + 1).to_string(), filename: format!("{word}.{ext}"), mime: mime.into(), ..Default::default() };
    a.size = sample_bytes(&a).len() as u64;
    a
}

/// The content of a generated attachment, the same on every call.
pub fn sample_bytes(a: &Attachment) -> Vec<u8> {
    let key = a.filename.bytes().chain(a.content_id.iter().flat_map(|c| c.bytes())).fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
    let mut rng = StdRng::seed_from_u64(key);

    if a.mime == "image/bmp" {
        return bitmap(rng.random_range(0..=255), rng.random_range(0..=255), rng.random_range(0..=255));
    }
    let text: String = Paragraph(2..5).fake_with_rng(&mut rng);
    text.into_bytes()
}

/// A 24-bit BMP, a diagonal blend from black towards the colour.
fn bitmap(r: u8, g: u8, b: u8) -> Vec<u8> {
    let (side, pixels) = (BITMAP_SIDE, BITMAP_SIDE * BITMAP_SIDE * 3);
    let mut out = Vec::with_capacity(54 + pixels as usize);

    out.extend_from_slice(b"BM");
    out.extend_from_slice(&(54 + pixels).to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&54u32.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&side.to_le_bytes());
    out.extend_from_slice(&side.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&pixels.to_le_bytes());
    out.extend_from_slice(&[0; 16]);

    for y in 0..side {
        for x in 0..side {
            let t = (x + y) as f32 / (2 * side - 2) as f32;
            // BMP stores blue, green, red.
            out.extend_from_slice(&[(b as f32 * t) as u8, (g as f32 * t) as u8, (r as f32 * t) as u8]);
        }
    }
    out
}

#[cfg(test)]
#[path = "sample_rich_tests.rs"]
mod tests;
