//! To, Cc and Bcc as the composer edits them. Invalid entries are kept so
//! the person can see and fix them, but they block sending.

use super::address::{self, Address};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    To,
    Cc,
    Bcc,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RecipientSet {
    pub to: Vec<Address>,
    pub cc: Vec<Address>,
    pub bcc: Vec<Address>,
}

impl RecipientSet {
    pub fn field(&self, field: Field) -> &Vec<Address> {
        match field {
            Field::To => &self.to,
            Field::Cc => &self.cc,
            Field::Bcc => &self.bcc,
        }
    }

    fn field_mut(&mut self, field: Field) -> &mut Vec<Address> {
        match field {
            Field::To => &mut self.to,
            Field::Cc => &mut self.cc,
            Field::Bcc => &mut self.bcc,
        }
    }

    /// Adds one address unless the field already has it (case-insensitive).
    /// Returns whether it was added.
    pub fn add(&mut self, field: Field, addr: Address) -> bool {
        let list = self.field_mut(field);
        if list.iter().any(|a| a.email.eq_ignore_ascii_case(&addr.email)) {
            return false;
        }
        list.push(addr);
        true
    }

    /// Parses typed or pasted text and adds every entry; returns how many
    /// were new.
    pub fn add_text(&mut self, field: Field, text: &str) -> usize {
        address::parse_list(text).into_iter().filter(|a| self.add(field, a.clone())).count()
    }

    pub fn remove(&mut self, field: Field, email: &str) -> bool {
        let list = self.field_mut(field);
        let before = list.len();
        list.retain(|a| !a.email.eq_ignore_ascii_case(email));
        list.len() != before
    }

    /// Drags a chip from one field to another. When the target already has
    /// the address the source copy is simply dropped.
    pub fn move_to(&mut self, from: Field, to: Field, email: &str) -> bool {
        if from == to {
            return false;
        }
        let Some(pos) = self.field(from).iter().position(|a| a.email.eq_ignore_ascii_case(email)) else {
            return false;
        };
        let addr = self.field_mut(from).remove(pos);
        self.add(to, addr);
        true
    }

    fn all(&self) -> impl Iterator<Item = &Address> {
        self.to.iter().chain(&self.cc).chain(&self.bcc)
    }

    /// True when at least one valid address exists in any field.
    pub fn has_recipient(&self) -> bool {
        self.all().any(Address::is_valid)
    }

    /// Entries the UI should flag.
    pub fn invalid(&self) -> Vec<&Address> {
        self.all().filter(|a| !a.is_valid()).collect()
    }

    /// Sending needs someone to send to and nothing malformed left behind.
    // NOTE: a Bcc-only message is allowed, as in Gmail.
    pub fn can_send(&self) -> bool {
        self.has_recipient() && self.invalid().is_empty()
    }
}

#[cfg(test)]
#[path = "recipients_tests.rs"]
mod tests;
