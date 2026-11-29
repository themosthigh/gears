//! Widget side of dark mode for one message body: paints the page for the
//! current theme and policy, and repaints when the theme flips (system
//! setting or the Appearance choice). The decisions themselves are pure and
//! live in `page::dark`.

use std::rc::Rc;

use relm4::adw;
use relm4::gtk::prelude::*;
use webkit6::prelude::*;
use webkit6::WebView;

use super::super::page::dark::Body;
use super::super::page;
use super::super::sanitize;
use super::super::web_env::MsgState;
use crate::prefs;

/// Paints `view` now and whenever the theme changes; returns the repaint
/// closure (the "Load images" banner calls it after allowing images).
///
/// NOTE: repainting reloads the page markup in the web view only; the
/// message is not fetched, sanitised or adapted again.
pub fn attach(view: &WebView, body: Rc<Body>, state: Rc<MsgState>) -> Rc<dyn Fn()> {
    let weak = view.downgrade();

    let paint: Rc<dyn Fn()> = Rc::new(move || {
        let Some(view) = weak.upgrade() else { return };
        let (look, html) = body.resolve(adw::StyleManager::default().is_dark(), prefs::body_theme());

        // Remote images stay blanked until the user allows them (see `sanitize::blank_remote`).
        let html = if state.images_allowed.get() { html.to_string() } else { sanitize::blank_remote(html) };
        view.load_html(&page::document(&html, look), None);
    });
    paint();

    let on_theme = {
        let paint = paint.clone();
        adw::StyleManager::default().connect_dark_notify(move |_| paint())
    };

    // The message closing drops the web view; the global theme signal must not keep calling into it.
    let id = std::cell::Cell::new(Some(on_theme));
    view.connect_destroy(move |_| {
        if let Some(id) = id.take() {
            adw::StyleManager::default().disconnect(id);
        }
    });
    paint
}
