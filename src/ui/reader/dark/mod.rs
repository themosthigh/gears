//! Dark mode for message bodies. Pure string work, no widgets, so all of it
//! is tested without a display. The reader asks [`Body`] which [`Look`] a
//! message gets and which markup to put on that page.
//!
//! Pipeline: sanitise (`sanitize`) -> classify (`analyse`) -> maybe recolour
//! (`adapt`) -> wrap in the page (`page`). Nothing here loosens the sanitiser
//! or the page's CSP, and nothing runs script from the message.

use std::cell::OnceCell;

mod adapt;
mod analyse;
#[cfg(test)]
mod check;
mod chip;
mod choose;
mod color;
mod css;
#[cfg(test)]
mod fixtures;
mod names;
mod oklab;
mod paint;
mod remap;
mod scan;

pub use analyse::Kind;
pub use choose::Look;

use color::Rgb;
use crate::prefs::BodyTheme;

/// The dark page's colours. Equal to `palette::SURFACE_DARK` / `web::DARK` (tested).
const CANVAS: Rgb = Rgb::new(27, 27, 27);
const TEXT: Rgb = Rgb::new(0xf2, 0xf2, 0xf2);
const LINK: Rgb = Rgb::new(0x81, 0xd0, 0xff);

/// Recolours sanitised `html` for the dark page; `None` past the size or
/// time budget (the caller then shows the original on white).
pub fn adapt_html(html: &str) -> Option<String> {
    let mut pal = paint::Pal::new(CANVAS, TEXT, LINK);
    // WARN: a panic here must not take the reader down; it falls back like a blown budget.
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| adapt::adapt(html, &mut pal, adapt::Budget::DEFAULT))).ok().flatten()
}

pub fn classify(html: &str) -> Kind {
    analyse::analyse(html).0
}

/// One message's sanitised markup, its kind, and (once asked for) the adapted markup.
pub struct Body {
    html: String,
    kind: Kind,
    adapted: OnceCell<Option<String>>,
}

impl Body {
    pub fn new(html: String) -> Self {
        let kind = classify(&html);
        Self { html, kind, adapted: OnceCell::new() }
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// The look and the markup to load for the current theme and policy.
    /// An adaptation that blew its budget shows the original on white instead.
    pub fn resolve(&self, dark: bool, policy: BodyTheme) -> (Look, &str) {
        match choose::choose(dark, self.kind, policy) {
            Look::Adapted => match self.adapted.get_or_init(|| adapt_html(&self.html)) {
                Some(h) => (Look::Adapted, h),
                None => (Look::Paper, &self.html),
            },
            look => (look, &self.html),
        }
    }
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;
