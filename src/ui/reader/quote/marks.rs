//! The words and markers that mark the start of quoted text. Pure string
//! predicates shared by the HTML and the plain-text folders.

/// Classes mail clients put on the element that wraps a quoted reply.
const QUOTE_CLASSES: [&str; 4] = ["gmail_quote", "gmail_quote_container", "yahoo_quoted", "protonmail_quote"];

/// The only `id` the reader lets through the sanitiser: Outlook's header of a quoted reply.
pub const OUTLOOK_REPLY_ID: &str = "divRplyFwdMsg";

/// What the sanitiser may keep of a `class`: only the quote classes above, so
/// message content can never borrow a class the reader's own CSS uses.
// WARN: keep this an allow-list; `class` and `id` are otherwise stripped.
pub fn keep_class(value: &str) -> Option<String> {
    let kept: Vec<&str> = value.split_whitespace().filter(|t| QUOTE_CLASSES.contains(t)).collect();
    (!kept.is_empty()).then(|| kept.join(" "))
}

/// Whether the sanitiser may keep this `id`.
pub fn keep_id(value: &str) -> bool {
    value == OUTLOOK_REPLY_ID
}

/// Whether a class list names a quote wrapper.
pub fn is_quote_class(value: &str) -> bool {
    keep_class(value).is_some()
}

/// Collapses runs of whitespace (non-breaking spaces included) to one space.
pub fn squash(text: &str) -> String {
    text.split(|c: char| c.is_whitespace() || c == '\u{a0}').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

/// "On Mon, Nov 3, 2025 at 10:15 AM Ana <a@x.io> wrote:" and its French,
/// German and Spanish forms. NOTE: a bounded length keeps an ordinary
/// sentence that happens to end in "wrote:" from being taken for one.
pub fn is_attribution(text: &str) -> bool {
    let t = squash(text).to_lowercase();
    if t.is_empty() || t.chars().count() > 300 {
        return false;
    }

    let opens = ["on ", "le ", "am ", "el ", "op ", "il "].iter().any(|p| t.starts_with(p));
    let closes = ["wrote:", "a écrit :", "a écrit:", "schrieb:", "escribió:", "schreef:", "ha scritto:"];
    // German names the sender after the verb: "Am ... schrieb Ana <a@x.io>:".
    let german = t.starts_with("am ") && t.contains(" schrieb ") && t.ends_with(':');
    opens && (german || closes.iter().any(|c| t.ends_with(c)))
}

/// "---------- Forwarded message ---------", "-----Original Message-----",
/// "Begin forwarded message:".
pub fn is_forward_marker(text: &str) -> bool {
    let t = squash(text).to_lowercase();
    if t.starts_with("begin forwarded message") {
        return true;
    }

    // NOTE: the rule of dashes keeps a sentence that merely starts with
    // "Original message" visible.
    if !(t.starts_with("---") || t.starts_with("___")) {
        return false;
    }
    let rest = t.trim_start_matches(['-', '_', ' ']);
    ["forwarded message", "original message", "forwarded mail"].iter().any(|p| rest.starts_with(p))
}

/// The first words of an Outlook quote header ("From: ...").
pub fn is_header_start(text: &str) -> bool {
    let t = squash(text).to_lowercase();
    ["from:", "von:", "de :", "de:", "van:", "da:"].iter().any(|p| t.starts_with(p))
}

/// The few entities that matter for matching words; others stay as written.
pub fn decode(s: &str) -> String {
    s.replace("&nbsp;", " ").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&")
}
