// DUMMY
//! How big the background chunks are and how they adapt to the server.

use std::time::Duration;

/// Messages per chunk of a sync after the head.
pub const SYNC_CHUNK: usize = 200;
/// Backfill chunks start here and then follow the measured speed.
pub const BACKFILL_START: usize = 200;
pub const BACKFILL_MIN: usize = 100;
pub const BACKFILL_MAX: usize = 500;
/// How long one background chunk should take: the foreground never waits
/// longer than this for the session behind it.
pub const TARGET_CHUNK: Duration = Duration::from_millis(1500);

/// `uids` newest first as chunks: the head chunk first, then bigger ones.
pub fn head_first_chunks(uids: &[u32], head: usize, rest: usize) -> Vec<Vec<u32>> {
    let (first, tail) = uids.split_at(uids.len().min(head.max(1)));
    let mut out = Vec::new();
    if !first.is_empty() {
        out.push(first.to_vec());
    }
    out.extend(tail.chunks(rest.max(1)).map(<[u32]>::to_vec));
    out
}

/// The next chunk size: what would have taken [`TARGET_CHUNK`] at the speed
/// just measured, never changing by more than 2x at once.
pub fn next_chunk(current: usize, took: Duration, rows: usize) -> usize {
    if rows == 0 || took.is_zero() {
        return current;
    }
    let per_row = took.as_secs_f64() / rows as f64;
    let ideal = (TARGET_CHUNK.as_secs_f64() / per_row) as usize;
    ideal.clamp(current / 2, current.saturating_mul(2)).clamp(BACKFILL_MIN, BACKFILL_MAX)
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_head_comes_first_then_bigger_chunks() {
        let uids: Vec<u32> = (1..=450).rev().collect();
        let sizes: Vec<usize> = head_first_chunks(&uids, 100, 200).iter().map(Vec::len).collect();
        assert_eq!(sizes, vec![100, 200, 150]);
        assert!(head_first_chunks(&[], 100, 200).is_empty());
    }

    #[test]
    fn chunks_grow_when_the_server_is_fast_and_shrink_when_it_is_slow() {
        assert_eq!(next_chunk(200, Duration::from_millis(300), 200), 400);
        assert_eq!(next_chunk(400, Duration::from_millis(300), 400), 500, "capped");
        assert_eq!(next_chunk(200, Duration::from_millis(6000), 200), 100, "floored");
        assert_eq!(next_chunk(300, Duration::from_millis(3000), 300), 150, "halves at most");
        assert_eq!(next_chunk(200, Duration::ZERO, 0), 200);
    }
}
