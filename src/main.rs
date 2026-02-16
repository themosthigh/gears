use yup_oauth2::{ApplicationSecret, InstalledFlowAuthenticator, InstalledFlowReturnMethod};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let secret: ApplicationSecret = yup_oauth2::read_application_secret("credentials.json").await?;

    let auth = InstalledFlowAuthenticator::builder(secret, InstalledFlowReturnMethod::HTTPRedirect)
        .persist_tokens_to_disk("tokens.json")
        .build()
        .await?;

    // Get access token
    let scopes: &[&str] = &["https://mail.google.com/"];
    let token = auth.token(scopes).await?;
    println!("{:?}", token);
    Ok(())
}
