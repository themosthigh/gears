//! Looks up who the signed-in user is.

use serde::Deserialize;

use super::{Account, AuthError};

const USERINFO_URL: &str = "https://openidconnect.googleapis.com/v1/userinfo";

#[derive(Deserialize)]
struct UserInfo {
    email: String,
    name: Option<String>,
    /// URL of the account's own profile photo; delivered under the `profile`
    /// scope the app already holds, and absent for accounts without a photo.
    picture: Option<String>,
}

/// Fetches the account's email and display name.
///
/// NOTE: the token goes in the Authorization header. The old `tokeninfo`
/// endpoint took it as a query parameter, which leaks into proxy and server
/// logs.
pub async fn fetch(access_token: &str) -> Result<Account, AuthError> {
    let info = userinfo(access_token).await?;

    Ok(Account { email: info.email, name: info.name })
}

/// The profile photo URL of the token's own account, if it has one.
pub async fn picture_url(access_token: &str) -> Result<Option<String>, AuthError> {
    Ok(userinfo(access_token).await?.picture)
}

async fn userinfo(access_token: &str) -> Result<UserInfo, AuthError> {
    reqwest::Client::new()
        .get(USERINFO_URL)
        .bearer_auth(access_token)
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| AuthError::Network(e.without_url().to_string()))?
        .json()
        .await
        .map_err(|e| AuthError::Network(e.without_url().to_string()))
}
