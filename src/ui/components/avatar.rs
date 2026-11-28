// DUMMY
//! Round avatar showing initials.

use relm4::adw;

pub const TINY: i32 = 16;
pub const SMALL: i32 = 28;
pub const MEDIUM: i32 = 20;
pub const LARGE: i32 = 32;

/// Initials come from `text`, and libadwaita derives a stable colour from it,
/// so the same address always gets the same colour.
pub fn avatar(text: &str, size: i32) -> adw::Avatar {
    adw::Avatar::new(size, Some(text), true)
}
