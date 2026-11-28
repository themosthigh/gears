//! Mail addresses as typed by a person: parsing lists, validating and
//! de-duplicating. Parsing never drops input; entries that are not valid
//! stay in the list so the UI can show them and block sending.

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Address {
    pub name: String,
    pub email: String,
}

impl Address {
    pub fn new(name: &str, email: &str) -> Self {
        Self { name: clean_name(name), email: email.trim().to_string() }
    }

    pub fn is_valid(&self) -> bool {
        is_valid(&self.email)
    }

    /// Header form: `"Name" <a@b>` or the bare address. Quotes and
    /// backslashes in the name are escaped.
    // WARN: only call for valid addresses; an invalid one could carry
    // characters that do not belong in a header.
    pub fn display(&self) -> String {
        if self.name.is_empty() {
            return self.email.clone();
        }
        let name = self.name.replace('\\', "\\\\").replace('"', "\\\"");
        format!("\"{name}\" <{}>", self.email)
    }
}

/// Drops control characters (CR, LF, NUL...) so a name can never break out
/// of a header line, and trims.
fn clean_name(name: &str) -> String {
    name.chars().filter(|c| !c.is_control()).collect::<String>().trim().to_string()
}

/// Strict ASCII check: dot-atom local part (max 64) and a dotted domain of
/// letter/digit/hyphen labels (max 254 overall). No quoted local parts and
/// no IDN; those are rejected rather than risk header trouble.
// TODO: accept internationalised domains once the sender can punycode them.
pub fn is_valid(email: &str) -> bool {
    let Some((local, domain)) = email.split_once('@') else { return false };
    if email.len() > 254 || local.is_empty() || local.len() > 64 || domain.contains('@') {
        return false;
    }

    let atext = |c: char| c.is_ascii_alphanumeric() || "!#$%&'*+/=?^_`{|}~-".contains(c);
    let local_ok = local.split('.').all(|part| !part.is_empty() && part.chars().all(atext));

    let labels: Vec<&str> = domain.split('.').collect();
    let domain_ok = labels.len() >= 2
        && labels.iter().all(|l| {
            !l.is_empty()
                && l.len() <= 63
                && !l.starts_with('-')
                && !l.ends_with('-')
                && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        });

    local_ok && domain_ok
}

/// Splits `text` on commas, semicolons and line breaks that sit outside
/// quotes and angle brackets, then parses each piece.
pub fn parse_list(text: &str) -> Vec<Address> {
    let mut pieces = Vec::new();
    let (mut cur, mut quoted, mut angle, mut escaped) = (String::new(), false, false, false);

    for c in text.chars() {
        if escaped {
            escaped = false;
        } else if quoted && c == '\\' {
            escaped = true;
        } else if c == '"' {
            quoted = !quoted;
        } else if !quoted && c == '<' {
            angle = true;
        } else if !quoted && c == '>' {
            angle = false;
        } else if !quoted && !angle && matches!(c, ',' | ';' | '\n' | '\r') {
            pieces.push(std::mem::take(&mut cur));
            continue;
        } else if (c == '\n' || c == '\r') && (quoted || angle) {
            // NOTE: a line break inside quotes or brackets is still a break;
            // never let it reach a header, so treat it as a separator.
            pieces.push(std::mem::take(&mut cur));
            quoted = false;
            angle = false;
            continue;
        }
        cur.push(c);
    }
    pieces.push(cur);

    pieces.iter().filter_map(|p| parse_one(p)).collect()
}

/// One entry: `Name <a@b>`, `"Quoted, Name" <a@b>`, `<a@b>` or `a@b`.
fn parse_one(piece: &str) -> Option<Address> {
    let piece = piece.trim();
    if piece.is_empty() {
        return None;
    }

    if let (Some(open), Some(close)) = (piece.rfind('<'), piece.rfind('>'))
        && open < close
    {
        let name = unquote(piece[..open].trim());
        return Some(Address::new(&name, &piece[open + 1..close]));
    }

    Some(Address::new("", &unquote(piece)))
}

/// Removes surrounding quotes and resolves backslash escapes.
fn unquote(s: &str) -> String {
    let inner = s.strip_prefix('"').map(|r| r.strip_suffix('"').unwrap_or(r)).unwrap_or(s);
    let mut out = String::new();
    let mut esc = false;

    for c in inner.chars() {
        if !esc && c == '\\' {
            esc = true;
        } else {
            out.push(c);
            esc = false;
        }
    }

    out
}

/// Removes repeats by case-insensitive email, keeping the first position
/// and borrowing a later name when the first had none.
pub fn dedupe(list: Vec<Address>) -> Vec<Address> {
    let mut out: Vec<Address> = Vec::new();

    for a in list {
        match out.iter_mut().find(|o| o.email.eq_ignore_ascii_case(&a.email)) {
            Some(existing) if existing.name.is_empty() => existing.name = a.name,
            Some(_) => {}
            None => out.push(a),
        }
    }

    out
}

#[cfg(test)]
#[path = "address_tests.rs"]
pub(crate) mod tests;
