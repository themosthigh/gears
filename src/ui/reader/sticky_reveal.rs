//! Scrolling the latest message's header into view when a thread opens.

use std::rc::Rc;
use std::time::Duration;

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::sticky_math;
use super::{Pins, head_height, span_of};

impl Pins {
    /// Brings the latest card's header into view once layout allows, unless
    /// the reader scrolls first. Gives up on a body that never grows enough
    /// after a moment and settles for as far as the thread reaches.
    pub fn reveal_latest(&self) {
        self.0.reveal.set(true);
        self.0.epoch.set(self.0.epoch.get().wrapping_add(1));
        let (w, epoch) = (Rc::downgrade(&self.0), self.0.epoch.get());

        gtk::glib::timeout_add_local_once(Duration::from_millis(1200), move || {
            Self::with(&w, |p| if p.0.epoch.get() == epoch { p.try_reveal(true) });
        });
        self.try_reveal(false);
    }

    pub(super) fn try_reveal(&self, last_try: bool) {
        if !self.0.reveal.get() {
            return;
        }
        let (view, cards) = (self.0.view.borrow(), self.0.cards.borrow());
        let (Some(v), Some(latest)) = (view.as_ref(), cards.last()) else { return };

        let adj = v.scroller.vadjustment();
        // Layout has not run yet.
        if adj.page_size() <= 0.0 {
            return;
        }
        let Some((top, _)) = span_of(&v.content, &latest.root) else { return };

        let Some(to) = sticky_math::reveal(top, head_height(latest), adj.value(), adj.page_size(), 8.0, 120.0) else {
            return self.0.reveal.set(false);
        };
        let max = (adj.upper() - adj.page_size()).max(0.0);
        if to <= max + 0.5 || last_try {
            self.0.reveal.set(false);
            adj.set_value(to.min(max));
        }
    }
}
