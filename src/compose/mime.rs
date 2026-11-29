//! What a file is called and typed on its way out: a name that is safe in a
//! `filename=` parameter and a MIME guess from the extension. Pure; the one
//! table lives here so the UI chips and the message builder agree.

/// Longest name kept, in characters; mail clients and file systems truncate
/// or choke on more.
const NAME_LIMIT: usize = 120;

/// Name used when nothing usable is left of the original.
const FALLBACK: &str = "attachment";

/// The last path component of `raw` without anything that could end a header
/// value or fake the type of the file.
// WARN: the raw name comes from the file system or a drag and may hold CR/LF,
// quotes, path separators (`../../x`) or bidi overrides that reverse the
// extension on screen (`invoice\u{202e}fdp.exe`). All of them are dropped.
pub fn clean_filename(raw: &str) -> String {
    let last = raw.rsplit(['/', '\\']).next().unwrap_or_default();
    let bidi = |c: char| matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{200e}' | '\u{200f}');

    let name: String = last.chars().filter(|c| !c.is_control() && !bidi(*c) && *c != '"').take(NAME_LIMIT).collect();
    let name = name.trim();

    // A name made only of dots (`..`) would be a directory reference.
    if name.is_empty() || name.chars().all(|c| c == '.') { FALLBACK.into() } else { name.to_string() }
}

/// MIME type by file extension (case-insensitive); anything unknown is
/// `application/octet-stream`.
// NOTE: only common types; a wrong guess is harmless, receivers sniff anyway.
pub fn guess_mime(name: &str) -> &'static str {
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "txt" | "log" | "md" => "text/plain",
        "html" | "htm" => "text/html",
        "css" => "text/css",
        "csv" => "text/csv",
        "ics" => "text/calendar",
        "vcf" => "text/vcard",
        "xml" => "application/xml",
        "json" => "application/json",
        "pdf" => "application/pdf",
        "zip" => "application/zip",
        "gz" | "tgz" => "application/gzip",
        "tar" => "application/x-tar",
        "7z" => "application/x-7z-compressed",
        "rtf" => "application/rtf",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "bmp" => "image/bmp",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "ogg" | "oga" => "audio/ogg",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "doc" => "application/msword",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xls" => "application/vnd.ms-excel",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "ppt" => "application/vnd.ms-powerpoint",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "odt" => "application/vnd.oasis.opendocument.text",
        "ods" => "application/vnd.oasis.opendocument.spreadsheet",
        "odp" => "application/vnd.oasis.opendocument.presentation",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
#[path = "mime_tests.rs"]
mod tests;
