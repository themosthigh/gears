// DUMMY
//! RFC822 test messages built from faker-generated fields. Only the MIME
//! structure and the few non-ASCII samples (needed to exercise charsets) are
//! written by hand; names, addresses, subjects and text are generated.

use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use fake::Fake;
use fake::faker::internet::en::SafeEmail;
use fake::faker::lorem::en::{Paragraph, Sentence};
use fake::faker::name::en::{FirstName, LastName};
use fake::rand::SeedableRng;
use fake::rand::rngs::StdRng;

use crate::mail::imap::raw::RawFetch;

pub fn rng(seed: u64) -> StdRng {
    StdRng::seed_from_u64(seed)
}

#[derive(Clone, Debug)]
pub struct Person {
    pub name: String,
    pub addr: String,
}

impl Person {
    pub fn generate(rng: &mut StdRng) -> Self {
        let first: String = FirstName().fake_with_rng(rng);
        let last: String = LastName().fake_with_rng(rng);
        Person { name: format!("{first} {last}"), addr: SafeEmail().fake_with_rng(rng) }
    }

    fn header(&self) -> String {
        format!("\"{}\" <{}>", self.name, self.addr)
    }
}

/// How the body is put on the wire.
#[derive(Clone, Copy, Debug)]
pub enum Style {
    Plain,
    QuotedPrintable,
    Base64,
    /// ISO-8859-1 bytes, quoted-printable.
    Latin1,
    /// Shift_JIS bytes, base64.
    ShiftJis,
    HtmlOnly,
    Alternative,
    WithAttachment,
    /// related(alternative(text, html citing `cid:logo@gears`), inline png)
    /// inside a mixed with a pdf attachment.
    Rich,
}

pub struct Built {
    pub from: Person,
    pub to: Person,
    pub subject: String,
    /// The generated words of the body, as plain text.
    pub text: String,
    pub header: String,
    pub body: Vec<u8>,
}

impl Built {
    pub fn raw(&self) -> Vec<u8> {
        let mut out = self.header.clone().into_bytes();
        out.extend_from_slice(b"\r\n");
        out.extend_from_slice(&self.body);
        out
    }

    /// What a FETCH of `uid` returns: headers, and the first 400 bytes of the body.
    pub fn summary_fetch(&self, uid: u32) -> RawFetch {
        let n = self.body.len().min(400);
        RawFetch { uid, header: self.header.clone().into_bytes(), text: self.body[..n].to_vec(), ..Default::default() }
    }

    pub fn full_fetch(&self, uid: u32) -> RawFetch {
        RawFetch { uid, body: self.raw(), ..Default::default() }
    }
}

fn qp(bytes: &[u8]) -> String {
    let mut out = String::new();
    for &b in bytes {
        if b.is_ascii_graphic() && b != b'=' || b == b' ' {
            out.push(b as char);
        } else if b == b'\n' {
            out.push_str("\r\n");
        } else {
            out.push_str(&format!("={b:02X}"));
        }
    }
    out
}

fn wrap64(s: &str) -> String {
    s.as_bytes().chunks(76).map(|c| String::from_utf8_lossy(c).into_owned()).collect::<Vec<_>>().join("\r\n")
}

