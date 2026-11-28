use super::*;
use fake::Fake;

fn generate_sample_channels(count: usize) -> Vec<(f32, f32, f32)> {
    (0..count).map(|_| ((0.0..1.0).fake(), (0.0..1.0).fake(), (0.0..1.0).fake())).collect()
}

#[test]
fn every_choice_is_a_valid_command() {
    for i in 0..FONTS.len() as u32 {
        assert!(font_command(i).unwrap().is_valid());
    }
    for i in 0..SIZES.len() as u32 {
        assert!(size_command(i).unwrap().is_valid());
    }
    assert!(font_command(99).is_none() && size_command(99).is_none());
    assert_eq!(SIZES[DEFAULT_SIZE as usize].0, "Normal");
}

#[test]
fn colours_become_valid_hex() {
    for (r, g, b) in generate_sample_channels(20) {
        let hex = hex_color(r, g, b);
        assert!(Command::ForeColor(hex.clone()).is_valid(), "{hex}");
        assert_eq!(hex.len(), 7);
    }
    assert_eq!(hex_color(1.0, 0.0, 2.0), "#ff00ff");
    assert_eq!(hex_color(-1.0, 0.5, 0.0), "#008000");
}
