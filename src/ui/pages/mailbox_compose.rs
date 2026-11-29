//! Opening the new-message window from the mailbox (the Compose button, Ctrl+N).

use std::rc::Rc;

use relm4::adw;
use relm4::adw::prelude::*;
use relm4::gtk;

use super::mailbox::Mailbox;
use crate::ui::compose::{self, Ctx, Prefill};

impl Mailbox {
    /// Opens a new, non-modal message window as the account that is active now.
    /// Does nothing without one; the Compose button is off then too.
    pub(super) fn compose(&self, root: &impl IsA<gtk::Widget>, toasts: &adw::ToastOverlay) {
        let (Some(account), Some(parent)) = (self.active.clone(), root.root().and_downcast::<gtk::Window>()) else { return };

        // NOTE: the window outlives any pane's state, so it reports through the overlay itself.
        let toasts = toasts.clone();
        let toast: Rc<dyn Fn(&str)> = Rc::new(move |text| toasts.add_toast(crate::ui::components::toast::info(text)));
        compose::open_with(&parent, Ctx { source: self.source.clone(), account, toast }, Prefill::default());
    }
}
