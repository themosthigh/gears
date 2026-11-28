use super::*;

#[test]
fn auth_refusals_ask_for_a_new_token() {
    for code in ["530", "534", "535"] {
        assert_eq!(classify(Some(code), true, false), MailError::AuthExpired, "{code}");
    }
}

#[test]
fn other_answers_keep_only_their_code() {
    let refused = classify(Some("550"), true, false);
    assert_eq!(refused, MailError::Protocol("the server refused the message (550)".into()));
    assert!(MailError::Network(String::new()).is_retryable() && !refused.is_retryable());
    assert!(matches!(classify(Some("421"), false, true), MailError::Network(_)));
    assert_eq!(classify(None, false, false), MailError::Network("could not reach the mail server".into()));
}
