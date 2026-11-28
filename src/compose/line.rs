//! The one-line recipient field of the inline reply: text typed (or
//! prefilled) is parsed and validated here, and sorted back into To and Cc.

use super::address::{self, Address};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LineError {
    /// Nobody is named.
    Empty,
    /// The first entry that is not a valid address, as typed.
    Invalid(String),
}

/// The line shown for a reply: To first, then Cc, comma separated.
pub fn show(to: &[String], cc: &[String]) -> String {
    to.iter().chain(cc).cloned().collect::<Vec<_>>().join(", ")
}

/// Parses `text` into bare addresses, keeping those that were Cc in `cc`
/// there, and everything else in To. Duplicates are dropped.
// NOTE: a name part (`Ana <a@x.io>`) is accepted but only the address is
// kept, which is what the envelope and the reply headers use.
pub fn parse(text: &str, cc: &[String]) -> Result<(Vec<String>, Vec<String>), LineError> {
    let list: Vec<Address> = address::dedupe(address::parse_list(text));
    if list.is_empty() {
        return Err(LineError::Empty);
    }
    if let Some(bad) = list.iter().find(|a| !a.is_valid()) {
        return Err(LineError::Invalid(bad.email.clone()));
    }

    let (mut to_out, mut cc_out) = (Vec::new(), Vec::new());
    for a in list {
        let was_cc = cc.iter().any(|c| c.eq_ignore_ascii_case(&a.email));
        if was_cc { cc_out.push(a.email) } else { to_out.push(a.email) }
    }
    // A line made only of former Cc addresses still needs someone in To.
    if to_out.is_empty() {
        to_out = std::mem::take(&mut cc_out);
    }
    Ok((to_out, cc_out))
}

#[cfg(test)]
#[path = "line_tests.rs"]
mod tests;
