//! Which places are asked for a sender's photo, and in what order.
//!
//! The full order is: own account (already resolved in memory by the avatar
//! resolver), Google contacts, Gravatar when enabled, else initials.

use super::Settings;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// A photo URL from this account's contacts index.
    Contacts { account: String, url: String },
    Gravatar,
}

/// The sources to try for one address, best first. `contact` is the index hit
/// (account email, url); `gravatar_missed` is a still valid negative answer.
pub fn plan(settings: &Settings, contact: Option<(String, String)>, gravatar_missed: bool) -> Vec<Source> {
    let mut sources = Vec::new();

    if settings.contact_photos
        && let Some((account, url)) = contact
    {
        sources.push(Source::Contacts { account, url });
    }
    if settings.gravatar && !gravatar_missed {
        sources.push(Source::Gravatar);
    }

    sources
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit() -> Option<(String, String)> {
        Some(("me@x.io".into(), "https://h.example/p".into()))
    }

    #[test]
    fn contacts_come_before_gravatar() {
        let both = Settings { contact_photos: true, gravatar: true };

        assert_eq!(
            plan(&both, hit(), false),
            [Source::Contacts { account: "me@x.io".into(), url: "https://h.example/p".into() }, Source::Gravatar]
        );
    }

    #[test]
    fn switches_and_misses_remove_sources() {
        let off = Settings::default();
        let gravatar = Settings { contact_photos: false, gravatar: true };

        assert!(plan(&off, hit(), false).is_empty());
        assert_eq!(plan(&gravatar, hit(), false), [Source::Gravatar]);
        assert!(plan(&gravatar, None, true).is_empty());
    }
}
