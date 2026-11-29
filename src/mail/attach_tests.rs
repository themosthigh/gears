use super::*;
use crate::mail::compose_samples_tests::*;

fn on_disk(dir: &std::path::Path, name: &str, bytes: &[u8]) -> OutFile {
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    OutFile { path, name: name.into(), mime: "application/octet-stream".into(), bytes: Vec::new() }
}

#[test]
fn files_are_read_at_send_time_and_names_cleaned() {
    let dir = tempfile::tempdir().unwrap();
    let mut f = on_disk(dir.path(), "a.txt", b"hello");
    f.name = "../x\"\r\n.txt".into();

    read_all(std::slice::from_mut(&mut f)).unwrap();

    assert_eq!(f.bytes, b"hello");
    assert_eq!(f.name, "x.txt");
}

#[test]
fn a_file_that_vanished_is_refused_with_nothing_read() {
    let dir = tempfile::tempdir().unwrap();
    let mut f = on_disk(dir.path(), "gone.txt", b"x");
    std::fs::remove_file(&f.path).unwrap();
    assert_eq!(read_all(std::slice::from_mut(&mut f)), Err(MailError::Invalid("an attachment could not be read")));
}

#[test]
fn a_file_emptied_or_replaced_by_a_directory_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let mut empty = on_disk(dir.path(), "e.txt", b"");
    assert!(read_all(std::slice::from_mut(&mut empty)).is_err());

    let sub = dir.path().join("sub");
    std::fs::create_dir(&sub).unwrap();
    let mut d = OutFile { path: sub, name: "sub".into(), ..Default::default() };
    assert!(read_all(std::slice::from_mut(&mut d)).is_err());
}

#[test]
fn a_file_that_grew_past_the_cap_is_refused_while_reading() {
    let dir = tempfile::tempdir().unwrap();
    // One byte more than any encoded message may hold once base64-expanded.
    let big = vec![7u8; (RAW_CAP + 10) as usize];
    let mut f = on_disk(dir.path(), "big.bin", &big);

    assert_eq!(read_all(std::slice::from_mut(&mut f)), Err(MailError::Invalid("the attachments are too large")));
    assert!(f.bytes.is_empty(), "nothing is kept of a refused file");
}

#[test]
fn several_files_together_are_capped_on_their_encoded_size() {
    let dir = tempfile::tempdir().unwrap();
    // Each fits alone (10 MB raw ~ 13.3 MB encoded); three do not fit together.
    let chunk = vec![1u8; 10 * 1024 * 1024];
    let mut files: Vec<OutFile> = (0..3).map(|n| on_disk(dir.path(), &format!("{n}.bin"), &chunk)).collect();

    assert_eq!(read_all(&mut files), Err(MailError::Invalid("the attachments are too large")));
    assert!(read_all(&mut files[..1]).is_ok());
}

#[test]
fn already_loaded_files_are_not_read_again() {
    let mut rng = generate_sample_rng(70);
    let mut f = generate_sample_file(&mut rng);
    let before = f.clone();

    read_all(std::slice::from_mut(&mut f)).unwrap();
    assert_eq!(f, before, "its path does not even exist");
}

#[tokio::test]
async fn load_returns_a_copy_and_leaves_the_original_unread() {
    let dir = tempfile::tempdir().unwrap();
    let out = Outgoing { attachments: vec![on_disk(dir.path(), "a.txt", b"hi")], ..Default::default() };

    let loaded = load(&out).await.unwrap();

    assert_eq!(loaded.attachments[0].bytes, b"hi");
    assert!(out.attachments[0].bytes.is_empty());
}

#[test]
fn out_files_carry_name_type_and_path_but_no_bytes() {
    let items = vec![Attached { path: "/x/a.pdf".into(), name: "a.pdf".into(), mime: "application/pdf".into(), size: 9 }];
    assert_eq!(out_files(&items), [OutFile { path: "/x/a.pdf".into(), name: "a.pdf".into(), mime: "application/pdf".into(), bytes: vec![] }]);
}
