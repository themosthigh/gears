//! The OAuth client file baked into the binary by `build.rs`.

use yup_oauth2::ApplicationSecret;

/// Raw `credentials.json`, empty when the build found none.
const RAW: &str = include_str!(concat!(env!("OUT_DIR"), "/credentials.json"));

/// Parses the embedded Google "installed app" credentials.
/// `None` when the build had no file or it is not a valid client config.
pub fn secret() -> Option<ApplicationSecret> {
    if RAW.trim().is_empty() {
        return None;
    }

    // NOTE: Google wraps the secret in an `installed` (Desktop) or `web` key.
    let json: serde_json::Value = serde_json::from_str(RAW).ok()?;
    let inner = json.get("installed").or_else(|| json.get("web"))?;
    serde_json::from_value(inner.clone()).ok()
}
