//! Fetches one remote image for a message, only after the user allowed it.
//! Built to be the least informative request that still works: https only,
//! no cookies, no Referer, a generic user agent, capped in time and size,
//! and never towards the local machine or network (SSRF).

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;

use reqwest::Url;

pub const MAX_BYTES: usize = 10 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(10);
const MAX_REDIRECTS: usize = 3;
/// NOTE: deliberately generic; a distinctive agent would fingerprint Gears users.
const USER_AGENT: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko)";

#[derive(Debug, PartialEq)]
pub struct Image {
    pub bytes: Vec<u8>,
    pub mime: String,
}

fn v4_is_public(ip: Ipv4Addr) -> bool {
    let o = ip.octets();
    let carrier_nat = o[0] == 100 && (64..128).contains(&o[1]);
    !(ip.is_private() || ip.is_loopback() || ip.is_link_local() || ip.is_unspecified() || ip.is_broadcast()
        || ip.is_multicast() || ip.is_documentation() || carrier_nat || o[0] == 0)
}

/// False for every address that is not a normal public host: loopback,
/// private, link-local, carrier NAT, multicast, unique-local and the like.
pub fn is_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4_is_public(v4),
        IpAddr::V6(v6) => {
            // An IPv4 address in disguise must pass the IPv4 rules.
            if let Some(v4) = v6.to_ipv4_mapped() {
                return v4_is_public(v4);
            }
            let seg = v6.segments();
            let unique_local = seg[0] & 0xfe00 == 0xfc00;
            let link_local = seg[0] & 0xffc0 == 0xfe80;
            !(v6.is_loopback() || v6.is_unspecified() || v6.is_multicast() || unique_local || link_local)
        }
    }
}

/// Parses and vets a URL before any connection is made.
pub fn validate_url(raw: &str) -> Result<Url, String> {
    let url = Url::parse(raw).map_err(|_| "not a URL".to_string())?;
    if url.scheme() != "https" {
        return Err("only https images are loaded".into());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("URLs with credentials are refused".into());
    }
    if url.port().is_some_and(|p| p != 443) {
        return Err("only the standard https port is used".into());
    }
    match url.host() {
        None => Err("no host".into()),
        Some(url::Host::Domain(d)) if d.eq_ignore_ascii_case("localhost") || d.ends_with(".local") => Err("local host".into()),
        Some(url::Host::Ipv4(ip)) if !v4_is_public(ip) => Err("private address".into()),
        Some(url::Host::Ipv6(ip)) if !is_public_ip(IpAddr::V6(ip)) => Err("private address".into()),
        Some(_) => Ok(url),
    }
}

/// Rejects a response that is not an image or announces too many bytes.
/// SVG is refused: it is a document, not a picture.
pub fn check_response(status: u16, content_type: Option<&str>, length: Option<u64>) -> Result<String, String> {
    if !(200..300).contains(&status) {
        return Err(format!("the server answered {status}"));
    }
    let mime = content_type.unwrap_or("").split(';').next().unwrap_or("").trim().to_ascii_lowercase();
    if !mime.starts_with("image/") || mime.contains("svg") {
        return Err("not an image".into());
    }
    if length.is_some_and(|l| l > MAX_BYTES as u64) {
        return Err("image too large".into());
    }
    Ok(mime)
}

/// Resolves `url`'s host and returns the address to pin the connection to,
/// or an error if any answer is not public (DNS rebinding included).
async fn resolve_public(url: &Url) -> Result<Option<(String, SocketAddr)>, String> {
    let Some(url::Host::Domain(host)) = url.host() else { return Ok(None) };
    let addrs: Vec<SocketAddr> = tokio::net::lookup_host((host, 443)).await.map_err(|e| e.to_string())?.collect();
    if addrs.is_empty() || addrs.iter().any(|a| !is_public_ip(a.ip())) {
        return Err("resolves to a private address".into());
    }
    Ok(Some((host.to_string(), addrs[0])))
}

/// One image, following at most [`MAX_REDIRECTS`] redirects; every hop is
/// vetted again from scratch.
pub async fn fetch(raw: &str) -> Result<Image, String> {
    let mut url = validate_url(raw)?;

    for _ in 0..=MAX_REDIRECTS {
        let mut client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .user_agent(USER_AGENT)
            .timeout(TIMEOUT);
        // The connection goes to the address that was just checked, so a
        // second DNS answer cannot point it elsewhere.
        if let Some((host, addr)) = resolve_public(&url).await? {
            client = client.resolve(&host, addr);
        }

        let mut resp = client
            .build()
            .map_err(|e| e.to_string())?
            .get(url.clone())
            .header("Accept", "image/*")
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if resp.status().is_redirection() {
            let next = resp.headers().get("location").and_then(|v| v.to_str().ok()).ok_or("redirect without target")?;
            url = validate_url(url.join(next).map_err(|e| e.to_string())?.as_str())?;
            continue;
        }

        let ctype = resp.headers().get("content-type").and_then(|v| v.to_str().ok());
        let mime = check_response(resp.status().as_u16(), ctype, resp.content_length())?;

        let mut bytes = Vec::new();
        while let Some(chunk) = resp.chunk().await.map_err(|e| e.to_string())? {
            if bytes.len() + chunk.len() > MAX_BYTES {
                return Err("image too large".into());
            }
            bytes.extend_from_slice(&chunk);
        }
        return Ok(Image { bytes, mime });
    }
    Err("too many redirects".into())
}

#[cfg(test)]
#[path = "remote_image_tests.rs"]
mod tests;
