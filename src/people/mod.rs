//! Photos of the people the user writes to: Google contacts first, Gravatar
//! as an opt-in fallback. No GTK in here; the avatar resolver asks
//! [`lookup`] for bytes and decides what to show.

mod contacts;
mod contacts_api;
mod gravatar;
mod lookup;
mod service;
mod settings;
mod source;
mod store;

pub use lookup::lookup;
pub use service::{disable_contacts, enable_contacts, forget_account, set_accounts, set_gravatar, settings};
pub use settings::Settings;
