//! What a new composer window starts with for each kind of message: the
//! subject, who it goes to and the quoted original. Pure, over small input
//! structs, so it does not depend on the mail source.

use super::address::{self, Address};
use super::quote::{self, Quoted};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComposeKind {
    New,
    Reply,
    ReplyAll,
    Forward,
}

/// The message being answered or forwarded.
#[derive(Debug, Clone, Default)]
pub struct Original {
    pub from: Address,
    pub reply_to: Option<Address>,
    pub to: Vec<Address>,
    pub cc: Vec<Address>,
    pub subject: String,
    /// Already formatted for display.
    pub date: String,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Prefill {
    pub subject: String,
    pub to: Vec<Address>,
    pub cc: Vec<Address>,
    /// Escaped HTML, ready for the editor after sanitizing.
    pub quote_html: String,
}

/// Builds the starting state. `me` is the sending account's address.
pub fn prefill(kind: ComposeKind, original: Option<&Original>, me: &Address) -> Prefill {
    let Some(o) = original.filter(|_| kind != ComposeKind::New) else { return Prefill::default() };

    let quoted = Quoted {
        from_name: o.from.name.clone(),
        from_email: o.from.email.clone(),
        date: o.date.clone(),
        subject: o.subject.clone(),
        to: o.to.iter().map(Address::display).collect::<Vec<_>>().join(", "),
        text: o.text.clone(),
    };

    match kind {
        ComposeKind::Forward => Prefill { subject: subject_for(kind, &o.subject), quote_html: quote::forward_block(&quoted), ..Default::default() },
        ComposeKind::Reply => Prefill {
            subject: subject_for(kind, &o.subject),
            to: reply_target(o, me),
            quote_html: quote::reply_block(&quoted),
            ..Default::default()
        },
        _ => {
            let mut to = reply_target(o, me);
            to.extend(o.to.iter().cloned());
            let to = without_me(address::dedupe(to), me);

            // NOTE: someone already in To is not repeated in Cc.
            let cc: Vec<Address> = without_me(address::dedupe(o.cc.clone()), me)
                .into_iter()
                .filter(|c| !to.iter().any(|t| t.email.eq_ignore_ascii_case(&c.email)))
                .collect();

            Prefill { subject: subject_for(kind, &o.subject), to, cc, quote_html: quote::reply_block(&quoted) }
        }
    }
}

/// Who a plain reply goes to: Reply-To, else the sender. Answering a
/// message I sent goes to its recipients instead, not back to me.
fn reply_target(o: &Original, me: &Address) -> Vec<Address> {
    if o.from.email.eq_ignore_ascii_case(&me.email) {
        return without_me(address::dedupe(o.to.clone()), me);
    }
    vec![o.reply_to.clone().filter(|r| !r.email.is_empty()).unwrap_or_else(|| o.from.clone())]
}

fn without_me(list: Vec<Address>, me: &Address) -> Vec<Address> {
    list.into_iter().filter(|a| !a.email.eq_ignore_ascii_case(&me.email)).collect()
}

/// True when `subject` already starts with one of `prefixes` (any case,
/// optional space before the colon).
fn has_prefix(subject: &str, prefixes: &[&str]) -> bool {
    let lower = subject.trim_start().to_ascii_lowercase();
    prefixes.iter().any(|p| lower.strip_prefix(p).is_some_and(|r| r.trim_start().starts_with(':')))
}

/// Adds `Re: ` or `Fwd: ` once. Control characters become spaces so a
/// subject can never carry a header break.
pub fn subject_for(kind: ComposeKind, subject: &str) -> String {
    let s: String = subject.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let s = s.trim();

    match kind {
        ComposeKind::Reply | ComposeKind::ReplyAll if !has_prefix(s, &["re"]) => format!("Re: {s}"),
        ComposeKind::Forward if !has_prefix(s, &["fwd", "fw"]) => format!("Fwd: {s}"),
        _ => s.to_string(),
    }
}

#[cfg(test)]
#[path = "body_tests.rs"]
mod tests;
