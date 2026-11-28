// DUMMY
//! IMAP access to Gmail over XOAUTH2.
//!
//! NOTE: not wired into the UI yet; it keeps the behaviour of the original
//! one-shot CLI so the mailbox view can pick it up later.

use async_imap::Client;
use async_std::net::TcpStream;

use crate::auth::Account;

const IMAP_DOMAIN: &str = "imap.gmail.com";
const IMAP_PORT: u16 = 993;

/// SASL XOAUTH2 credentials. Built per connection from a fresh access token.
struct OAuth2<'a> {
    user: &'a str,
    access_token: &'a str,
}

impl async_imap::Authenticator for &OAuth2<'_> {
    type Response = String;
    fn process(&mut self, _: &[u8]) -> Self::Response {
        format!(
            "user={}\x01auth=Bearer {}\x01\x01",
            self.user, self.access_token
        )
    }
}

/// Connects, authenticates and fetches the first five INBOX messages.
/// TODO: return the messages instead of discarding them once the UI needs them.
#[allow(dead_code)]
pub async fn fetch_inbox(account: &Account, token: &str) -> anyhow::Result<()> {
    let tcp_stream = TcpStream::connect((IMAP_DOMAIN, IMAP_PORT)).await?;
    let tls_stream = async_native_tls::TlsConnector::new()
        .connect(IMAP_DOMAIN, tcp_stream)
        .await?;

    // The server speaks first; the greeting must be consumed before AUTHENTICATE.
    let mut client = Client::new(tls_stream);
    client
        .read_response()
        .await?
        .ok_or_else(|| anyhow::anyhow!("unexpected end of stream, expected greeting"))?;

    let creds = OAuth2 { user: &account.email, access_token: token };
    let mut session = client
        .authenticate("XOAUTH2", &creds)
        .await
        .map_err(|(e, _)| anyhow::anyhow!("Authentication failed: {e:?}"))?;

    session.select("INBOX").await?;

    // Scoped so the fetch stream's borrow of `session` ends before logout.
    {
        let _messages = session.fetch("1:5", "RFC822").await?;
    }

    session.logout().await?;
    Ok(())
}
