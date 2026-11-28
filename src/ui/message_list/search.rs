// DUMMY
//! Search box and filter switcher: debounced, server side when the source can.

use std::time::Duration;

use relm4::prelude::*;

use super::state::{Cmd, MessageList};
use crate::mail::Filter;

/// Pause in typing before the search text is sent to the source.
const SEARCH_DEBOUNCE: Duration = Duration::from_millis(300);

impl MessageList {
    pub(super) fn search_changed(&mut self, text: String, sender: &ComponentSender<Self>) {
        self.query = text;

        if self.server_filters {
            // Wait for a pause in typing before asking the server.
            self.search_seq += 1;
            let seq = self.search_seq;
            sender.oneshot_command(async move {
                tokio::time::sleep(SEARCH_DEBOUNCE).await;
                Cmd::SearchDue(seq)
            });
        } else {
            // Selected rows the search hides are dropped.
            self.selection.retain_visible(&self.visible());
            self.dirty = true;
        }
    }

    /// The debounce of burst `seq` ran out. Only the newest burst searches,
    /// and only when the text differs from what the rows were asked for.
    pub(super) fn search_due(&mut self, seq: u64, sender: &ComponentSender<Self>) {
        let text = self.query.trim().to_string();
        if seq == self.search_seq && text != self.applied_text.trim() {
            self.applied_text = text;
            self.reset(sender);
        }
    }

    /// Closing the search brings the unsearched list back.
    pub(super) fn search_closed(&mut self, sender: &ComponentSender<Self>) {
        if self.server_filters && !self.applied_text.is_empty() {
            self.applied_text.clear();
            self.reset(sender);
        }
    }

    pub(super) fn filter_changed(&mut self, filter: Filter, sender: &ComponentSender<Self>) {
        // NOTE: an account switch resets the model and the switcher; the
        // switcher's echo must not load the list a second time.
        if filter == self.filter {
            return;
        }
        self.filter = filter;
        self.selection.clear();
        self.dirty = true;
        if self.server_filters {
            self.reset(sender);
        }
    }
}
