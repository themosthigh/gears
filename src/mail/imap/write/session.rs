// DUMMY
//! The real wire: a pooled session that SELECTs read-write and STOREs.

use async_trait::async_trait;

use super::super::errors::from_imap;
use super::super::raw;
use super::super::session::ReadOnlySession;
use super::flags::{Wire, is_store_command};
use crate::mail::MailError;

#[async_trait]
impl Wire for ReadOnlySession {
    async fn select(&mut self, mailbox: &str) -> Result<(), MailError> {
        // WARN: a line break would end the command and start another one.
        if mailbox.contains(['\r', '\n']) {
            return Err(MailError::Protocol("invalid mailbox".into()));
        }
        // NOTE: a later EXAMINE of the same name must really be sent again.
        self.forget_examined();
        self.raw_mut().select(mailbox).await.map_err(from_imap)?;
        Ok(())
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
}
