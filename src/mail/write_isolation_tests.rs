// DUMMY
//! Guard for where mail-changing code may live. STORE / APPEND / COPY / MOVE /
//! EXPUNGE and friends, SMTP and `lettre` are allowed only under the write
//! modules (`imap/write/`, later `smtp/`); every other production file must
//! stay clean. Comments and test code are left out, so documentation can
//! still name the commands.

use std::fs;
use std::path::{Path, PathBuf};

/// Calls to async-imap that write, or give raw access to the connection.
const FORBIDDEN_CALLS: [&str; 20] = [
    ".store(", ".uid_store(", ".expunge(", ".uid_expunge(", ".append(", ".copy(", ".uid_copy(",
    ".mv(", ".uid_mv(", ".create(", ".delete(", ".rename(", ".subscribe(", ".unsubscribe(",
    ".select(", ".select_condstore(", ".close(", ".run_command_untagged(", ".run_command_and_check_ok(",
    ".run_command(",
];

/// IMAP / SMTP command words, matched as whole words in code and strings.
const FORBIDDEN_WORDS: [&str; 14] = [
    "STORE", "EXPUNGE", "APPEND", "COPY", "MOVE", "CREATE", "DELETE", "RENAME", "SUBSCRIBE", "SELECT",
    "SMTP", "smtp", "lettre", "AUTHENTICATE_WRITE",
];

/// Directories (relative to `src/mail`) where writing is the whole point.
// NOTE: add `smtp/` here when the sending module lands (M5).
const WRITE_DIRS: [&str; 2] = ["imap/write/", "smtp/"];

/// Files outside the write directories allowed one raw call, and why: `raw.rs`
/// pipelines the fixed templates handed to it by `session.rs` and `write/`.
const RAW_ALLOWED: [(&str, &str); 1] = [("imap/raw.rs", ".run_command(")];

/// Code without comments and without `#[cfg(test)]` items.
fn production_code(src: &str) -> String {
    let lines: Vec<&str> = src.lines().collect();
    let mut out = String::new();
    let mut i = 0;

    while i < lines.len() {
        let line = lines[i];
        if line.trim() == "#[cfg(test)]" {
            // `mod x;` declarations are one item; an inline module runs to the end.
            let mut j = i + 1;
            while j < lines.len() && lines[j].trim_start().starts_with("#[") {
                j += 1;
            }
            match lines.get(j) {
                Some(item) if item.trim_end().ends_with(';') => {
                    i = j + 1;
                    continue;
                }
                _ => break,
            }
        }
        // A `//` that starts a comment is at the line start or after a space
        // (so `https://` inside a string survives).
        let cut = line.match_indices("//").find(|(k, _)| *k == 0 || line[..*k].ends_with(char::is_whitespace));
        out.push_str(cut.map_or(line, |(k, _)| &line[..k]));
        out.push('\n');
        i += 1;
    }
    out
}

/// Every forbidden thing found in `code` of `file` (a path relative to `src/mail`).
fn violations(file: &str, code: &str) -> Vec<String> {
    if WRITE_DIRS.iter().any(|d| file.starts_with(d)) {
        return Vec::new();
    }
    let mut found = Vec::new();
    for call in FORBIDDEN_CALLS {
        let allowed = RAW_ALLOWED.iter().any(|(f, c)| *f == file && *c == call);
        if !allowed && code.contains(call) {
            found.push(format!("{file}: {call}"));
        }
    }
    for word in code.split(|c: char| !(c.is_alphanumeric() || c == '_')) {
        if FORBIDDEN_WORDS.contains(&word) {
            found.push(format!("{file}: {word}"));
        }
    }
    found
}

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("readable source dir") {
        let path = entry.expect("dir entry").path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn only_the_write_modules_can_write_or_send() {
    let mut files = Vec::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/mail");
    sources(&root, &mut files);
    assert!(files.len() > 10, "the scan found too few files: {files:?}");

    let mut found = Vec::new();
    for path in files {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        // Test files and fixtures are not part of the program.
        if name.ends_with("_tests.rs") || name == "fixtures.rs" {
            continue;
        }
        let rel = path.strip_prefix(&root).expect("under src/mail").to_string_lossy().replace('\\', "/");
        let code = production_code(&fs::read_to_string(&path).expect("readable source"));
        found.extend(violations(&rel, &code));
    }
    assert!(found.is_empty(), "mutating commands outside the write modules: {found:#?}");
}

#[test]
fn no_smtp_crate_is_a_dependency() {
    let manifest = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml")).unwrap();
    for name in ["lettre", "mail-send", "smtp"] {
        assert!(!manifest.contains(name), "{name} found in Cargo.toml");
    }
}

#[test]
fn the_scan_catches_what_it_should() {
    let check = |code: &str| violations("x.rs", &production_code(code));

    assert!(!check("session.store(\"1\", \"+FLAGS (\\Deleted)\").await;").is_empty());
    assert!(!check("let c = \"UID STORE 1 +FLAGS\";").is_empty());
    assert!(!check("session.expunge().await;").is_empty());
    assert!(!check("let c = \"UID COPY 1 Trash\";").is_empty());
    assert!(!check("session.select(\"INBOX\").await;").is_empty());
    assert!(!check("s.run_command(c).await;").is_empty());

    // Comments, test code and look-alike names are fine.
    assert!(check("// call .store( here\nlet a = 1;").is_empty());
    assert!(check("let url = \"https://x.io\"; // DELETE it").is_empty());
    assert!(check("fn real() {}\n#[cfg(test)]\nmod tests {\n    fn t() { s.store(); }\n}\n").is_empty());
    assert!(check("#[cfg(test)]\nmod fixtures;\nlet x = s.examine(\"a\");").is_empty());
    assert!(check("let restore_point = 1; let deleted = 2; BulkAction::DeleteForever;").is_empty());

    // Only the file that needs a raw call may have it.
    assert!(violations("imap/raw.rs", "s.run_command(c)").is_empty());
    assert!(!violations("imap/session.rs", "s.run_command(c)").is_empty());

    // The write directories are the one place mutating commands may live.
    let write = "let c = \"UID STORE 1 +FLAGS.SILENT (\\\\Seen)\"; s.select(\"INBOX\");";
    assert!(violations("imap/write/flags.rs", write).is_empty());
    assert!(violations("smtp/send.rs", "use lettre::Message; // SMTP").is_empty());
    assert!(!violations("imap/flags.rs", write).is_empty());
    assert!(!violations("imap/write_flags.rs", write).is_empty(), "a look-alike name is not the directory");
}
