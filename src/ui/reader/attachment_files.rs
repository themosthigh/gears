//! Pure helpers for attachment chips: icon, safe file names, and the
//! private temp file an attachment is opened from.

use std::fs;
use std::io;
use std::path::PathBuf;

use crate::ui::icons;

/// Symbolic icon for a MIME type.
pub fn icon_for(mime: &str) -> &'static str {
    let (kind, sub) = mime.split_once('/').unwrap_or((mime, ""));
    match kind {
        "image" => icons::attachment::IMAGE,
        "audio" => icons::attachment::AUDIO,
        "video" => icons::attachment::VIDEO,
        _ if sub.contains("zip") || sub.contains("tar") || sub.contains("compressed") => icons::attachment::ARCHIVE,
        _ if sub.contains("pdf") || sub.contains("word") || sub.contains("opendocument") || kind == "text" => icons::attachment::DOCUMENT,
        _ => icons::attachment::FILE,
    }
}

/// A file name that is safe to create: no directories, no control or
/// reserved characters, no hidden-file dot, bounded length.
// WARN: attachment names come from the sender; `../../.bashrc` must stay a harmless name.
pub fn safe_name(raw: &str) -> String {
    let last = raw.rsplit(['/', '\\']).next().unwrap_or("");
    let cleaned: String = last.chars().filter(|c| !c.is_control() && !matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|')).collect();
    let cleaned = cleaned.trim().trim_start_matches('.').trim();

    if cleaned.is_empty() {
        return "attachment".to_string();
    }
    cleaned.chars().take(120).collect()
}

/// Writes `bytes` to a fresh private directory and returns the file's path.
/// One directory per call, so two attachments with the same name never clash.
// TODO: remove `gears-attachments-*` from the temp dir on exit; the system
// temp cleaner does it eventually.
pub fn write_temp(name: &str, bytes: &[u8]) -> io::Result<PathBuf> {
    use std::os::unix::fs::DirBuilderExt;

    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
    let dir = std::env::temp_dir().join(format!("gears-attachments-{}-{stamp}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&dir)?;

    let path = dir.join(safe_name(name));
    fs::write(&path, bytes)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use fake::Fake;
    use fake::faker::filesystem::en::FileName;

    use super::*;

    #[test]
    fn names_cannot_escape_or_hide() {
        assert_eq!(safe_name("../../.bashrc"), "bashrc");
        assert_eq!(safe_name("C:\\Users\\x\\evil.exe"), "evil.exe");
        assert_eq!(safe_name("/etc/passwd"), "passwd");
        assert_eq!(safe_name("a\u{0}b\nc.txt"), "abc.txt");
        assert_eq!(safe_name("..."), "attachment");
        assert_eq!(safe_name(""), "attachment");
        assert_eq!(safe_name(&"x".repeat(500)).chars().count(), 120);
    }

    #[test]
    fn ordinary_names_are_kept() {
        let name: String = FileName().fake();
        assert_eq!(safe_name(&name), name);
    }

    #[test]
    fn icons_follow_the_kind() {
        assert_eq!(icon_for("image/png"), icons::attachment::IMAGE);
        assert_eq!(icon_for("application/pdf"), icons::attachment::DOCUMENT);
        assert_eq!(icon_for("application/zip"), icons::attachment::ARCHIVE);
        assert_eq!(icon_for("application/octet-stream"), icons::attachment::FILE);
    }

    #[test]
    fn temp_files_are_private_and_never_overwrite_each_other() {
        let a = write_temp("../report.pdf", b"one").unwrap();
        let b = write_temp("report.pdf", b"two").unwrap();

        assert_ne!(a, b);
        assert_eq!(std::fs::read(&a).unwrap(), b"one");
        assert_eq!(a.file_name().unwrap(), "report.pdf");
        for p in [a, b] {
            let dir = p.parent().unwrap();
            let mode = std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(dir).unwrap().permissions());
            assert_eq!(mode & 0o777, 0o700);
            std::fs::remove_dir_all(dir).unwrap();
        }
    }
}
