// DUMMY
//! The yup-oauth2 authenticator and the browser hand-off.

use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;

use tokio::sync::mpsc::UnboundedSender;
use yup_oauth2::authenticator::DefaultAuthenticator;
use yup_oauth2::authenticator_delegate::InstalledFlowDelegate;
use yup_oauth2::{ApplicationSecret, InstalledFlowAuthenticator, InstalledFlowReturnMethod};

use super::storage::SecureStorage;
use super::{AuthError, AuthEvent};

/// Opens the consent URL in the system browser and tells the UI about it.
/// With `events: None` the delegate refuses to prompt, which is how the
/// startup `restore()` guarantees it never opens a browser.
struct BrowserDelegate {
    events: Option<UnboundedSender<AuthEvent>>,
}

impl InstalledFlowDelegate for BrowserDelegate {
    fn present_user_url<'a>(
        &'a self,
        url: &'a str,
        _need_code: bool,
    ) -> Pin<Box<dyn Future<Output = Result<String, String>> + Send + 'a>> {
        Box::pin(async move {
            let Some(tx) = &self.events else {
                return Err("interactive sign-in required".to_string());
            };

            // NOTE: a failure to launch a browser is not fatal; the UI offers
            // the URL as a "Copy link" fallback via the event below.
            let _ = open::that_detached(url);
            let _ = tx.send(AuthEvent::BrowserOpened { url: url.to_string() });

            // HTTPRedirect captures the code on the loopback listener, so no
            // code is pasted back; an empty string is what yup-oauth2 expects.
            Ok(String::new())
        })
    }
}

/// A `credentials.json` supplied at runtime, for development: `$GEARS_CREDENTIALS`,
/// then the config dir, then cwd. `None` when none of them exists.
fn override_path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("GEARS_CREDENTIALS") {
        return Some(PathBuf::from(p));
    }

    let in_config = dirs::config_dir().map(|d| d.join("gears").join("credentials.json"));
    match in_config {
        Some(p) if p.exists() => Some(p),
        _ => Some(PathBuf::from("credentials.json")).filter(|p| p.exists()),
    }
}

/// Runtime override first, then the copy embedded at build time (see `build.rs`).
async fn load_secret() -> Result<ApplicationSecret, AuthError> {
    if let Some(path) = override_path() {
        return yup_oauth2::read_application_secret(&path)
            .await
            .map_err(|e| AuthError::Other(format!("cannot read {}: {e}", path.display())));
    }

    super::embedded::secret().ok_or_else(|| AuthError::Other("no OAuth credentials: build with credentials.json present".into()))
}

/// Builds an authenticator whose tokens go through the given storage.
/// Pass `None` for a silent authenticator that can only refresh.
pub async fn build(
    storage: SecureStorage,
    events: Option<UnboundedSender<AuthEvent>>,
) -> Result<DefaultAuthenticator, AuthError> {
    let secret = load_secret().await?;

    // NOTE: yup-oauth2 11 does not implement PKCE for the installed flow; the
    // client secret from a Desktop-type credential is not truly confidential.
    InstalledFlowAuthenticator::builder(secret, InstalledFlowReturnMethod::HTTPRedirect)
        .with_storage(Box::new(storage))
        .flow_delegate(Box::new(BrowserDelegate { events }))
        .build()
        .await
        .map_err(|e| AuthError::Other(e.to_string()))
}
