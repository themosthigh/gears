// DUMMY
//! Model and messages of the reader pane.

use std::sync::Arc;

use relm4::prelude::*;

use crate::auth::Account;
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
    /// More and Labels are placeholders until forward and drafts exist; on
    /// only for sources that claim `Caps::drafts`.
    pub(super) placeholders: bool,
    /// The Message-ID of the reply being sent and what it was made of, kept
    /// until it is delivered so a retry of the same text is the same message.
    pub(super) draft: Option<(u64, String)>,
    /// `Caps::flags`: star and unread can be written.
    pub(super) flags: bool,
    /// Reply was asked for before the message finished loading.
    pub(super) pending_focus: bool,
    /// What the cards currently show; an identical answer does not redraw them.
    pub(super) shown: Option<Message>,
}

#[allow(clippy::large_enum_variant)]
#[derive(Debug)]
pub enum Msg {
    Show { account: Account, summary: MessageSummary },
    Clear,
    Retry,
    StarToggled(bool),
    UnreadToggled(bool),
    /// Flags changed from outside (bulk actions in the list).
    Sync(MessageSummary),
    FocusComposer,
    /// The draft's sanitized HTML and who it answers.
    /// Also the recipient line as typed; it is validated again on send.
    Send(String, ReplyKind, String),
    PopOut(String, ReplyKind, String),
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

    /// Tooltip of a write action: why it is off, or what it does.
    pub(super) fn tip(&self, normal: &'static str) -> &'static str {
        if self.placeholders { normal } else { crate::ui::components::menu_item::READ_ONLY_TIP }
    }

    /// Star and unread only need flag support, which a source can have
    /// without being able to send.
    pub(super) fn can_flag(&self) -> bool {
        self.current.is_some() && self.flags
    }

    pub(super) fn flag_tip(&self, normal: &'static str) -> &'static str {
        if self.flags { normal } else { crate::ui::components::menu_item::READ_ONLY_TIP }
    }

    /// Whether a write action of the open message can be used.
    pub(super) fn can_write(&self) -> bool {
        self.current.is_some() && self.placeholders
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
