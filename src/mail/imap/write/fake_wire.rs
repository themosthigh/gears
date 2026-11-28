//! A recording fake connection for the write tests.

use std::collections::HashMap;

use async_trait::async_trait;

use super::wire::{Opened, Reply, Server, Wire};
use crate::mail::MailError;

pub struct FakeWire {
    /// Every command, as the real wire would have sent it.
    pub sent: Vec<String>,
    /// UIDVALIDITY per mailbox (1 when absent).
    pub validity: HashMap<String, u32>,
    pub server: Server,
    /// A command starting with this fails.
    pub fail_on: Option<String>,
    /// The mailbox whose SELECT is refused.
    pub refuse: Option<String>,
    /// Answer to the next move or copy: the new UID of each old one.
    pub copyuid: Vec<(u32, u32)>,
    /// Gmail message id per UID, for FETCH and SEARCH.
    pub msgids: HashMap<u32, u64>,
    /// What a SEARCH finds, by message id.
    pub found: HashMap<u64, u32>,
}

impl Default for FakeWire {
    fn default() -> Self {
        Self {
            sent: vec![],
            validity: HashMap::new(),
            server: Server { move_: true, uidplus: true },
            fail_on: None,
            refuse: None,
            copyuid: vec![],
            msgids: HashMap::new(),
            found: HashMap::new(),
        }
    }
}

#[async_trait]
impl Wire for FakeWire {
    async fn select(&mut self, mailbox: &str) -> Result<Opened, MailError> {
        if self.refuse.as_deref() == Some(mailbox) {
            return Err(MailError::NotFound);
        }
        self.sent.push(format!("SELECT {mailbox}"));
        Ok(Opened { uid_validity: Some(self.validity.get(mailbox).copied().unwrap_or(1)) })
    }

    async fn uid_store(&mut self, commands: &[String]) -> Result<(), MailError> {
        self.sent.extend(commands.iter().cloned());
        Ok(())
    }

    async fn server(&mut self) -> Result<Server, MailError> {
        Ok(self.server)
    }

    async fn exec(&mut self, command: &str) -> Result<Reply, MailError> {
        self.sent.push(command.to_string());
        if self.fail_on.as_deref().is_some_and(|p| command.starts_with(p)) {
            return Err(MailError::Protocol("refused".into()));
        }

        let mut reply = Reply::default();
        if command.starts_with("UID MOVE ") || command.starts_with("UID COPY ") {
            reply.copyuid = self.copyuid.clone();
        } else if let Some(id) = command.strip_prefix("UID SEARCH X-GM-MSGID ") {
            reply.found = id.parse().ok().and_then(|id: u64| self.found.get(&id).copied()).into_iter().collect();
        } else if command.starts_with("UID FETCH ") {
            reply.msgids = self.msgids.iter().map(|(u, m)| (*u, *m)).collect();
        }
        Ok(reply)
    }
}
