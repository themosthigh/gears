// DUMMY
//! Model and messages of the reader pane.

use std::sync::Arc;

use relm4::prelude::*;

use crate::auth::Account;
use crate::ui::icons;
use super::composer::ReplyBox;
use crate::mail::{MailSource, Message, MessageSummary, ReplyKind, ThreadMessage};

pub(super) enum State {
    Empty,
    Loading,
    Failed(String),
    Showing,
}

pub struct MessageView {
    pub(super) source: Arc<dyn MailSource>,
    pub(super) account: Option<Account>,
    /// What the list last told us; the body arrives separately.
    pub(super) current: Option<MessageSummary>,
    pub(super) state: State,
    pub(super) thread: Vec<ThreadMessage>,
    pub(super) reply: ReplyBox,
    /// The Message-ID of the reply being sent and what it was made of, kept
    /// until it is delivered so a retry of the same text is the same message.
    pub(super) draft: Option<(u64, String)>,
    /// `Caps::flags`: star and unread can be written.
    pub(super) flags: bool,
    /// Reply was asked for before the message finished loading.
    pub(super) pending_focus: bool,
    /// What the cards currently show; an identical answer does not redraw them.
    pub(super) shown: Option<Message>,
    /// The sticky header's view of the cards.
    pub(super) pins: super::thread::sticky::Pins,
}

/// Outline star when unstarred, filled when starred.
pub(super) fn star_icon(starred: bool) -> &'static str {
    if starred { icons::message::STARRED } else { icons::message::UNSTARRED }
}

pub(super) fn star_tip(starred: bool) -> &'static str {
    if starred { "Remove star" } else { "Star" }
}

/// Closed envelope while unread, open envelope once read.
pub(super) fn unread_icon(unread: bool) -> &'static str {
    if unread { icons::message::UNREAD } else { icons::message::READ }
}

/// What a click does: an unread message is marked as read, and the reverse.
pub(super) fn unread_tip(unread: bool) -> &'static str {
    if unread { "Mark as read" } else { "Mark as unread" }
}

#[allow(clippy::large_enum_variant)]
#[derive(Debug)]
pub enum Msg {
    Show { account: Account, summary: MessageSummary },
    Clear,
    Retry,
    /// The header buttons: flip the open message's flag.
    ToggleStar,
    ToggleUnread,
    /// Flags changed from outside (bulk actions in the list).
    Sync(MessageSummary),
    FocusComposer,
    /// The draft's sanitized HTML and who it answers.
    /// Also the recipient line as typed; it is validated again on send.
    Send(String, ReplyKind, String, Vec<crate::mail::OutFile>),
}

#[derive(Debug)]
pub enum Out {
    StarChanged(String, bool),
    UnreadChanged(String, bool),
    Toast(String),
}

#[derive(Debug)]
pub enum Cmd {
    /// Account email, message id, answer; ids are only unique within one account.
    Loaded(String, String, anyhow::Result<Message>),
    Sent(String, anyhow::Result<ThreadMessage>),
}

impl MessageView {
    pub(super) fn page(&self) -> &'static str {
        match self.state {
            State::Empty => "empty",
            State::Loading => "loading",
            State::Failed(_) => "error",
            State::Showing => "message",
        }
    }

    /// Star and unread only need flag support, which a source can have
    /// without being able to send.
    pub(super) fn can_flag(&self) -> bool {
        self.current.is_some() && self.flags
    }

    pub(super) fn flag_tip(&self, normal: &'static str) -> &'static str {
        if self.flags { normal } else { crate::ui::components::menu_item::READ_ONLY_TIP }
    }

    pub(super) fn is_starred(&self) -> bool {
        self.current.as_ref().is_some_and(|c| c.starred)
    }

    pub(super) fn is_unread(&self) -> bool {
        self.current.as_ref().is_some_and(|c| c.unread)
    }

    /// What the cards of the open account need; `None` before one is chosen.
    pub(super) fn ctx(&self) -> Option<std::rc::Rc<super::ctx::Ctx>> {
        let acct = self.account.clone()?;
        Some(std::rc::Rc::new(super::ctx::Ctx::new(self.source.clone(), acct)))
    }

    pub(super) fn error(&self) -> &str {
        match &self.state {
            State::Failed(e) => e,
            _ => "",
        }
    }

    pub(super) fn load(&mut self, sender: &ComponentSender<Self>) {
        let (Some(acct), Some(cur)) = (self.account.clone(), self.current.clone()) else { return };
        self.state = State::Loading;

        self.shown = None;

        // Saved copy first (instant, maybe out of date), then the server's.
        let source = self.source.clone();
        sender.command(move |out, _| async move {
            if let Some(saved) = source.cached_message(&acct, &cur.id).await {
                out.emit(Cmd::Loaded(acct.email.clone(), cur.id.clone(), Ok(saved)));
            }
            out.emit(Cmd::Loaded(acct.email.clone(), cur.id.clone(), source.message(&acct, &cur.id).await));
        });
    }
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
