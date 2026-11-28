//! The body of one open message: a web view for HTML mail (sanitized, no
//! network until the user allows images), or the native text blocks when the
//! message has no HTML.

use std::cell::Cell;
use std::rc::Rc;

use relm4::adw;
use relm4::gtk;
use relm4::gtk::prelude::*;
use webkit6::prelude::*;
use webkit6::{UserContentInjectedFrames, UserContentManager, UserScript, UserScriptInjectionTime, WebView};

use super::ctx::Ctx;
use super::page::{self, HEIGHT_HANDLER, WORLD};
use super::web_env::{self, MsgState};
use super::{body, images_banner, quote, sanitize, web_setup};
use crate::mail::ThreadMessage;

/// Tallest the view grows. Past this the page scrolls inside the view,
/// because very tall web views fail to draw.
const MAX_HEIGHT: i32 = 10_000;

pub fn build(m: &ThreadMessage, ctx: &Rc<Ctx>) -> gtk::Box {
    let out = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let Some(html) = &m.html else {
        body::append_body(&out, &m.body);
        return out;
    };

    let mut clean = sanitize::clean(html);
    // NOTE: folding comes after sanitising and only adds our own static
    // markup (`<details>`), so the page still runs no script and loads nothing new.
    clean.html = quote::fold_html(&clean.html);
    let allowed = ctx.trusted.borrow().contains(&m.from_addr);
    let state = Rc::new(MsgState {
        ctx: ctx.clone(),
        msg_id: m.id.clone(),
        parts: m.attachments.clone(),
        images_allowed: Cell::new(allowed),
    });

    let view = new_view(state.clone(), &out);
    // NOTE: the theme is read once per open; switching it applies to messages opened afterwards.
    let dark = adw::StyleManager::default().is_dark();
    let shown = if allowed { clean.html.clone() } else { sanitize::blank_remote(&clean.html) };
    view.load_html(&page::document(&shown, dark), None);

    if clean.remote_images > 0 && !allowed {
        let (once, forever) = (view.downgrade(), view.downgrade());
        let (state_once, state_forever) = (state.clone(), state);
        let (html_once, html_forever) = (clean.html.clone(), clean.html);
        let addr = m.from_addr.clone();
        let ctx = ctx.clone();

        // Allowing images swaps in the page that points at the real addresses.
        let reveal = move |w: &gtk::glib::WeakRef<WebView>, s: &MsgState, html: &str| {
            s.images_allowed.set(true);
            if let Some(v) = w.upgrade() {
                v.load_html(&page::document(html, dark), None);
            }
        };
        let banner = images_banner::build(
            &m.from,
            { let reveal = reveal.clone(); move || reveal(&once, &state_once, &html_once) },
            move || {
                if let Err(e) = ctx.trusted.borrow_mut().add(&addr) {
                    tracing::warn!(error = %e, "could not save the trusted sender");
                }
                reveal(&forever, &state_forever, &html_forever);
            },
        );
        out.prepend(&banner);
    }
    out
}

/// The web view with its measuring hook; it is appended to `out`.
fn new_view(state: Rc<MsgState>, out: &gtk::Box) -> WebView {
    let content = UserContentManager::new();
    content.register_script_message_handler(HEIGHT_HANDLER, Some(WORLD));
    content.add_script(&UserScript::for_world(
        &page::measure_script(),
        UserContentInjectedFrames::TopFrame,
        UserScriptInjectionTime::End,
        WORLD,
        &[],
        &[],
    ));

    let view = web_env::new_view(state, &content);
    web_setup::harden(&view);
    // NOTE: the page is laid out to the pane's width, never the other way round;
    // fill the pane and ask for no width of our own.
    view.set_hexpand(true);
    view.set_halign(gtk::Align::Fill);
    view.set_vexpand(false);
    // NOTE: starts tiny; the first report from the page sets the real height.
    view.set_size_request(1, 1);
    out.append(&view);

    let capped = Rc::new(Cell::new(false));
    let weak = view.downgrade();
    let flag = capped.clone();
    content.connect_script_message_received(Some(HEIGHT_HANDLER), move |_, value| {
        let Some(view) = weak.upgrade() else { return };
        let h = value.to_int32();
        flag.set(h > MAX_HEIGHT);
        view.set_size_request(1, h.clamp(1, MAX_HEIGHT));
    });
    web_setup::forward_scroll(out, move || !capped.get());
    view
}
