//! Background photo lookups for the avatars on screen.
//!
//! Avatars show initials at once; for addresses without a photo this queue
//! asks the people module (Google contacts, then Gravatar if enabled) and the
//! photo lands through [`super::photos::set_found`] when it arrives.
//!
//! NOTE: each address is asked once per session and only while it is shown
//! (requests come from avatars being built). At most [`MAX_PARALLEL`] run at
//! once, and the network work happens on the tokio runtime, not the UI thread.

use std::cell::RefCell;
use std::collections::{HashSet, VecDeque};

use relm4::gtk::gdk;
use relm4::gtk::glib;

use super::photos;
use crate::people;

const MAX_PARALLEL: usize = 4;

#[derive(Default)]
struct Queue {
    /// Addresses already asked this session, so rows rebuilt later do not repeat them.
    asked: HashSet<String>,
    waiting: VecDeque<String>,
    running: usize,

    /// Bumped when the sources change; answers of an older round are dropped.
    round: u64,
}

thread_local! {
    static QUEUE: RefCell<Queue> = RefCell::new(Queue::default());
}

/// Queues a lookup for `address` unless it was asked already or no source is on.
pub fn request(address: &str) {
    let address = address.to_lowercase();
    let on = people::settings();
    if address.is_empty() || !address.contains('@') || !(on.contact_photos || on.gravatar) {
        return;
    }

    QUEUE.with(|q| {
        let mut q = q.borrow_mut();
        if q.asked.insert(address.clone()) {
            q.waiting.push_back(address);
        }
    });

    pump();
}

/// A source was switched on or off: forget what was found and ask again for
/// every avatar on screen.
pub fn restart() {
    QUEUE.with(|q| {
        let mut q = q.borrow_mut();
        *q = Queue { round: q.round + 1, ..Queue::default() };
    });
    photos::clear_found();

    for address in photos::unresolved() {
        request(&address);
    }
}

/// Starts waiting lookups while fewer than [`MAX_PARALLEL`] run.
fn pump() {
    loop {
        let next = QUEUE.with(|q| {
            let mut q = q.borrow_mut();
            if q.running >= MAX_PARALLEL {
                return None;
            }

            let address = q.waiting.pop_front()?;
            q.running += 1;
            Some((address, q.round))
        });
        let Some((address, round)) = next else { return };

        relm4::spawn_local(async move {
            let lookup = address.clone();
            let bytes = relm4::spawn(async move { people::lookup(&lookup).await }).await.ok().flatten();

            // WARN: a late answer of an older round must not resurrect a
            // photo of a source the user just switched off.
            let current = QUEUE.with(|q| {
                let mut q = q.borrow_mut();
                let current = q.round == round;
                if current {
                    q.running -= 1;
                }
                current
            });

            if current {
                let texture = bytes.and_then(|b| gdk::Texture::from_bytes(&glib::Bytes::from_owned(b)).ok());
                photos::set_found(&address, texture);
                pump();
            }
        });
    }
}
