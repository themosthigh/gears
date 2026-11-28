// DUMMY
//! The fixed FETCH data item lists and the commands built from them.
//!
//! WARN: every body section is `BODY.PEEK` (never `BODY[]`, `RFC822`), so
//! fetching never marks a message as read. `is_peek_only` is asserted by tests.

/// The fixed FETCH data item lists.
#[derive(Clone, Copy, Debug)]
pub enum FetchItems {
    /// Flags, thread, envelope, a few headers and the start of the body.
    Summary,
    /// The same without the body prefix: the cheap list row, snippet left for later.
    SummaryLite,
    /// Only the headers that decode a body prefix, and the prefix: a snippet.
    Snippet,
    /// The whole message, for the reader.
    Full,
    /// Only who wrote it, for the participants of a thread.
    Senders,
    /// Just the Gmail ids and flags, to find an opened message's thread.
    Ids,
    /// Only the thread of each UID, for the membership index.
    Members,
}

impl FetchItems {
    pub const fn items(self) -> &'static str {
        match self {
            Self::Summary => {
                "(UID FLAGS INTERNALDATE ENVELOPE X-GM-THRID X-GM-MSGID \
                 BODY.PEEK[HEADER.FIELDS (FROM TO SUBJECT DATE CONTENT-TYPE CONTENT-TRANSFER-ENCODING MIME-VERSION)] \
                 BODY.PEEK[TEXT]<0.400>)"
            }
            Self::SummaryLite => {
                "(UID FLAGS INTERNALDATE ENVELOPE X-GM-THRID X-GM-MSGID \
                 BODY.PEEK[HEADER.FIELDS (FROM TO SUBJECT DATE CONTENT-TYPE CONTENT-TRANSFER-ENCODING MIME-VERSION)])"
            }
            Self::Snippet => {
                "(UID BODY.PEEK[HEADER.FIELDS (CONTENT-TYPE CONTENT-TRANSFER-ENCODING MIME-VERSION)] \
                 BODY.PEEK[TEXT]<0.400>)"
            }
            Self::Full => "(UID FLAGS INTERNALDATE X-GM-THRID X-GM-MSGID BODY.PEEK[])",
            Self::Senders => "(UID FLAGS INTERNALDATE BODY.PEEK[HEADER.FIELDS (FROM)])",
            Self::Ids => "(UID FLAGS INTERNALDATE X-GM-THRID X-GM-MSGID)",
            Self::Members => "(UID X-GM-THRID)",
        }
    }
}

/// `UID FETCH 1,2,3 (...)`.
pub fn fetch_command(uids: &[u32], items: FetchItems) -> String {
    let set: Vec<String> = uids.iter().map(u32::to_string).collect();
    format!("UID FETCH {} {}", set.join(","), items.items())
}

/// `UID FETCH lo:hi (...)`: a UID range, however sparse.
// NOTE: `lo` and `hi` are plain numbers; no `*`, so the "last UID is always
// returned" quirk of `n:*` does not apply (callers still filter the answer).
pub fn range_command(lo: u32, hi: u32, items: FetchItems) -> String {
    format!("UID FETCH {lo}:{hi} {}", items.items())
}

/// Whether a FETCH data item list leaves the \Seen flag alone: every body
/// section must be PEEK, and RFC822 / RFC822.TEXT (which set it) are out.
pub fn is_peek_only(items: &str) -> bool {
    let upper = items.to_ascii_uppercase();
    !upper.contains("RFC822") && !upper.replace("BODY.PEEK[", "").contains("BODY[")
}
