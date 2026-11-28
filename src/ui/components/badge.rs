// DUMMY
//! The small rounded count pill.

use relm4::gtk;
use relm4::gtk::prelude::*;

/// Counts above this are shown as `999+` so the pill stays narrow.
const CAP: u32 = 999;

pub fn text(count: u32) -> String {
    if count > CAP { format!("{CAP}+") } else { count.to_string() }
}

/// Hidden while the count is 0.
pub fn badge(count: u32) -> gtk::Label {
    let label = gtk::Label::new(Some(&text(count)));
    label.add_css_class("count-badge");
    label.set_valign(gtk::Align::Center);
    label.set_visible(count > 0);
    label
}

#[cfg(test)]
mod tests {
    use super::text;

    #[test]
    fn caps_large_counts() {
        assert_eq!(text(7), "7");
        assert_eq!(text(999), "999");
        assert_eq!(text(1000), "999+");
    }
}
