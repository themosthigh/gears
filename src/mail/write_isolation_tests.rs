// DUMMY
//! Guard for where mail-changing code may live. STORE / APPEND / COPY / MOVE /
//! EXPUNGE and friends are allowed only under `imap/write/`. SMTP and `lettre`
//! are allowed only under `smtp/` and in `compose_build.rs` (which builds the
//! bytes `smtp/` sends). Neither side may name the other's words, so sending
//! can never APPEND to Sent. Every other production file must stay clean.
//! Comments and test code are left out, so documentation can still name the
//! commands.

use std::fs;
use std::path::{Path, PathBuf};

/// Calls to async-imap that write, or give raw access to the connection.
const FORBIDDEN_CALLS: [&str; 20] = [
    ".store(", ".uid_store(", ".expunge(", ".uid_expunge(", ".append(", ".copy(", ".uid_copy(",
    ".mv(", ".uid_mv(", ".create(", ".delete(", ".rename(", ".subscribe(", ".unsubscribe(",
    ".select(", ".select_condstore(", ".close(", ".run_command_untagged(", ".run_command_and_check_ok(",
    ".run_command(",
];

/// IMAP command words, matched as whole words in code and strings.
const IMAP_WORDS: [&str; 11] = [
    "STORE", "EXPUNGE", "APPEND", "COPY", "MOVE", "CREATE", "DELETE", "RENAME", "SUBSCRIBE", "SELECT", "AUTHENTICATE_WRITE",
];

/// Sending words, same matching.
const SMTP_WORDS: [&str; 3] = ["SMTP", "smtp", "lettre"];

/// The one directory (relative to `src/mail`) where IMAP writing may live.
const IMAP_WRITE_DIR: &str = "imap/write/";

/// Where SMTP words may live: the sending directory and the file that builds
/// its bytes. `compose.rs` and `compose_reply.rs` stay plain data and logic.
fn may_send(file: &str) -> bool {
    file.starts_with("smtp/") || file == "compose_build.rs"
}

/// Files outside those places allowed one SMTP word, and why: `mod.rs` has to
/// declare `mod smtp;` and re-export what the rest of the crate uses.
const SMTP_ALLOWED: [(&str, &str); 1] = [("mod.rs", "smtp")];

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
    let imap_ok = file.starts_with(IMAP_WRITE_DIR);
    let mut found = Vec::new();

    for call in FORBIDDEN_CALLS {
        let allowed = imap_ok || RAW_ALLOWED.iter().any(|(f, c)| *f == file && *c == call);
        if !allowed && code.contains(call) {
            found.push(format!("{file}: {call}"));
        }
    }
    for word in code.split(|c: char| !(c.is_alphanumeric() || c == '_')) {
        let smtp_ok = may_send(file) || SMTP_ALLOWED.iter().any(|(f, w)| *f == file && *w == word);
        let bad = (IMAP_WORDS.contains(&word) && !imap_ok) || (SMTP_WORDS.contains(&word) && !smtp_ok);
        if bad {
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
fn only_the_minimal_smtp_crate_is_a_dependency() {
    let manifest = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml")).unwrap();
    for name in ["mail-send", "async-smtp", "samotop"] {
        assert!(!manifest.contains(name), "{name} found in Cargo.toml");
    }

    // lettre is pinned, opts out of its defaults and only gets what sending needs.
    let line = manifest.lines().find(|l| l.starts_with("lettre")).expect("lettre is declared");
    assert!(line.contains("version = \"="), "pin an exact version: {line}");
    assert!(line.contains("default-features = false"), "{line}");
    for extra in ["native-tls", "sendmail", "file-transport", "pool", "hostname"] {
        assert!(!line.contains(extra), "{extra} widens lettre: {line}");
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

    // Sending is confined too: smtp/ and compose_build.rs only, and never mixed with IMAP writes.
    assert!(violations("compose_build.rs", "use lettre::Message; let smtp = 1;").is_empty());
    assert!(!violations("compose.rs", "use lettre::Message;").is_empty());
    assert!(!violations("compose_reply.rs", "let smtp = 1;").is_empty());
    assert!(!violations("imap/write/flags.rs", "use lettre::Message;").is_empty());
    assert!(!violations("imap/mod.rs", "let m = smtp::Mailer;").is_empty());
    assert!(!violations("smtp/mod.rs", "let c = \"UID STORE 1\"; // append to Sent\n s.append(\"Sent\");").is_empty());
    assert!(!violations("smtp/mod.rs", "session.select(\"INBOX\");").is_empty());
    assert!(!violations("compose_build.rs", "let c = \"APPEND\";").is_empty());
    assert!(!violations("smtp_extra.rs", "use lettre::Message;").is_empty(), "a look-alike name is not the directory");

    // The module list may declare the sending module, and nothing else of it.
    assert!(violations("mod.rs", "mod smtp;").is_empty());
    assert!(!violations("mod.rs", "use lettre::Message;").is_empty());
}
