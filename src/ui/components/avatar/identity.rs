//! Pure text handling behind the avatars: who a sender is, their initials
//! and which palette slot they land on. No GTK in here so it stays testable.

/// A sender split into what is shown and what identifies them.
pub struct Identity {
    /// Display name, possibly empty.
    name: String,

    /// Lowercased address, possibly empty.
    address: String,
}

/// Splits `Name <addr>`, `addr` or `Name` (quotes tolerated) into an identity.
pub fn parse(raw: &str) -> Identity {
    let raw = raw.trim();

    if let (Some(open), true) = (raw.rfind('<'), raw.ends_with('>')) {
        let name = raw[..open].trim().trim_matches('"').trim();
        let address = raw[open + 1..raw.len() - 1].trim();

        return Identity { name: name.to_string(), address: address.to_lowercase() };
    }

    if raw.contains('@') && !raw.contains(char::is_whitespace) {
        return Identity { name: String::new(), address: raw.to_lowercase() };
    }

    Identity { name: raw.trim_matches('"').to_string(), address: String::new() }
}

/// Joins a display name and an address into the `Name <addr>` form `parse`
/// reads, so callers holding the two separately feed the resolver one string.
pub fn compose(name: &str, address: &str) -> String {
    match (name.trim().is_empty() || name == address, address.is_empty()) {
        (_, true) => name.to_string(),
        (true, false) => address.to_string(),
        _ => format!("{name} <{address}>"),
    }
}

impl Identity {
    /// Lowercased address; empty when the input had none.
    pub fn address(&self) -> &str {
        &self.address
    }

    /// Up to two uppercase initials; empty when there is nothing to go on.
    pub fn initials(&self) -> String {
        // NOTE: with no display name the local part of the address stands in
        // ("ana.lopez@x.io" gives "AL").
        let source = if self.name.is_empty() { self.address.split('@').next().unwrap_or("") } else { &self.name };

        let words: Vec<&str> = source
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .collect();

        let first = words.first().and_then(|w| w.chars().next());
        let last = if words.len() > 1 { words.last().and_then(|w| w.chars().next()) } else { None };

        first.into_iter().chain(last).flat_map(char::to_uppercase).collect()
    }

    /// Palette slot in `1..=count`, stable across runs and spellings.
    pub fn color_index(&self, count: u32) -> u32 {
        // NOTE: the address wins so "Ana <a@x.io>" and "a@x.io" match; names
        // are only the key when no address is known. FNV-1a, because std's
        // hasher is allowed to change between releases.
        let key = if self.address.is_empty() { self.name.to_lowercase() } else { self.address.clone() };

        let hash = key
            .bytes()
            .fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));

        (hash % u64::from(count)) as u32 + 1
    }
}
