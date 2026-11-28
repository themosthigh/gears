//! Photos by address (own accounts and other people) and the avatars waiting
//! for them.
//!
//! NOTE: GTK objects live on the main thread, so the registry is a
//! thread-local. Avatars are tracked through weak references: a photo that
//! arrives after a row was built still lands on it, and rows that are gone
//! cost nothing but a dead entry that the next sweep drops.

use std::cell::RefCell;
use std::collections::HashMap;

use relm4::adw;
use relm4::adw::prelude::*;
use relm4::gtk::gdk;
use relm4::gtk::glib;

/// An avatar on screen and the address it currently shows.
struct Live {
    avatar: glib::WeakRef<adw::Avatar>,
    address: String,
}

#[derive(Default)]
struct Registry {
    /// Lowercased account address -> decoded Google photo.
    photos: HashMap<String, gdk::Texture>,

    /// Lowercased address of someone else -> photo found by the people lookup.
    found: HashMap<String, gdk::Texture>,
    live: Vec<Live>,

    /// Size of `live` after the last sweep, so sweeping stays amortised.
    swept_at: usize,
}

thread_local! {
    static REGISTRY: RefCell<Registry> = RefCell::new(Registry::default());
}

/// Own-account lookup: addresses are compared case-insensitively, `map` keys
/// are lowercase. Generic so the matching rule is testable without GTK.
pub fn find<P: Clone>(map: &HashMap<String, P>, address: &str) -> Option<P> {
    if address.is_empty() { None } else { map.get(&address.to_lowercase()).cloned() }
}

/// Source order for one address: an own account's photo always wins over
/// one found for the same address by the people lookup.
pub fn pick<P>(own: Option<P>, found: Option<P>) -> Option<P> {
    own.or(found)
}

/// Photo to show for this address, if one is known.
pub fn photo_for(address: &str) -> Option<gdk::Texture> {
    REGISTRY.with(|r| {
        let r = r.borrow();

        pick(find(&r.photos, address), find(&r.found, address))
    })
}

/// Addresses of avatars on screen that show no photo (yet).
pub fn unresolved() -> Vec<String> {
    REGISTRY.with(|r| {
        let r = r.borrow();
        let wanted = r.live.iter().filter(|l| l.avatar.upgrade().is_some());

        wanted.map(|l| l.address.clone()).filter(|a| !a.is_empty() && !r.photos.contains_key(a) && !r.found.contains_key(a)).collect()
    })
}

/// Starts (or moves) tracking `avatar` as showing `address`.
pub fn track(avatar: &adw::Avatar, address: &str) {
    REGISTRY.with(|r| {
        let mut r = r.borrow_mut();

        match r.live.iter_mut().find(|l| l.avatar.upgrade().as_ref() == Some(avatar)) {
            Some(known) => known.address = address.to_lowercase(),
            None => r.live.push(Live { avatar: avatar.downgrade(), address: address.to_lowercase() }),
        }

        // Sweep dead entries only once the list doubled since the last time.
        if r.live.len() >= r.swept_at.max(64) * 2 {
            r.live.retain(|l| l.avatar.upgrade().is_some());
            r.swept_at = r.live.len();
        }
    });
}

/// Stores (or with `None` forgets) an account's photo and updates every
/// avatar already showing that address.
pub fn set_own(address: &str, photo: Option<gdk::Texture>) {
    let key = address.to_lowercase();

    REGISTRY.with(|r| {
        match &photo {
            Some(p) => r.borrow_mut().photos.insert(key.clone(), p.clone()),
            None => r.borrow_mut().photos.remove(&key),
        };
    });

    refresh(&key);
}

/// A photo found for someone else arrived (or `None` to forget it).
pub fn set_found(address: &str, photo: Option<gdk::Texture>) {
    let key = address.to_lowercase();

    REGISTRY.with(|r| {
        match &photo {
            Some(p) => r.borrow_mut().found.insert(key.clone(), p.clone()),
            None => r.borrow_mut().found.remove(&key),
        };
    });

    refresh(&key);
}

/// Forgets every found photo (a source was switched off) and resets the
/// avatars showing one.
pub fn clear_found() {
    let keys: Vec<String> = REGISTRY.with(|r| r.borrow_mut().found.drain().map(|(k, _)| k).collect());

    for key in keys {
        refresh(&key);
    }
}

/// Re-applies the best photo to every live avatar showing `key`.
fn refresh(key: &str) {
    let photo = photo_for(key);

    REGISTRY.with(|r| {
        let mut r = r.borrow_mut();
        r.live.retain(|l| l.avatar.upgrade().is_some());

        for l in r.live.iter().filter(|l| l.address == key) {
            if let Some(a) = l.avatar.upgrade() {
                a.set_custom_image(photo.as_ref());
            }
        }
    });
}
