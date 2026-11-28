//! Human readable byte counts for the dialogs.

/// `0 B`, `812 KB`, `12.4 MB`, ... (powers of 1000, like GNOME's file manager).
pub fn human(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if bytes < 1000 {
        return format!("{bytes} B");
    }

    let mut value = bytes as f64 / 1000.0;
    let mut unit = 0;
    while value >= 1000.0 && unit < UNITS.len() - 1 {
        value /= 1000.0;
        unit += 1;
    }
    // Whole kilobytes need no decimal; larger units keep one.
    if unit == 0 { format!("{value:.0} {}", UNITS[unit]) } else { format!("{value:.1} {}", UNITS[unit]) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_the_unit_and_precision() {
        assert_eq!(human(0), "0 B");
        assert_eq!(human(999), "999 B");
        assert_eq!(human(1_000), "1 KB");
        assert_eq!(human(812_345), "812 KB");
        assert_eq!(human(12_400_000), "12.4 MB");
        assert_eq!(human(3_200_000_000), "3.2 GB");
        assert!(human(u64::MAX).ends_with("TB"));
    }
}
