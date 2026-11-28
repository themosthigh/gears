//! The one avatar resolver: every place that shows a person asks here, and
//! only the [`Size`] differs between them.
//!
//! Avatars always start as local initials. Photos arrive later, in order:
//! the user's own accounts (handed over through [`set_own_photo`]), their
//! Google contacts, then Gravatar when the user opted in. The lookup runs in
//! the background (see `lookup`) and updates avatars already on screen.

mod identity;
mod lookup;
mod photos;
mod size;

#[cfg(test)]
mod tests;

use relm4::adw;
use relm4::adw::prelude::*;
use relm4::gtk::gdk;

pub use identity::compose;
pub use size::Size;

/// Number of `.colorN` palette classes libadwaita ships (`color1`..`color14`).
const PALETTE: u32 = 14;

/// What an avatar shows for one identity.
#[derive(Debug, PartialEq)]
pub struct Resolved<P = gdk::Texture> {
    /// Up to two letters; empty means "show the stock silhouette".
    pub initials: String,

    /// Palette slot `1..=14`, stable per address.
    pub colour: u32,

    /// Own account photo, or one already found for this address.
    pub photo: Option<P>,
}

/// Resolves `who` (`Name <addr>`, a bare name or a bare address).
pub fn resolve(who: &str) -> Resolved {
    resolve_in(who, |address| photos::photo_for(address))
}

/// `resolve` with the own-photo lookup passed in, so tests need no GTK.
fn resolve_in<P>(who: &str, own: impl Fn(&str) -> Option<P>) -> Resolved<P> {
    let who = identity::parse(who);

    Resolved { initials: who.initials(), colour: who.color_index(PALETTE), photo: own(who.address()) }
}

/// Builds an avatar for `who`; it follows later photo arrivals by itself.
pub fn build(who: &str, size: Size) -> adw::Avatar {
    let avatar = adw::Avatar::new(size.pixels(), None, true);
    retarget(&avatar, who);

    avatar
}

/// Points an existing avatar at someone else, e.g. the active account changed.
pub fn retarget(avatar: &adw::Avatar, who: &str) {
    let resolved = resolve(who);

    // NOTE: libadwaita derives the initials from the first letters of the
    // words in `text`, so the already computed initials are spaced apart.
    let text = resolved.initials.chars().map(String::from).collect::<Vec<_>>().join(" ");
    avatar.set_text(Some(&text));

    // WARN: `set_text` re-picks a colour from the *text* hash, which would
    // make one sender look different across name spellings. Override it
    // after every text change with the address-based one.
    for n in 1..=PALETTE {
        avatar.remove_css_class(&format!("color{n}"));
    }
    avatar.add_css_class(&format!("color{}", resolved.colour));

    avatar.set_custom_image(resolved.photo.as_ref());

    let address = identity::parse(who).address().to_string();
    photos::track(avatar, &address);

    // NOTE: a photo found later reaches this avatar through the live
    // tracking above; nothing else is needed at the call site.
    if resolved.photo.is_none() {
        lookup::request(&address);
    }
}

/// The photo switches in Settings changed: forget found photos and look again.
pub fn photo_sources_changed() {
    lookup::restart();
}

/// A signed-in account's Google photo arrived (`None`: it has none or the
/// account was removed). Avatars already on screen update in place.
pub fn set_own_photo(email: &str, photo: Option<gdk::Texture>) {
    photos::set_own(email, photo);
}
