// DUMMY
//! UID paging: the cursor of a page is the last UID of the previous one.

use crate::mail::MailError;

/// The page of `uids` (newest first) that follows `cursor`, and the cursor of
/// the page after it (`None` at the end).
pub fn slice(uids: &[u32], cursor: Option<&str>, limit: usize) -> Result<(Vec<u32>, Option<String>), MailError> {
    let start = match cursor {
        None => 0,
        Some(c) => {
            let after: u32 = c.parse().map_err(|_| MailError::Protocol("bad cursor".into()))?;
            // `uids` is sorted descending: skip everything at or above the cursor.
            uids.partition_point(|u| *u >= after)
        }
    };

    let end = (start + limit).min(uids.len());
    let page = uids[start..end].to_vec();
    let next = if end < uids.len() { page.last().map(u32::to_string) } else { None };
    Ok((page, next))
}

#[cfg(test)]
#[path = "paging_tests.rs"]
mod tests;
