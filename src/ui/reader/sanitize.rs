//! Turns untrusted message HTML into markup that is safe to hand to the web
//! view. Pure string work, no widgets: scripts, frames, forms and event
//! handlers go away, and every image URL is rewritten so the web view itself
//! never touches the network (see `body_view` for the schemes' handlers).

use std::borrow::Cow;
use std::collections::HashSet;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64URL;

/// Scheme of images that may come from the network once the user allows it.
pub const REMOTE_SCHEME: &str = "gears-img";
/// Scheme of inline parts (`cid:`) served from the message itself.
pub const CID_SCHEME: &str = "gears-cid";

/// Content-Security-Policy placed in every page. With `default-src 'none'`
/// scripts, frames, fonts, media and connections are blocked even if the
/// sanitizer missed something; only our own image schemes may load.
// WARN: do not add `http:`/`https:` here, it would let CSS and markup reach
// the network without going through the gated `gears-img` handler.
pub const CSP: &str =
    "default-src 'none'; img-src gears-img: gears-cid: data:; style-src 'unsafe-inline'; script-src 'none'";

#[derive(Debug, PartialEq)]
pub struct Clean {
    pub html: String,
    /// Remote images left in the page; above 0 the reader offers "Load images".
    pub remote_images: usize,
}

/// `gears-img:///<base64url(url)>`. NOTE: the URL travels in the path, not the
/// host, because hosts are lowercased and base64 is case sensitive.
pub fn encode_remote(url: &str) -> String {
    format!("{REMOTE_SCHEME}:///{}", B64URL.encode(url))
}

/// Inverse of [`encode_remote`] for the path of a request. Only http(s)
/// URLs come back out, whatever was put in.
pub fn decode_remote(path: &str) -> Option<String> {
    let bytes = B64URL.decode(path.trim_start_matches('/')).ok()?;
    let url = String::from_utf8(bytes).ok()?;
    (url.starts_with("https://") || url.starts_with("http://")).then_some(url)
}

/// Content-ID cited by a `cid:` URL, percent-decoding left to the caller.
pub fn cid_of(path: &str) -> String {
    path.trim_start_matches('/').to_string()
}

/// Rewrites one `src`: remote to the gated scheme, `cid:` to ours, inline
/// `data:image/` as is, anything else is dropped (`None`).
fn image_src(src: &str) -> Option<String> {
    let src = src.trim();
    let lower = src.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        Some(encode_remote(src))
    } else if lower.starts_with("cid:") {
        Some(format!("{CID_SCHEME}:///{}", &src[4..]))
    } else if lower.starts_with("data:image/") && !lower.starts_with("data:image/svg") {
        Some(src.to_string())
    } else {
        None
    }
}

fn is_web_link(href: &str) -> bool {
    let lower = href.trim().to_ascii_lowercase();
    ["http://", "https://", "mailto:"].iter().any(|s| lower.starts_with(s))
}

/// Sanitizes `html`. Tracking pixels are removed first, even when images
/// are later allowed.
pub fn clean(html: &str) -> Clean {
    let mut b = ammonia::Builder::default();
    b.url_schemes(HashSet::from(["http", "https", "mailto", "cid", "data"]))
        .url_relative(ammonia::UrlRelative::Deny)
        .link_rel(Some("noopener noreferrer"))
        .add_generic_attributes(["style", "align", "valign", "bgcolor", "dir", "lang", "color"])
        .add_tag_attributes("img", ["width", "height"])
        // NOTE: only the quote classes and Outlook's reply id survive (see
        // `quote::marks`), so the folder can find the quote after cleaning.
        .add_tag_attributes("div", ["class", "id"])
        .add_tag_attributes("blockquote", ["class"])
        .add_tag_attributes("table", ["width", "border", "cellpadding", "cellspacing"])
        .add_tag_attributes("td", ["width", "height", "colspan", "rowspan"])
        // Rewriting runs after ammonia's own scheme check, so `data:` and
        // `cid:` must be allowed above and are narrowed here.
        .attribute_filter(|tag, attr, value| match (tag, attr) {
            ("img", "src") => image_src(value).map(Cow::Owned),
            (_, "href") if is_web_link(value) => Some(Cow::Borrowed(value)),
            (_, "href") => None,
            (_, "class") => super::quote::marks::keep_class(value).map(Cow::Owned),
            (_, "id") => super::quote::marks::keep_id(value).then_some(Cow::Borrowed(value)),
            _ => Some(Cow::Borrowed(value)),
        });

    let html = b.clean(&drop_pixels(html)).to_string();
    let remote_images = html.matches(&format!("{REMOTE_SCHEME}:///")).count();
    Clean { html, remote_images }
}

/// A 1x1 transparent GIF, shown where a blocked remote image would be.
const BLANK: &str = "data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7";

/// The page variant shown before the user allows images: every remote
/// image points at a blank instead of the `gears-img` handler, so nothing
/// even asks for the network.
// NOTE: loading is done by swapping to the other variant, never by letting a
// blocked request through, so the web view cannot cache a blocked answer.
pub fn blank_remote(html: &str) -> String {
    let marker = format!("{REMOTE_SCHEME}:///");
    let mut out = String::with_capacity(html.len());
    let mut rest = html;

    while let Some(at) = rest.find(&marker) {
        out.push_str(&rest[..at]);
        let tail = &rest[at + marker.len()..];
        let len = tail.find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_')).unwrap_or(tail.len());
        out.push_str(BLANK);
        rest = &tail[len..];
    }

    out.push_str(rest);
    out
}

/// Removes `<img>` tags that are 1 pixel (or less) wide or tall: those exist
/// to tell the sender the mail was opened.
// NOTE: a heuristic on the raw tag text; ammonia remains the security layer.
fn drop_pixels(html: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let mut out = String::with_capacity(html.len());
    let mut at = 0;

    while let Some(start) = lower[at..].find("<img").map(|i| i + at) {
        let Some(end) = lower[start..].find('>').map(|i| i + start + 1) else { break };
        out.push_str(&html[at..start]);
        if !is_pixel(&lower[start..end]) {
            out.push_str(&html[start..end]);
        }
        at = end;
    }

    out.push_str(&html[at..]);
    out
}

fn is_pixel(tag: &str) -> bool {
    ["width", "height"].iter().any(|name| dimension(tag, name).is_some_and(|d| d <= 1))
}

/// First `name=` or `name:` value in the tag, as pixels. Skips `max-width`
/// and `data-width` style look-alikes.
fn dimension(tag: &str, name: &str) -> Option<u32> {
    let bytes = tag.as_bytes();
    let mut from = 0;

    while let Some(i) = tag[from..].find(name).map(|i| i + from) {
        from = i + name.len();
        let before = i.checked_sub(1).map(|p| bytes[p]);
        if before.is_some_and(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_') {
            continue;
        }

        let rest = tag[from..].trim_start();
        let Some(rest) = rest.strip_prefix('=').or_else(|| rest.strip_prefix(':')) else { continue };
        let rest = rest.trim_start_matches([' ', '"', '\'']);
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        let tail = &rest[digits.len()..];

        // Percentages and relative units are not pixel sizes.
        if digits.is_empty() || tail.starts_with('%') || tail.starts_with("em") {
            continue;
        }
        return digits.parse().ok();
    }
    None
}

#[cfg(test)]
#[path = "sanitize_tests.rs"]
mod tests;
