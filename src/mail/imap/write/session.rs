//! The real wire: a pooled session that SELECTs read-write and writes.

use async_trait::async_trait;

use super::super::errors::from_imap;
use super::super::raw::{self, Item};
use super::super::session::ReadOnlySession;
use super::flags::is_store_command;
use super::moves::is_move_command;
use super::wire::{Opened, Reply, Server, Wire};
use crate::mail::MailError;

#[async_trait]
impl Wire for ReadOnlySession {
    async fn select(&mut self, mailbox: &str) -> Result<Opened, MailError> {
        // WARN: a line break would end the command and start another one.
        if mailbox.contains(['\r', '\n']) {
            return Err(MailError::Protocol("invalid mailbox".into()));
        }
        // NOTE: a later EXAMINE of the same name must really be sent again.
        self.forget_examined();
        let m = self.raw_mut().select(mailbox).await.map_err(from_imap)?;
        Ok(Opened { uid_validity: m.uid_validity })
    }

    async fn uid_store(&mut self, commands: &[String]) -> Result<(), MailError> {
        if commands.is_empty() {
            return Ok(());
        }
        if !commands.iter().all(|c| is_store_command(c)) {
            return Err(MailError::Protocol("not a flag command".into()));
        }
        raw::run_all(self.raw_mut(), commands).await?;
        Ok(())
    }

    async fn server(&mut self) -> Result<Server, MailError> {
        let caps = self.raw_mut().capabilities().await.map_err(from_imap)?;
        Ok(Server { move_: caps.has_str("MOVE"), uidplus: caps.has_str("UIDPLUS") })
    }

    async fn exec(&mut self, command: &str) -> Result<Reply, MailError> {
        // WARN: only the fixed templates of `moves.rs` reach the connection.
        if !is_move_command(command) {
            return Err(MailError::Protocol("not a move command".into()));
        }

        let answers = raw::run_all(self.raw_mut(), &[command.to_string()]).await?;
        let mut reply = Reply::default();
        for item in answers.into_iter().flatten() {
            match item {
                Item::CopyUid(pairs) => reply.copyuid.extend(pairs),
                Item::Search(ids) => reply.found.extend(ids),
                Item::Fetch(f) => reply.msgids.extend(f.msgid.map(|m| (f.uid, m))),
            }
        }
        Ok(reply)
    }
}
