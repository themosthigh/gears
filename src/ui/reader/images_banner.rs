//! "Images hidden" strip above a message that has remote images.

use relm4::gtk;
use relm4::gtk::prelude::*;

/// `load` shows the images of this message once; `always` also trusts the
/// sender from now on. The banner hides itself after either.
pub fn build(sender_name: &str, load: impl Fn() + 'static, always: impl Fn() + 'static) -> gtk::Box {
    let text = gtk::Label::new(Some("Images are hidden so the sender cannot tell you opened this message."));
    text.set_wrap(true);
    text.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    text.set_xalign(0.0);
    text.set_hexpand(true);

    let once = gtk::Button::with_label("Load images");
    once.add_css_class("flat");
    let trust = gtk::Button::with_label(&format!("Always for {sender_name}"));
    trust.add_css_class("flat");
    // NOTE: a long sender name ellipsizes instead of widening the banner.
    if let Some(l) = trust.child().and_downcast::<gtk::Label>() {
        l.set_ellipsize(gtk::pango::EllipsizeMode::End);
        l.set_max_width_chars(24);
    }
    trust.set_tooltip_text(Some("Load images in every message from this address"));

    // Text on top, buttons below: side by side they set a minimum wider than a phone-sized pane.
    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    buttons.append(&once);
    buttons.append(&trust);
    let bar = gtk::Box::new(gtk::Orientation::Vertical, 4);
    bar.add_css_class("images-banner");
    bar.append(&text);
    bar.append(&buttons);

    let b = bar.clone();
    once.connect_clicked(move |_| {
        load();
        b.set_visible(false);
    });
    let b = bar.clone();
    trust.connect_clicked(move |_| {
        always();
        b.set_visible(false);
    });
    bar
}
