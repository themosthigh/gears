use fake::Fake;
use fake::faker::internet::en::DomainSuffix;

use super::*;

fn generate_sample_domain() -> String {
    let suffix: String = DomainSuffix().fake();
    format!("images.example.{suffix}")
}

#[test]
fn private_and_special_addresses_are_not_public() {
    for ip in [
        "127.0.0.1", "10.1.2.3", "172.16.0.9", "192.168.1.1", "169.254.169.254", "0.0.0.0", "100.64.0.1",
        "224.0.0.1", "255.255.255.255", "::1", "::", "fe80::1", "fc00::1", "fd12::1", "::ffff:127.0.0.1", "::ffff:10.0.0.1",
    ] {
        assert!(!is_public_ip(ip.parse().unwrap()), "{ip}");
    }
}

#[test]
fn ordinary_addresses_are_public() {
    for ip in ["8.8.8.8", "93.184.216.34", "2606:4700:4700::1111", "::ffff:8.8.8.8"] {
        assert!(is_public_ip(ip.parse().unwrap()), "{ip}");
    }
}

#[test]
fn only_plain_https_urls_pass() {
    let host = generate_sample_domain();
    assert!(validate_url(&format!("https://{host}/a.png?x=1")).is_ok());
    assert!(validate_url(&format!("https://{host}:443/a.png")).is_ok());

    for bad in [
        format!("http://{host}/a.png"),
        format!("ftp://{host}/a.png"),
        format!("https://user:pw@{host}/a.png"),
        format!("https://{host}:8443/a.png"),
        "https://localhost/a.png".to_string(),
        "https://printer.local/a.png".to_string(),
        "https://127.0.0.1/a.png".to_string(),
        "https://192.168.0.10/a.png".to_string(),
        "https://[::1]/a.png".to_string(),
        "file:///etc/passwd".to_string(),
        "not a url".to_string(),
    ] {
        assert!(validate_url(&bad).is_err(), "{bad}");
    }
}

#[test]
fn only_small_images_are_accepted() {
    assert_eq!(check_response(200, Some("image/png"), Some(1000)), Ok("image/png".into()));
    assert_eq!(check_response(200, Some("IMAGE/JPEG; charset=x"), None), Ok("image/jpeg".into()));

    assert!(check_response(404, Some("image/png"), None).is_err());
    assert!(check_response(200, Some("text/html"), None).is_err());
    assert!(check_response(200, None, None).is_err());
    assert!(check_response(200, Some("image/svg+xml"), None).is_err());
    assert!(check_response(200, Some("image/png"), Some(MAX_BYTES as u64 + 1)).is_err());
    assert!(check_response(200, Some("image/png"), Some(MAX_BYTES as u64)).is_ok());
}

#[tokio::test]
async fn fetch_refuses_private_targets_before_connecting() {
    for url in ["https://127.0.0.1/a.png", "https://localhost/a.png", "http://example.com/a.png"] {
        assert!(fetch(url).await.is_err(), "{url}");
    }
}
