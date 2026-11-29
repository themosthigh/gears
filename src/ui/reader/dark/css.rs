//! Just enough CSS to find and replace colours in an inline `style` value or
//! a `<style>` body: declaration lists and value tokens. Never evaluates
//! anything and never fails; text it does not understand is kept verbatim.

#[derive(Clone, Debug, PartialEq)]
pub struct Decl {
    /// Lowercase property, empty for a fragment without a colon (kept as is).
    pub prop: String,
    pub value: String,
}

/// Splits on `;` outside quotes and parentheses.
fn split_top(s: &str, sep: char) -> Vec<&str> {
    let (mut out, mut depth, mut quote, mut from) = (vec![], 0i32, None::<char>, 0);

    for (i, ch) in s.char_indices() {
        match (quote, ch) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(ch),
            (None, '(') => depth += 1,
            (None, ')') => depth = (depth - 1).max(0),
            (None, c) if c == sep && depth == 0 => {
                out.push(&s[from..i]);
                from = i + 1;
            }
            _ => {}
        }
    }
    out.push(&s[from..]);
    out
}

pub fn decls(style: &str) -> Vec<Decl> {
    split_top(style, ';')
        .into_iter()
        .filter(|d| !d.trim().is_empty())
        .map(|d| match d.split_once(':') {
            Some((p, v)) => Decl { prop: p.trim().to_ascii_lowercase(), value: v.trim().to_string() },
            None => Decl { prop: String::new(), value: d.trim().to_string() },
        })
        .collect()
}

pub fn join(list: &[Decl]) -> String {
    let one = |d: &Decl| if d.prop.is_empty() { d.value.clone() } else { format!("{}:{}", d.prop, d.value) };
    list.iter().map(one).collect::<Vec<_>>().join(";")
}

/// Byte ranges of the space-separated tokens of a value, parentheses and
/// quotes kept whole (`rgb(1, 2, 3)` is one token).
pub fn tokens(value: &str) -> Vec<(usize, usize)> {
    let (mut out, mut depth, mut quote, mut from) = (vec![], 0i32, None::<char>, None);

    for (i, ch) in value.char_indices() {
        let sep = quote.is_none() && depth == 0 && ch.is_whitespace();
        match (quote, ch) {
            (Some(q), c) if c == q => quote = None,
            (None, '"' | '\'') => quote = Some(ch),
            (None, '(') => depth += 1,
            (None, ')') => depth = (depth - 1).max(0),
            _ => {}
        }
        match (sep, from) {
            (true, Some(f)) => {
                out.push((f, i));
                from = None;
            }
            (false, None) => from = Some(i),
            _ => {}
        }
    }
    if let Some(f) = from {
        out.push((f, value.len()));
    }
    out
}

/// Replaces the first token of `value` for which `f` returns a replacement.
pub fn replace_token(value: &str, mut f: impl FnMut(&str) -> Option<String>) -> Option<String> {
    tokens(value).into_iter().find_map(|(a, b)| {
        let new = f(&value[a..b])?;
        Some(format!("{}{new}{}", &value[..a], &value[b..]))
    })
}

/// Rule bodies of a stylesheet: every `{ ... }` block's declarations, with
/// the text around them. Used for the (rare) `<style>` that survives.
pub fn map_blocks(sheet: &str, mut f: impl FnMut(&mut Vec<Decl>)) -> String {
    let mut out = String::with_capacity(sheet.len());
    let mut rest = sheet;

    while let Some(open) = rest.find('{') {
        let Some(close) = rest[open..].find('}').map(|i| i + open) else { break };
        let mut list = decls(&rest[open + 1..close]);
        let before = list.clone();
        f(&mut list);

        out.push_str(&rest[..=open]);
        if list == before {
            out.push_str(&rest[open + 1..close]);
        } else {
            out.push_str(&join(&list));
        }
        rest = &rest[close..];
    }
    out.push_str(rest);
    out
}

/// Whether a value pulls in an image or gradient (CSS `url(`, `*-gradient(`).
pub fn has_image(value: &str) -> bool {
    let v = value.to_ascii_lowercase();
    v.contains("url(") || v.contains("gradient(") || v.contains("image-set(")
}
