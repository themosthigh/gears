// DUMMY
//! Model and messages of the reader pane.

use std::sync::Arc;

use relm4::prelude::*;

use crate::auth::Account;
use super::composer::ReplyBox;
use crate::mail::{MailSource, Message, MessageSummary, ThreadMessage};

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
    /// Reply was asked for before the message finished loading.
    pub(super) pending_focus: bool,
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
    Send(String),
}

#[derive(Debug)]
pub enum Out {
    StarChanged(String, bool),
    UnreadChanged(String, bool),
    Toast(String),
}

#[derive(Debug)]
pub enum Cmd {
    Loaded(String, anyhow::Result<Message>),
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

    /// Replies in the open thread; the answer arrives as `Cmd::Sent`.
    pub(super) fn send(&mut self, text: String, sender: &ComponentSender<Self>) {
        let (Some(acct), Some(cur)) = (self.account.clone(), self.current.clone()) else { return };
        self.reply.set_busy(true);

        let source = self.source.clone();
        sender.oneshot_command(async move { Cmd::Sent(cur.id.clone(), source.send(&acct, &cur.id, &text).await) });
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

        let source = self.source.clone();
        sender.oneshot_command(async move { Cmd::Loaded(cur.id.clone(), source.message(&acct, &cur.id).await) });
    }
}
