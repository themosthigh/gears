// DUMMY
//! LoadMoreRow: the strip under the list showing the paging state.

use relm4::gtk;
use relm4::gtk::prelude::*;
use relm4::prelude::*;

use super::paging::FooterState;
use super::state::{MessageList, Msg};

pub struct Footer {
    root: gtk::Stack,
}

fn centered(w: &impl IsA<gtk::Widget>) -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    b.set_halign(gtk::Align::Center);
    b.set_margin_top(12);
    b.set_margin_bottom(12);
    b.append(w);
    b
}

impl Footer {
    pub fn new(sender: &ComponentSender<MessageList>) -> Self {
        let root = gtk::Stack::new();
        root.add_named(&gtk::Box::new(gtk::Orientation::Horizontal, 0), Some("hidden"));

        let spinner = relm4::adw::Spinner::new();
        spinner.set_size_request(16, 16);
        root.add_named(&centered(&spinner), Some("loading"));

        // Saved rows are showing; this is a hint, not a loader.
        let updating = gtk::Label::new(Some("Updating…"));
        updating.add_css_class("dim-label");
        updating.add_css_class("caption");
        root.add_named(&centered(&updating), Some("updating"));

        let end = gtk::Label::new(Some("No more messages"));
        end.add_css_class("dim-label");
        end.add_css_class("caption");
        root.add_named(&centered(&end), Some("end"));

        // Both buttons ask for the same thing: another page.
        for (name, text) in [("failed", "Couldn't load more. Retry"), ("more", "Load more messages")] {
            let b = gtk::Button::with_label(text);
            b.add_css_class("flat");
            let s = sender.clone();
            b.connect_clicked(move |_| s.input(Msg::LoadMore));
            root.add_named(&centered(&b), Some(name));
        }
        Footer { root }
    }

    pub fn widget(&self) -> &gtk::Stack {
        &self.root
    }

    pub fn set(&self, state: FooterState) {
        self.root.set_visible_child_name(match state {
            FooterState::Hidden => "hidden",
            FooterState::Loading => "loading",
            FooterState::Updating => "updating",
            FooterState::End => "end",
            FooterState::Failed => "failed",
            FooterState::More => "more",
        });
    }
}