pub fn build(style: Style, rng: &mut StdRng) -> Built {
    let (from, to) = (Person::generate(rng), Person::generate(rng));
    let subject: String = Sentence(3..6).fake_with_rng(rng);
    let words: String = Paragraph(2..3).fake_with_rng(rng);

    let mut header = format!(
        "From: {}\r\nTo: {}\r\nSubject: {}\r\nDate: Sat, 28 Nov 2026 09:15:00 +0000\r\nMIME-Version: 1.0\r\n",
        from.header(), to.header(), subject
    );
    let (ctype, text, body) = match style {
        Style::Plain => ("Content-Type: text/plain; charset=utf-8\r\n".to_string(), words.clone(), words.clone().into_bytes()),
        Style::QuotedPrintable => {
            let text = format!("{words} caf\u{e9}");
            let h = "Content-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: quoted-printable\r\n";
            (h.into(), text.clone(), qp(text.as_bytes()).into_bytes())
        }
        Style::Base64 => {
            let text = format!("{words} caf\u{e9}");
            let h = "Content-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: base64\r\n";
            (h.into(), text.clone(), wrap64(&B64.encode(&text)).into_bytes())
        }
        Style::Latin1 => {
            let mut bytes = words.clone().into_bytes();
            bytes.extend_from_slice(b" caf\xe9");
            let h = "Content-Type: text/plain; charset=iso-8859-1\r\nContent-Transfer-Encoding: quoted-printable\r\n";
            (h.into(), format!("{words} caf\u{e9}"), qp(&bytes).into_bytes())
        }
        Style::ShiftJis => {
            let mut bytes = words.clone().into_bytes();
            // "日本語" in Shift_JIS.
            bytes.extend_from_slice(&[0x20, 0x93, 0xfa, 0x96, 0x7b, 0x8c, 0xea]);
            let h = "Content-Type: text/plain; charset=shift_jis\r\nContent-Transfer-Encoding: base64\r\n";
            (h.into(), format!("{words} \u{65e5}\u{672c}\u{8a9e}"), wrap64(&B64.encode(&bytes)).into_bytes())
        }
        Style::HtmlOnly => {
            let html = format!("<html><head><style>p {{ margin: 0 }}</style></head><body><p>{words}</p><p><b>Bye</b></p></body></html>");
            ("Content-Type: text/html; charset=utf-8\r\n".into(), words.clone(), html.into_bytes())
        }
        Style::Alternative => {
            let b = "=_alt_boundary";
            let body = format!(
                "--{b}\r\nContent-Type: text/plain; charset=utf-8\r\n\r\n{words}\r\n--{b}\r\nContent-Type: text/html; charset=utf-8\r\n\r\n<html><body><p>HTML copy of {words}</p></body></html>\r\n--{b}--\r\n"
            );
            (format!("Content-Type: multipart/alternative; boundary=\"{b}\"\r\n"), words.clone(), body.into_bytes())
        }
        Style::WithAttachment => {
            let b = "=_mixed_boundary";
            let data = B64.encode(vec![7u8; 3000]);
            let body = format!(
                "--{b}\r\nContent-Type: text/plain; charset=utf-8\r\n\r\n{words}\r\n--{b}\r\nContent-Type: application/pdf; name=\"report.pdf\"\r\nContent-Disposition: attachment; filename=\"report.pdf\"\r\nContent-Transfer-Encoding: base64\r\n\r\n{}\r\n--{b}--\r\n",
                wrap64(&data)
            );
            (format!("Content-Type: multipart/mixed; boundary=\"{b}\"\r\n"), words.clone(), body.into_bytes())
        }
        Style::Rich => {
            let (m, r, a) = ("=_mixed", "=_related", "=_alt");
            let png = wrap64(&B64.encode(vec![1u8; 120]));
            let pdf = wrap64(&B64.encode(vec![7u8; 3000]));
            let body = format!(
                "--{m}\r\nContent-Type: multipart/related; boundary=\"{r}\"\r\n\r\n\
                 --{r}\r\nContent-Type: multipart/alternative; boundary=\"{a}\"\r\n\r\n\
                 --{a}\r\nContent-Type: text/plain; charset=utf-8\r\n\r\n{words}\r\n\
                 --{a}\r\nContent-Type: text/html; charset=utf-8\r\n\r\n<p>{words}</p><img src=\"cid:logo@gears\">\r\n--{a}--\r\n\
                 --{r}\r\nContent-Type: image/png\r\nContent-ID: <logo@gears>\r\nContent-Disposition: inline\r\nContent-Transfer-Encoding: base64\r\n\r\n{png}\r\n--{r}--\r\n\
                 --{m}\r\nContent-Type: application/pdf; name=\"report.pdf\"\r\nContent-Disposition: attachment; filename=\"report.pdf\"\r\nContent-Transfer-Encoding: base64\r\n\r\n{pdf}\r\n--{m}--\r\n"
            );
            (format!("Content-Type: multipart/mixed; boundary=\"{m}\"\r\n"), words.clone(), body.into_bytes())
        }
    };
    header.push_str(&ctype);
    Built { from, to, subject, text, header, body }
}
