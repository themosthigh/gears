use super::*;
use fake::faker::filesystem::en::FileName;
use fake::Fake;

fn generate_sample_paths(count: usize) -> Vec<PathBuf> {
    (0..count).map(|i| PathBuf::from(format!("/tmp/{i}-{}", FileName().fake::<String>()))).collect()
}

/// Largest raw size whose encoded form still fits an empty set.
fn max_fitting() -> u64 {
    let mut size = LIMIT_BYTES * 3 / 4;
    while encoded_size(size) > LIMIT_BYTES {
        size -= 1;
    }
    size
}

#[test]
fn encoded_size_counts_base64_and_overhead() {
    assert_eq!(encoded_size(3), 4 + 2 + PART_OVERHEAD);
    assert_eq!(encoded_size(1), 4 + 2 + PART_OVERHEAD);
    assert!(encoded_size(3_000_000) > 4_000_000);
}

#[test]
fn limit_boundary_is_exact() {
    let p = generate_sample_paths(2);
    let fit = max_fitting();

    let mut set = AttachmentSet::default();
    assert!(set.try_add_sized(&p[0], fit).is_ok());
    assert!(set.encoded_total() <= LIMIT_BYTES);

    let mut over = AttachmentSet::default();
    assert_eq!(over.try_add_sized(&p[1], fit + 1), Err(Reason::TooLarge));
    assert!(over.items.is_empty());
}

#[test]
fn limit_counts_the_encoded_size_not_the_raw_one() {
    // 20 MB raw encodes to about 26.7 MB, which must be refused.
    let mut set = AttachmentSet::default();

    assert_eq!(set.try_add_sized(Path::new("/x/big.bin"), 20 * 1024 * 1024), Err(Reason::TooLarge));
}

#[test]
fn total_accumulates_and_removal_frees_room() {
    let p = generate_sample_paths(3);
    let half = max_fitting() / 2;
    let mut set = AttachmentSet::default();

    set.try_add_sized(&p[0], half - 1000).unwrap();
    set.try_add_sized(&p[1], half - 1000).unwrap();
    assert_eq!(set.try_add_sized(&p[2], half), Err(Reason::TooLarge));

    assert!(set.remove(0).is_some());
    assert!(set.remove(5).is_none());
    assert!(set.try_add_sized(&p[2], half).is_ok());
}

#[test]
fn empty_files_are_refused() {
    assert_eq!(AttachmentSet::default().try_add_sized(Path::new("/x/a.txt"), 0), Err(Reason::Empty));
}

#[test]
fn duplicates_are_added_but_flagged() {
    let mut set = AttachmentSet::default();
    let path = Path::new("/x/a.txt");

    assert_eq!(set.try_add_sized(path, 10).unwrap().flag, None);
    let again = set.try_add_sized(path, 10).unwrap();

    assert_eq!(again.flag, Some(Reason::Duplicate));
    assert_eq!(set.items.len(), 2);
}

#[test]
fn reads_real_files_and_rejects_directories_and_missing() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("report.PDF");
    std::fs::write(&file, b"hello").unwrap();
    let empty = dir.path().join("e.txt");
    std::fs::write(&empty, b"").unwrap();
    let mut set = AttachmentSet::default();

    let added = set.try_add(&file).unwrap();

    assert_eq!(set.items[added.index].mime, "application/pdf");
    assert_eq!(set.items[0].size, 5);
    assert_eq!(set.items[0].name, "report.PDF");
    assert_eq!(set.try_add(dir.path()), Err(Reason::NotAFile));
    assert_eq!(set.try_add(&dir.path().join("nope")), Err(Reason::NotAFile));
    assert_eq!(set.try_add(&empty), Err(Reason::Empty));
}

#[test]
fn hostile_file_names_are_neutralised() {
    let mut set = AttachmentSet::default();
    let path = PathBuf::from("/x/a\"b\r\nBcc: e@x.com.txt");

    set.try_add_sized(&path, 1).unwrap();

    assert!(!set.items[0].name.contains(['"', '\r', '\n']));
    assert_eq!(safe_name(Path::new("/x/\"\"")), "attachment");
}

#[test]
fn unknown_extension_falls_back_to_octet_stream() {
    assert_eq!(guess_mime("noext"), "application/octet-stream");
    assert_eq!(guess_mime("a.PNG"), "image/png");
}

#[test]
fn every_refusal_is_explained_with_the_file_name() {
    for why in [Reason::TooLarge, Reason::Empty, Reason::NotAFile, Reason::Duplicate] {
        assert!(explain("a.pdf", why).starts_with("a.pdf "), "{why:?}");
    }
    assert!(explain("a.pdf", Reason::TooLarge).contains("25 MB"));
}

#[test]
fn add_paths_reports_each_refusal_and_keeps_the_rest() {
    let dir = tempfile::tempdir().unwrap();
    let (good, empty) = (dir.path().join("a.txt"), dir.path().join("b.txt"));
    std::fs::write(&good, b"x").unwrap();
    std::fs::write(&empty, b"").unwrap();
    let mut set = AttachmentSet::default();

    let problems = set.add_paths(&[good.clone(), empty, good, dir.path().join("none")]);

    assert_eq!(set.items.len(), 2, "the duplicate is added with a warning");
    assert_eq!(problems, ["b.txt is empty", "a.txt is already attached", "none is not a file"]);
}
