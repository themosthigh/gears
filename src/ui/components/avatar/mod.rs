//! Round sender avatar: initials on a colour derived from the address.
//!
//! NOTE: nothing here touches the network. Photo sources such as Gravatar
//! would tell a third party which senders the user reads, so avatars are
//! always generated locally.

mod identity;

#[cfg(test)]
mod tests;

use relm4::adw;
use relm4::adw::prelude::*;

/// Account switcher button.
pub const TINY: i32 = 16;

/// Message list rows and account rows.
pub const SMALL: i32 = 28;

/// Reader message header.
pub const LARGE: i32 = 32;

/// Number of `.colorN` palette classes libadwaita ships (`color1`..`color14`).
const PALETTE: u32 = 14;

/// Builds an avatar for a sender: `from` may be `Name <addr>`, a bare name or
/// a bare address. Blank input shows the stock silhouette instead of initials.
pub fn avatar(from: &str, size: i32) -> adw::Avatar {
    let avatar = adw::Avatar::new(size, None, true);
    set_identity(&avatar, from);

    avatar
}

/// Re-targets an existing avatar, e.g. when the active account changes.
pub fn set_identity(avatar: &adw::Avatar, from: &str) {
    let who = identity::parse(from);

    // NOTE: libadwaita derives the initials from the first letters of the
    // words in `text`, so the already computed initials are spaced apart.
    let text = who.initials().chars().map(String::from).collect::<Vec<_>>().join(" ");
    avatar.set_text(Some(&text));

    // WARN: `set_text` re-picks a colour from the *text* hash, which would
    // make one sender look different across name spellings. Override it
    // after every text change with the address-based one.
    for n in 1..=PALETTE {
        avatar.remove_css_class(&format!("color{n}"));
    }
    avatar.add_css_class(&format!("color{}", who.color_index(PALETTE)));
}
