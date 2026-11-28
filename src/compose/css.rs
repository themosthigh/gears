//! Strict validators for the few CSS values the composer produces. Anything
//! that does not match is rejected, never repaired, so a hostile value can
//! neither leave its declaration nor reach the editor.

/// Colour as `#rgb`, `#rrggbb`, `#rrggbbaa`, `rgb(...)`/`rgba(...)` with
/// plain numbers, or a bare keyword such as `red` or `transparent`.
pub fn is_color(v: &str) -> bool {
    let v = v.trim();

    if let Some(hex) = v.strip_prefix('#') {
        return matches!(hex.len(), 3 | 4 | 6 | 8) && hex.chars().all(|c| c.is_ascii_hexdigit());
    }

    let lower = v.to_ascii_lowercase();
    if let Some(args) = lower.strip_prefix("rgba(").or_else(|| lower.strip_prefix("rgb(")) {
        let Some(args) = args.strip_suffix(')') else { return false };
        let parts: Vec<&str> = args.split(',').map(str::trim).collect();
        return matches!(parts.len(), 3 | 4)
            && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit() || c == '.' || c == '%'));
    }

    !v.is_empty() && v.len() <= 24 && v.chars().all(|c| c.is_ascii_alphabetic())
}

/// Comma separated family names, optionally quoted. Letters, digits, space,
/// hyphen and underscore only inside a name.
pub fn is_font_family(v: &str, allow_quotes: bool) -> bool {
    let v = v.trim();
    if v.is_empty() || v.len() > 120 {
        return false;
    }

    v.split(',').all(|name| {
        let name = name.trim();
        let name = if allow_quotes {
            let q = name.chars().next().filter(|c| matches!(c, '"' | '\''));
            match q {
                Some(q) => match name.strip_prefix(q).and_then(|n| n.strip_suffix(q)) {
                    Some(inner) => inner,
                    None => return false,
                },
                None => name,
            }
        } else {
            name
        };
        !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_'))
    })
}

/// Number with an optional unit (px, pt, em, rem, %) or a size keyword.
pub fn is_font_size(v: &str) -> bool {
    const KEYWORDS: [&str; 9] =
        ["xx-small", "x-small", "small", "medium", "large", "x-large", "xx-large", "xxx-large", "smaller"];
    let v = v.trim().to_ascii_lowercase();
    KEYWORDS.contains(&v.as_str()) || v == "larger" || is_length(&v)
}

/// Non-negative length: `12`, `1.5em`, `40px`.
pub fn is_length(v: &str) -> bool {
    let v = v.trim().to_ascii_lowercase();
    let num = v.trim_end_matches(|c: char| c.is_ascii_alphabetic() || c == '%');
    let unit = &v[num.len()..];

    !num.is_empty()
        && num.len() <= 8
        && num.chars().all(|c| c.is_ascii_digit() || c == '.')
        && num.matches('.').count() <= 1
        && matches!(unit, "" | "px" | "pt" | "em" | "rem" | "%")
}

pub fn is_text_align(v: &str) -> bool {
    matches!(v.trim().to_ascii_lowercase().as_str(), "left" | "right" | "center" | "justify" | "start" | "end")
}

#[cfg(test)]
#[path = "css_tests.rs"]
mod tests;
