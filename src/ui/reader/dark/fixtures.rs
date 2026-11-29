//! Test data: random pieces from the faker, and hand-built mail shaped like
//! what real clients send. Only compiled for tests.

use fake::Fake;
use fake::faker::lorem::en::{Sentence, Word};

pub fn generate_sample_text() -> String {
    Sentence(2..6).fake()
}

/// A random `#rrggbb`.
pub fn generate_sample_hex() -> String {
    let c = |_: usize| (0u8..=255).fake::<u8>();
    format!("#{:02x}{:02x}{:02x}", c(0), c(1), c(2))
}

/// `n` paragraphs, each with a random text colour and sometimes a random background.
pub fn generate_sample_page(n: usize) -> String {
    (0..n)
        .map(|i| {
            let bg = if i % 2 == 0 { format!("background-color:{};", generate_sample_hex()) } else { String::new() };
            format!("<p style=\"{bg}color:{}\">{}</p>", generate_sample_hex(), generate_sample_text())
        })
        .collect()
}

/// Random, often broken markup, for the hostile-input tests.
pub fn generate_sample_markup(pieces: usize) -> String {
    const BITS: [&str; 22] = [
        "<", ">", "</", "/>", "\"", "'", "=", "&quot;", "<!--", "-->", "<style>", "</style>", "<a href=\"", "<td bgcolor=\"",
        "<font color=", "style=\"color:", "background:#", "rgb(", "hsl(", ")", ";", "<img width=",
    ];
    (0..pieces)
        .map(|_| match (0usize..4).fake::<usize>() {
            0 => BITS[(0..BITS.len()).fake::<usize>()].to_string(),
            1 => Word().fake::<String>(),
            2 => generate_sample_hex(),
            _ => format!("<{} style=\"color:{}\">", ["p", "div", "td", "span", "a", "table"][(0usize..6).fake::<usize>()], generate_sample_hex()),
        })
        .collect()
}

/// (name, markup) of hand-built mail, one per case the brief lists.
pub fn real_world() -> Vec<(&'static str, String)> {
    let t = generate_sample_text();
    vec![
        ("gmail reply", format!("<div dir=\"ltr\">{t}</div><blockquote class=\"gmail_quote\" style=\"margin:0px 0px 0px 0.8ex;border-left:1px solid rgb(204,204,204);padding-left:1ex\">{t}</blockquote>")),
        ("gmail coloured text", format!("<div><span style=\"color:rgb(34,34,34)\">{t}</span><span style=\"color:#0000ee\"> {t}</span></div>")),
        ("newsletter white", format!("<table width=\"600\" bgcolor=\"#ffffff\" style=\"background-color:#ffffff\"><tr><td style=\"color:#333333;font-family:&quot;Helvetica Neue&quot;,Arial\"><h1 style=\"color:#111\">{t}</h1><p style=\"color:#555555\">{t}</p></td></tr></table>")),
        ("buttons", format!("<table><tr><td><a href=\"https://x.io\" style=\"background:#0066cc;color:#ffffff;padding:8px\">{t}</a> <a href=\"https://x.io\" style=\"background-color:#ffe600;color:#000000\">{t}</a> <a href=\"https://x.io\" style=\"background:#eeeeee;color:#222\">{t}</a></td></tr></table>")),
        ("table bgcolor", format!("<table bgcolor=\"#f4f4f4\"><tr><td bgcolor=\"FFFFFF\">{t}</td><td bgcolor=\"#e8f0fe\"><font color=\"#1a3d7c\">{t}</font></td></tr></table>")),
        ("banner", format!("<div style=\"background-color:#d9232e\"><h2 style=\"color:#ffffff\">{t}</h2></div><div style=\"background-color:#fff3cd\"><p style=\"color:#664d03\">{t}</p></div>")),
        ("links", format!("<p>{t} <a href=\"https://x.io\">plain</a> <a href=\"https://x.io\" style=\"color:#0645ad\">blue</a> <a href=\"https://x.io\" style=\"color:navy\">navy</a></p><div style=\"background:#ffffff\"><a href=\"https://x.io\">{t}</a></div>")),
        ("blockquote border", format!("<blockquote style=\"border-left:3px solid #111;color:#444\">{t}</blockquote><blockquote style=\"border-left:4px solid #eeeeee\">{t}</blockquote>")),
        ("inline images", format!("<p style=\"color:#222\">{t}</p><img src=\"gears-cid:///logo\" alt=\"Acme logo\" width=\"120\" height=\"40\"><img src=\"gears-img:///aHR0cHM6Ly94LmlvL3AuanBn\" alt=\"photo\" width=\"600\" height=\"300\">")),
        ("already dark", format!("<table bgcolor=\"#101820\" style=\"background-color:#101820\"><tr><td style=\"color:#e6e6e6\">{t}<a href=\"https://x.io\" style=\"color:#7cc4ff\">{t}</a></td></tr></table>")),
        ("modern colour syntax", format!("<p style=\"color:hsl(220,30%,20%);background:rgba(255,255,255,1)\">{t}</p><p style=\"color:rgb(0 0 0 / 0.9)\">{t}</p><p style=\"color:#000a\">{t}</p>")),
    ]
}
