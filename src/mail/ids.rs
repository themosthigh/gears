// DUMMY
//! Ids of messages in the UI.

/// Id of a message in the UI: the mailbox it was listed in and its UID.
/// The UID alone is not enough: UIDs only mean something inside one mailbox.
pub fn message_id(mailbox: &str, uid: u32) -> String {
    format!("{mailbox}#{uid}")
}

/// Splits a [`message_id`]; `None` for anything else.
pub fn split_id(id: &str) -> Option<(&str, u32)> {
    let (mailbox, uid) = id.rsplit_once('#')?;
    Some((mailbox, uid.parse().ok().filter(|u| *u != 0)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_round_trip_even_with_a_hash_in_the_name() {
        let id = message_id("Label #1", 42);
        assert_eq!(split_id(&id), Some(("Label #1", 42)));
        assert_eq!(split_id("nope"), None);
        assert_eq!(split_id("INBOX#0"), None);
    }
}
