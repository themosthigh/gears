// DUMMY
use super::*;
use std::os::unix::fs::PermissionsExt;

fn token(s: &str) -> TokenInfo {
    TokenInfo {
        access_token: Some(s.into()),
        refresh_token: Some("r".into()),
        expires_at: None,
        id_token: None,
    }
}

async fn access(st: &SecureStorage, scopes: &[&str]) -> Option<String> {
    st.get(scopes).await?.access_token
}

#[tokio::test]
async fn file_fallback_is_private_and_not_plaintext() {
    let dir = tempfile::tempdir().unwrap();
    let st = SecureStorage::file_only(dir.path().join("gears"), None);
    st.set(&["a"], token("SECRET-TOKEN")).await.unwrap();

    for f in ["tokens.enc", "key.bin"] {
        let mode = std::fs::metadata(st.dir.join(f)).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "{f}");
    }
    let dir_mode = std::fs::metadata(&st.dir).unwrap().permissions().mode();
    assert_eq!(dir_mode & 0o777, 0o700);

    let raw = std::fs::read(st.dir.join("tokens.enc")).unwrap();
    assert!(!String::from_utf8_lossy(&raw).contains("SECRET-TOKEN"));
    assert_eq!(access(&st, &["a"]).await.as_deref(), Some("SECRET-TOKEN"));
}

#[tokio::test]
async fn keyed_by_scope_set_ignoring_order() {
    let dir = tempfile::tempdir().unwrap();
    let st = SecureStorage::file_only(dir.path().to_path_buf(), None);
    st.set(&["a", "b"], token("ab")).await.unwrap();
    st.set(&["c"], token("c")).await.unwrap();

    assert_eq!(access(&st, &["b", "a"]).await.as_deref(), Some("ab"));
    assert_eq!(access(&st, &["c"]).await.as_deref(), Some("c"));
    assert!(st.get(&["a"]).await.is_none());
}

#[tokio::test]
async fn accounts_are_isolated_and_removal_keeps_the_others() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().to_path_buf();
    let a = SecureStorage::file_only(p.clone(), Some("a@x.io"));
    let b = SecureStorage::file_only(p.clone(), Some("b@x.io"));
    a.set(&["s"], token("token-a")).await.unwrap();
    b.set(&["s"], token("token-b")).await.unwrap();

    assert_eq!(access(&a, &["s"]).await.as_deref(), Some("token-a"));
    assert_eq!(access(&b, &["s"]).await.as_deref(), Some("token-b"));

    a.wipe();
    assert!(a.get(&["s"]).await.is_none());
    // The shared key must survive so `b` stays readable.
    assert_eq!(access(&b, &["s"]).await.as_deref(), Some("token-b"));

    b.wipe();
    assert!(!p.join("key.bin").exists());
}

#[tokio::test]
async fn legacy_entry_migrates_once() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().to_path_buf();
    let legacy = SecureStorage::file_only(p.clone(), None);
    let acct = SecureStorage::file_only(p, Some("me@x.io"));
    legacy.set(&["s"], token("old")).await.unwrap();

    legacy.move_to(&acct).unwrap();
    assert_eq!(access(&acct, &["s"]).await.as_deref(), Some("old"));
    // A second start finds nothing left to migrate.
    assert!(legacy.get(&["s"]).await.is_none());
}

#[tokio::test]
async fn forgetting_one_scope_set_keeps_the_mail_grant() {
    let dir = tempfile::tempdir().unwrap();
    let st = SecureStorage::file_only(dir.path().to_path_buf(), Some("me@x.io"));
    st.set(&["mail"], token("gmail")).await.unwrap();
    st.set(&["contacts", "email"], token("people")).await.unwrap();

    st.forget(&["email", "contacts"]).unwrap();

    assert!(access(&st, &["contacts", "email"]).await.is_none());
    assert_eq!(access(&st, &["mail"]).await.as_deref(), Some("gmail"));
}
