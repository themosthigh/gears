use super::*;
use fake::Fake;
use fake::faker::lorem::en::Word;

#[test]
fn quotes_line_breaks_and_separators_are_stripped() {
    assert_eq!(clean_filename("a\"b\r\nBcc: e@x.com.txt"), "abBcc: e@x.com.txt");
    assert_eq!(clean_filename("../../etc/passwd"), "passwd");
    assert_eq!(clean_filename("C:\\Users\\me\\cv.pdf"), "cv.pdf");
    assert_eq!(clean_filename("  spaced name.txt \t"), "spaced name.txt");
    assert_eq!(clean_filename("nul\0byte.txt"), "nulbyte.txt");
}

#[test]
fn nothing_usable_falls_back_to_a_neutral_name() {
    for raw in ["", "\"\"", "..", "...", "dir/", "\r\n", "  "] {
        assert_eq!(clean_filename(raw), "attachment", "{raw:?}");
    }
}

#[test]
fn bidi_overrides_cannot_flip_the_extension() {
    assert_eq!(clean_filename("invoice\u{202e}fdp.exe"), "invoicefdp.exe");
    assert_eq!(clean_filename("a\u{2066}b\u{2069}.txt"), "ab.txt");
}

#[test]
fn long_names_are_cut_and_non_ascii_survives() {
    let long = "é".repeat(500);
    assert_eq!(clean_filename(&long).chars().count(), NAME_LIMIT);
    assert_eq!(clean_filename("Übersicht \u{65e5}\u{672c}.pdf"), "Übersicht \u{65e5}\u{672c}.pdf");
}

#[test]
fn a_generated_name_with_hostile_parts_never_keeps_them() {
    for _ in 0..20 {
        let w: String = Word().fake();
        let got = clean_filename(&format!("../{w}\"\r\n/{w}\\{w}.txt"));
        assert!(!got.contains(['"', '\r', '\n', '/', '\\']), "{got:?}");
        assert_eq!(got, format!("{w}.txt"));
    }
}

#[test]
fn mime_is_guessed_by_extension_case_insensitively() {
    assert_eq!(guess_mime("a.PNG"), "image/png");
    assert_eq!(guess_mime("Report.Final.PDF"), "application/pdf");
    assert_eq!(guess_mime("x.docx"), "application/vnd.openxmlformats-officedocument.wordprocessingml.document");
}

#[test]
fn unknown_or_missing_extensions_are_octet_stream() {
    for name in ["noext", "a.", "weird.xyz123", ".hidden", ""] {
        assert_eq!(guess_mime(name), "application/octet-stream", "{name:?}");
    }
}
