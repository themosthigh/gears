//! Fake token source and wire, shared by the tests of every layer that sends.

use std::sync::Mutex;

use async_trait::async_trait;

use super::*;
use crate::mail::compose_build::Built;

/// Answers deliveries from a script and remembers what it was given.
pub struct FakeWire {
    pub script: Mutex<Vec<Result<(), MailError>>>,
    /// (token used, raw bytes) per attempt.
    pub seen: Mutex<Vec<(String, Vec<u8>)>>,
}

#[async_trait]
impl Wire for FakeWire {
    async fn deliver(&self, _: &str, token: &SecretString, built: &Built) -> Result<(), MailError> {
        use secrecy::ExposeSecret;
        self.seen.lock().unwrap().push((token.expose_secret().to_string(), built.raw.clone()));
        self.script.lock().unwrap().remove(0)
    }
}

/// Hands out `token-1`, `token-2`, ... or fails.
pub struct FakeTokens {
    pub issued: Mutex<usize>,
    pub broken: bool,
}

#[async_trait]
impl Tokens for FakeTokens {
    async fn token(&self, _: &Account) -> Result<SecretString, MailError> {
        if self.broken {
            return Err(MailError::AuthExpired);
        }
        let mut n = self.issued.lock().unwrap();
        *n += 1;
        Ok(SecretString::from(format!("token-{n}")))
    }
}

pub fn rig(script: Vec<Result<(), MailError>>, broken: bool) -> (Mailer, Arc<FakeWire>, Arc<FakeTokens>) {
    let wire = Arc::new(FakeWire { script: Mutex::new(script), seen: Mutex::default() });
    let tokens = Arc::new(FakeTokens { issued: Mutex::new(0), broken });
    (Mailer::with(wire.clone(), tokens.clone()), wire, tokens)
}
