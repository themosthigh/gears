//! Faker-built messages for the quote tests, in the shapes real clients write.

use fake::Fake;
use fake::faker::internet::en::SafeEmail;
use fake::faker::lorem::en::{Sentence, Word};
use fake::faker::name::en::Name;

/// Distinct words, so one sample can never be a substring of another.
pub fn generate_sample_words() -> String {
    let (a, b): (String, String) = (Word().fake(), Word().fake());
    let n: u32 = (1000..9999).fake();
    format!("{a} {b} {n}. {}", Sentence(2..5).fake::<String>())
}

pub fn generate_sample_attribution() -> String {
    let (name, mail): (String, String) = (Name().fake(), SafeEmail().fake());
    let (day, hour): (u32, u32) = ((1..28).fake(), (1..12).fake());
    format!("On Mon, Nov {day}, 2025 at {hour}:15 AM {name} &lt;{mail}&gt; wrote:")
}

/// Gmail's reply: attribution and blockquote in `div.gmail_quote`.
pub fn generate_sample_gmail_quote(quoted: &str) -> String {
    format!(
        "<div class=\"gmail_quote\"><div class=\"gmail_attr\">{}</div><blockquote class=\"gmail_quote\" style=\"margin:0 0 0 .8ex\">{quoted}</blockquote></div>",
        generate_sample_attribution()
    )
}

/// Apple Mail / Thunderbird: a bare attribution div before a plain blockquote.
pub fn generate_sample_plain_quote(quoted: &str) -> String {
    format!("<div>{}</div><blockquote type=\"cite\">{quoted}</blockquote>", generate_sample_attribution())
}

/// Outlook on the web: an empty anchor, a rule, the header and the quoted mail.
pub fn generate_sample_outlook_quote(quoted: &str) -> String {
    let who: String = Name().fake();
    format!(
        "<div id=\"appendonsend\"></div><hr style=\"display:inline-block;width:98%\"><div id=\"divRplyFwdMsg\"><b>From:</b> {who}<br><b>Subject:</b> hi</div><div>{quoted}</div>"
    )
}

/// Outlook desktop: a solid top border above a "From:" block.
pub fn generate_sample_outlook_desktop_quote(quoted: &str) -> String {
    format!(
        "<div style=\"border:none;border-top:solid #E1E1E1 1.0pt;padding:3.0pt 0in 0in 0in\"><p><b>From:</b> {}</p></div><p>{quoted}</p>",
        Name().fake::<String>()
    )
}

pub fn generate_sample_forward(quoted: &str) -> String {
    format!(
        "<div>---------- Forwarded message ---------<br>From: {} &lt;{}&gt;<br>Subject: hi</div><div>{quoted}</div>",
        Name().fake::<String>(),
        SafeEmail().fake::<String>()
    )
}

/// A `>` quoted plain-text body under its attribution.
pub fn generate_sample_text_quote(lines: &[&str]) -> String {
    let head = generate_sample_attribution().replace("&lt;", "<").replace("&gt;", ">");
    let quoted: Vec<String> = lines.iter().map(|l| format!("> {l}")).collect();
    format!("{head}\n{}", quoted.join("\n"))
}
