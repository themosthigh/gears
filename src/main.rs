use async_imap::Client;
use async_std::net::TcpStream;
// use tracing_subscriber::{EnvFilter, fmt, prelude::*};
use reqwest;
use serde_json;
use yup_oauth2::{ApplicationSecret, InstalledFlowAuthenticator, InstalledFlowReturnMethod};

struct OAuth2 {
    user: String,
    access_token: String,
}

impl async_imap::Authenticator for &OAuth2 {
    type Response = String;
    fn process(&mut self, _: &[u8]) -> Self::Response {
        format!(
            "user={}\x01auth=Bearer {}\x01\x01",
            self.user, self.access_token
        )
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // tracing_subscriber::registry()
    //     .with(fmt::layer())
    //     .with(
    //         EnvFilter::try_from_default_env()
    //             .unwrap_or_else(|_| "async_imap=trace,tokio_native_tls=trace".into()),
    //     )
    //     .init();
    //
    // tracing::info!("Starting application with trace logging...");

    let secret: ApplicationSecret = yup_oauth2::read_application_secret("credentials.json").await?;

    let auth = InstalledFlowAuthenticator::builder(secret, InstalledFlowReturnMethod::HTTPRedirect)
        .persist_tokens_to_disk("tokens.json")
        .build()
        .await?;

    // Get access token
    let scopes = &[
        "https://mail.google.com/",
        "https://www.googleapis.com/auth/userinfo.email",
    ];
    let token = auth.token(scopes).await?;
    let access_token = token.token().unwrap();

    // This will contain "email": "user@gmail.com"
    let client_http: reqwest::Client = reqwest::Client::new();
    let response = client_http
        .get("https://oauth2.googleapis.com/tokeninfo")
        .query(&[("access_token", access_token)])
        .send()
        .await?
        .json::<serde_json::Value>()
        .await?;

    let email: &str = response["email"].as_str().unwrap_or("unknown");
    println!("Authenticated as: {}", email);

    // IMAP vendor
    let domain = "imap.gmail.com";
    let port = 993;

    // Connect to the IMAP server
    let tcp_stream = TcpStream::connect((domain, port)).await?;
    let tls_connector = async_native_tls::TlsConnector::new();
    let tls_stream = tls_connector.connect(domain, tcp_stream).await?;
    println!("IMAP connection established");

    // IMAP client
    let mut client = Client::new(tls_stream);
    let _greeting = &client
        .read_response()
        .await?
        .expect("unexpected end of stream, expected greeting");
    println!("Client created");

    let auth_type = "XOAUTH2";
    let authenticator = OAuth2 {
        user: email.to_string(),
        access_token: access_token.to_string(),
    };

    // authenticate
    let mut session = client
        .authenticate(auth_type, &authenticator)
        .await
        .map_err(|e| format!("Authentication failed : {:?}", e))
        .unwrap();
    println!("Session established");

    // Fetch Data
    session.select("INBOX").await?;
    println!("INBOX selected");

    // fetch 5 messages
    {
        let _messages = session.fetch("1:5", "RFC822").await?;
        println!("5 messages fetched");
    }

    session.logout().await?;

    Ok(())
}
