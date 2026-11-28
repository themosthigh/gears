//! Cleans what the composer's editor produced before it is sent. The
//! allow-list is deliberately small: formatting, lists, quotes and web links.
//! Images, scripts, event handlers and anything that could load a remote
//! resource never leave the app, whatever was pasted into the editor.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use super::css;

const TAGS: [&str; 17] = [
    "b", "i", "u", "s", "strike", "em", "strong", "a", "p", "div", "span", "br", "ul", "ol", "li", "blockquote", "font",
];

/// Whether `url` may be a link target in outgoing mail: http, https or
/// mailto, no whitespace or control characters anywhere, and a host for the
/// web schemes.
pub fn is_safe_link(url: &str) -> bool {
    let url = url.trim();
    if url.is_empty() || url.len() > 2048 || url.chars().any(|c| c.is_control() || c.is_whitespace() || c == '"' || c == '<' || c == '>') {
        return false;
    }

    let lower = url.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("mailto:") {
        return !rest.is_empty();
    }

    // NOTE: also catches `https:evil` and `http:\\host` oddities, which
    // browsers may normalise into a different URL than the one we checked.
    (lower.starts_with("http://") || lower.starts_with("https://"))
        && url::Url::parse(url).is_ok_and(|u| matches!(u.scheme(), "http" | "https") && u.host_str().is_some_and(|h| !h.is_empty()))
}

/// Keeps only allow-listed declarations with valid values, rebuilt from
/// scratch so nothing from the original text survives except validated values.
fn filter_style(style: &str) -> Option<String> {
    let kept: Vec<String> = style
        .split(';')
        .filter_map(|decl| {
            let (prop, value) = decl.split_once(':')?;
            let (prop, value) = (prop.trim().to_ascii_lowercase(), value.trim());
            let ok = match prop.as_str() {
                "color" | "background-color" => css::is_color(value),
                "font-family" => css::is_font_family(value, true),
                "font-size" => css::is_font_size(value),
                "text-align" => css::is_text_align(value),
                "margin-left" => css::is_length(value),
                _ => false,
            };
            ok.then(|| format!("{prop}: {value}"))
        })
        .collect();

    (!kept.is_empty()).then(|| kept.join("; "))
}

/// Sanitizes editor HTML for sending. Contents of `script` and `style`
/// elements are removed along with the tags.
pub fn sanitize_outgoing(html: &str) -> String {
    let mut attrs: HashMap<&str, HashSet<&str>> = HashMap::new();
    attrs.insert("a", HashSet::from(["href"]));
    attrs.insert("font", HashSet::from(["color", "face", "size"]));

    let mut b = ammonia::Builder::empty();
    b.tags(HashSet::from(TAGS))
        .tag_attributes(attrs)
        .generic_attributes(HashSet::from(["style"]))
        .url_schemes(HashSet::from(["http", "https", "mailto"]))
        .url_relative(ammonia::UrlRelative::Deny)
        .link_rel(Some("noopener noreferrer"))
        .clean_content_tags(HashSet::from(["script", "style"]))
        .attribute_filter(|tag, attr, value| match (tag, attr) {
            (_, "style") => filter_style(value).map(Cow::Owned),
            ("a", "href") => is_safe_link(value).then(|| Cow::Owned(value.trim().to_string())),
            ("font", "color") => css::is_color(value).then(|| Cow::Borrowed(value)),
            ("font", "face") => css::is_font_family(value, false).then(|| Cow::Borrowed(value)),
            ("font", "size") => matches!(value, "1" | "2" | "3" | "4" | "5" | "6" | "7").then(|| Cow::Borrowed(value)),
            _ => Some(Cow::Borrowed(value)),
        });

    b.clean(html).to_string()
}

#[cfg(test)]
#[path = "html_out_tests.rs"]
mod tests;
