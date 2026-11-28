//! The "Avatars" group of the Settings dialog: where photos of the people
//! the user writes to may come from. Both switches start off.

use std::cell::Cell;
use std::rc::Rc;

use relm4::adw;
use relm4::adw::prelude::*;
use relm4::gtk;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::auth::{Account, AuthError, AuthEvent};
use crate::people;
use crate::ui::components::avatar;

const CONTACTS_HINT: &str = "Shows the photos of people in your Google contacts and of people you have emailed. \
Google asks for read-only access to your contacts in the browser.";

const GRAVATAR_HINT: &str = "Asks gravatar.com for the photo of senders that have none in your contacts. \
This tells that service which addresses you read; only a hash of each address is sent, without cookies. \
Senders without a photo there keep their initials.";

/// Builds the group. `dialog` is only used to cancel a consent in progress
/// when it closes.
pub fn group(dialog: &adw::PreferencesDialog, accounts: Vec<Account>) -> adw::PreferencesGroup {
    let current = people::settings();

    let contacts = adw::SwitchRow::new();
    contacts.set_title("Show contact photos");
    contacts.set_subtitle(CONTACTS_HINT);
    contacts.set_active(current.contact_photos);
    contacts.set_sensitive(!accounts.is_empty());

    let gravatar = adw::SwitchRow::new();
    gravatar.set_title("Look up photos on Gravatar");
    gravatar.set_subtitle(GRAVATAR_HINT);
    gravatar.set_active(current.gravatar);

    // NOTE: shown only while consent waits, in case no browser opened.
    let copy = gtk::Button::with_label("Copy link");
    copy.set_valign(gtk::Align::Center);
    let link = adw::ActionRow::new();
    link.set_title("The browser did not open?");
    link.add_suffix(&copy);
    link.set_visible(false);

    let group = adw::PreferencesGroup::new();
    group.set_title("Avatars");
    group.set_description(Some("Initials are always shown first; photos replace them when found."));
    group.add(&contacts);
    group.add(&link);
    group.add(&gravatar);

    gravatar.connect_active_notify(|row| {
        people::set_gravatar(row.is_active());
        avatar::photo_sources_changed();
    });

    let cancel = CancellationToken::new();
    let stop = cancel.clone();
    dialog.connect_closed(move |_| stop.cancel());

    // Set while the code itself flips the switch back, so it is not a user action.
    let quiet = Rc::new(Cell::new(false));
    contacts.connect_active_notify(move |row| {
        if quiet.replace(false) {
            return;
        }

        if row.is_active() {
            enable(row, &link, &copy, accounts.clone(), cancel.clone(), quiet.clone());
        } else {
            disable(accounts.clone());
        }
    });

    group
}

/// Runs the consent and shows how it went on the row itself.
fn enable(
    row: &adw::SwitchRow,
    link: &adw::ActionRow,
    copy: &gtk::Button,
    accounts: Vec<Account>,
    cancel: CancellationToken,
    quiet: Rc<Cell<bool>>,
) {
    row.set_sensitive(false);
    row.set_subtitle("Waiting for Google in your browser…");

    let (tx, mut rx) = mpsc::unbounded_channel();
    let (link, copy) = (link.clone(), copy.clone());
    relm4::spawn_local(async move {
        while let Some(AuthEvent::BrowserOpened { url }) = rx.recv().await {
            link.set_visible(true);
            copy.connect_clicked(move |b| b.clipboard().set_text(&url));
        }
    });

    let row = row.clone();
    relm4::spawn_local(async move {
        let outcome = relm4::spawn(async move { people::enable_contacts(&accounts, tx, cancel).await }).await;
        row.set_sensitive(true);

        match outcome {
            Ok(Ok(_)) => {
                row.set_subtitle(CONTACTS_HINT);
                avatar::photo_sources_changed();
            }
            Ok(Err(e)) => {
                row.set_subtitle(&failure_text(&e));
                quiet.set(true);
                row.set_active(false);
            }
            Err(_) => {
                quiet.set(true);
                row.set_active(false);
            }
        }
    });
}

/// Revokes the grants and deletes what was downloaded.
fn disable(accounts: Vec<Account>) {
    relm4::spawn_local(async move {
        let _ = relm4::spawn(async move { people::disable_contacts(&accounts).await }).await;
        avatar::photo_sources_changed();
    });
}

fn failure_text(e: &AuthError) -> String {
    match e {
        AuthError::Cancelled => CONTACTS_HINT.to_string(),
        AuthError::Denied => "Access was not granted, so contact photos stay off.".to_string(),
        other => format!("Contact photos stay off: {other}"),
    }
}
