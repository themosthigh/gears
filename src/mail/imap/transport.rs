// DUMMY
//! TCP + TLS + XOAUTH2 to imap.gmail.com. Nothing here sends mail commands;
//! the result is wrapped by [`super::session::ReadOnlySession`] straight away.

use async_imap::Client;
use async_std::net::TcpStream;
use secrecy::ExposeSecret;

use super::errors;
use crate::auth::{self, Account};
use crate::mail::MailError;

const IMAP_DOMAIN: &str = "imap.gmail.com";
const IMAP_PORT: u16 = 993;

pub type Tls = async_native_tls::TlsStream<TcpStream>;
pub type RawSession = async_imap::Session<Tls>;

/// SASL XOAUTH2 credentials. Built per connection from a fresh access token.
// NOTE: no `Debug`, so the token cannot end up in a log by accident.
struct OAuth2<'a> {
    user: &'a str,
    access_token: &'a str,
}

impl async_imap::Authenticator for &OAuth2<'_> {
    type Response = String;
    fn process(&mut self, _: &[u8]) -> Self::Response {
        format!("user={}\x01auth=Bearer {}\x01\x01", self.user, self.access_token)
    }
}

/// Opens an authenticated session with a fresh (refreshed if needed) token.
pub async fn connect(account: &Account) -> Result<RawSession, MailError> {
    let token = auth::access_token(account).await.map_err(errors::from_auth)?;

    let net = |e: &dyn std::fmt::Display| MailError::Network(e.to_string());
    let tcp = TcpStream::connect((IMAP_DOMAIN, IMAP_PORT)).await.map_err(|e| net(&e))?;
    let tls = async_native_tls::TlsConnector::new().connect(IMAP_DOMAIN, tcp).await.map_err(|e| net(&e))?;

    // The server speaks first; the greeting must be consumed before AUTHENTICATE.
    let mut client = Client::new(tls);
    client
        .read_response()
        .await
        .map_err(|e| net(&e))?
        .ok_or_else(|| MailError::Network("the server closed the connection".into()))?;

    let creds = OAuth2 { user: &account.email, access_token: token.expose_secret() };
    client.authenticate("XOAUTH2", &creds).await.map_err(|(e, _)| match e {
        async_imap::error::Error::Io(_) | async_imap::error::Error::ConnectionLost => errors::from_imap(e),
        // Any other refusal while authenticating means the token was not accepted.
        _ => MailError::AuthExpired,
    })
}
