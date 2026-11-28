// DUMMY
use super::*;
use async_imap::error::Error as E;

#[test]
fn io_and_lost_connections_are_network_problems() {
    let io = E::Io(std::io::Error::other("reset"));
    assert!(matches!(from_imap(io), MailError::Network(_)));
    assert!(matches!(from_imap(E::ConnectionLost), MailError::Network(_)));
}

#[test]
fn server_refusals_are_classified() {
    assert_eq!(from_imap(E::No("[AUTHENTICATIONFAILED] Invalid credentials (Failure)".into())), MailError::AuthExpired);
    assert_eq!(from_imap(E::No("[NONEXISTENT] Unknown Mailbox: Nope (Failure)".into())), MailError::NotFound);
    assert!(matches!(from_imap(E::Bad("Could not parse command".into())), MailError::Protocol(_)));
}

#[test]
fn sign_in_failures_ask_to_sign_in_again() {
    assert_eq!(from_auth(AuthError::Denied), MailError::AuthExpired);
    assert_eq!(from_auth(AuthError::Other("x".into())), MailError::AuthExpired);
    assert!(matches!(from_auth(AuthError::Network("down".into())), MailError::Network(_)));
}
