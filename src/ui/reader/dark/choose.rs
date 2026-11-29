//! Which look a message gets: the kind of mail, the default policy from the
//! settings and what the reader chose for this message in this session.

use super::analyse::Kind;
use crate::prefs::BodyTheme;

/// How the message page is painted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// The theme's own colours (light or dark), author colours untouched.
    Theme { dark: bool },
    /// The original on a framed white card.
    Paper,
    /// Author colours remapped onto the dark theme.
    Adapted,
}

/// The look for a message. Light themes never change anything: mail is
/// designed for light.
pub fn choose(dark: bool, kind: Kind, policy: BodyTheme) -> Look {
    if !dark {
        return Look::Theme { dark: false };
    }

    // "Themed" is the theme itself for plain mail and the adapted colours otherwise.
    let themed = if kind == Kind::Plain { Look::Theme { dark: true } } else { Look::Adapted };
    match policy {
        BodyTheme::OriginalOnWhite => Look::Paper,
        BodyTheme::FollowTheme => themed,
        BodyTheme::Adapt => if kind == Kind::Designed { Look::Paper } else { themed },
    }
}
