//! The fixed choices the format bar offers, and colour text for commands.

use super::command::Command;

/// Labels and `fontName` values. Generic families only, so the recipient's
/// own fonts decide the look and nothing has to be installed.
pub const FONTS: [(&str, &str); 3] = [("Sans-serif", "sans-serif"), ("Serif", "serif"), ("Monospace", "monospace")];

/// Labels and the legacy `fontSize` step each stands for.
pub const SIZES: [(&str, u8); 4] = [("Small", 2), ("Normal", 3), ("Large", 5), ("Huge", 7)];

/// Index of "Normal" in [`SIZES`].
pub const DEFAULT_SIZE: u32 = 1;

pub fn font_command(index: u32) -> Option<Command> {
    FONTS.get(index as usize).map(|(_, v)| Command::FontName((*v).to_string()))
}

pub fn size_command(index: u32) -> Option<Command> {
    SIZES.get(index as usize).map(|(_, s)| Command::FontSize(*s))
}

/// `#rrggbb` from channels in `0.0..=1.0`; out-of-range values are clamped.
pub fn hex_color(r: f32, g: f32, b: f32) -> String {
    let c = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", c(r), c(g), c(b))
}

#[cfg(test)]
#[path = "format_tests.rs"]
mod tests;
