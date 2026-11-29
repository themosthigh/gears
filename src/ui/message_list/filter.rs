// DUMMY
//! The All / Unread / Starred switcher and the local filtering behind it.
//!
//! NOTE: local filtering only runs for sources without server side filters
//! (`MailSource::server_side_filters`); the others get the `Filter` and the
//! search text in their `MailQuery`.

use relm4::gtk;
use relm4::gtk::prelude::*;
use relm4::RelmWidgetExt;
use relm4::prelude::*;

use crate::mail::{Filter, MessageSummary};
use crate::ui::components::style::{BOTTOM_BAR_HEIGHT, BOTTOM_BAR_PAD};

/// Case-insensitive match on sender, subject and snippet. An empty query
/// matches everything.
pub fn matches_query(m: &MessageSummary, query: &str) -> bool {
    let q = query.trim().to_lowercase();
    q.is_empty()
        || [&m.from, &m.from_addr, &m.subject, &m.snippet]
            .iter()
            .any(|f| f.to_lowercase().contains(&q))
}

/// The switcher and the search text compose: a row must pass both.
pub fn apply(all: &[MessageSummary], filter: Filter, query: &str) -> Vec<MessageSummary> {
    all.iter()
        .filter(|m| match filter {
            Filter::All => true,
            Filter::Read => !m.unread,
            Filter::Unread => m.unread,
            Filter::Starred => m.starred,
        })
        .filter(|m| matches_query(m, query))
        .cloned()
        .collect()
}

/// Puts the switcher back on "All" (the account changed).
#[derive(Debug)]
pub struct Reset;

/// Bottom bar of the list pane; reports the chosen [`Filter`].
pub struct FilterSwitcher {
    all: gtk::ToggleButton,
}

impl SimpleComponent for FilterSwitcher {
    type Init = ();
    type Input = Reset;
    type Output = Filter;
    type Root = gtk::Box;
    type Widgets = ();

    fn init_root() -> Self::Root {
        let root = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        // Fill the pane; homogeneous so the four buttons share the width evenly.
        root.set_hexpand(true);
        root.set_halign(gtk::Align::Fill);
        root.set_homogeneous(true);
        root.set_margin_all(BOTTOM_BAR_PAD);
        root.set_height_request(BOTTOM_BAR_HEIGHT - 2 * BOTTOM_BAR_PAD);
        root.add_css_class("linked");
        root
    }

    fn init(_: (), root: Self::Root, sender: ComponentSender<Self>) -> ComponentParts<Self> {
        let mut first: Option<gtk::ToggleButton> = None;

        let choices = [
            ("All", Filter::All),
            ("Read", Filter::Read),
            ("Unread", Filter::Unread),
            ("Starred", Filter::Starred),
        ];
        for (label, filter) in choices {
            let button = gtk::ToggleButton::with_label(label);
            button.set_hexpand(true);
            match &first {
                Some(f) => button.set_group(Some(f)),
                None => {
                    button.set_active(true);
                    first = Some(button.clone());
                }
            }

            let sender = sender.clone();
            button.connect_toggled(move |b| {
                if b.is_active() {
                    let _ = sender.output(filter);
                }
            });
            root.append(&button);
        }
        let all = first.expect("the switcher has buttons");
        ComponentParts { model: FilterSwitcher { all }, widgets: () }
    }

    fn update(&mut self, _: Reset, _sender: ComponentSender<Self>) {
        self.all.set_active(true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn msg(from: &str, subject: &str, snippet: &str, unread: bool, starred: bool) -> MessageSummary {
        MessageSummary {
            id: subject.into(),
            from: from.into(),
            from_addr: format!("{from}@x.io"),
            subject: subject.into(),
            day: "d".into(),
            time: "t".into(),
            snippet: snippet.into(),
            starred,
            unread,
            ..Default::default()
        }
    }

    #[test]
    fn search_matches_sender_subject_and_snippet_ignoring_case() {
        let m = msg("Ana Silva", "Quarterly report", "Numbers attached", false, false);
        assert!(matches_query(&m, "ANA"));
        assert!(matches_query(&m, "quarterly"));
        assert!(matches_query(&m, "NUMBERS"));
        assert!(matches_query(&m, "  "));
        assert!(!matches_query(&m, "invoice"));
    }

    #[test]
    fn switcher_and_search_compose() {
        let all = vec![
            msg("A", "one", "x", true, false),
            msg("B", "two", "x", false, true),
            msg("C", "three", "x", true, true),
        ];
        assert_eq!(apply(&all, Filter::All, "").len(), 3);
        assert_eq!(apply(&all, Filter::Read, "").len(), 1);
        assert_eq!(apply(&all, Filter::Unread, "").len(), 2);
        assert_eq!(apply(&all, Filter::Starred, "t").len(), 2);
        assert_eq!(apply(&all, Filter::Unread, "three").len(), 1);
    }
}
