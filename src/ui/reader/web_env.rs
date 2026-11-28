//! The one web context all message views share, and the two custom URL
//! schemes that are the only way a page can get an image:
//! `gears-cid` (parts of the message itself, no network) and `gears-img`
//! (remote images, fetched by our own code once the user allowed them).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use relm4::gtk::{gio, glib};
use webkit6::prelude::*;
use webkit6::{NetworkSession, URISchemeRequest, WebContext, WebView};

use super::ctx::Ctx;
use super::sanitize::{self, CID_SCHEME, REMOTE_SCHEME};
use crate::mail::Attachment;

/// Requests that passed the image gate; lets a display test prove that
/// nothing is asked for before the user allows images.
#[cfg(test)]
pub static REMOTE_ALLOWED_REQUESTS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Everything the scheme handlers need to answer for one message's view.
pub struct MsgState {
    pub ctx: Rc<Ctx>,
    pub msg_id: String,
    pub parts: Vec<Attachment>,
    /// Flipped by "Load images" or because the sender is trusted.
    pub images_allowed: Cell<bool>,
}

struct Env {
    context: WebContext,
    session: NetworkSession,
    /// Views alive right now. Weak, so a destroyed message frees its state
    /// the next time the list is pruned.
    views: RefCell<Vec<(glib::WeakRef<WebView>, Rc<MsgState>)>>,
}

thread_local! {
    static ENV: Env = Env::new();
}

impl Env {
    fn new() -> Self {
        let context = WebContext::new();
        context.register_uri_scheme(REMOTE_SCHEME, |req| ENV.with(|e| e.serve(req)));
        context.register_uri_scheme(CID_SCHEME, |req| ENV.with(|e| e.serve(req)));
        // NOTE: ephemeral means no cookies, cache or storage ever reach the disk.
        Self { context, session: NetworkSession::new_ephemeral(), views: RefCell::default() }
    }

    fn state_of(&self, req: &URISchemeRequest) -> Option<Rc<MsgState>> {
        let view = req.web_view()?;
        self.views.borrow().iter().find(|(w, _)| w.upgrade().as_ref() == Some(&view)).map(|(_, s)| s.clone())
    }

    fn serve(&self, req: &URISchemeRequest) {
        let Some(state) = self.state_of(req) else { return fail(req, "unknown view") };
        let path = req.path().map(|p| p.to_string()).unwrap_or_default();

        match req.scheme().as_deref() {
            Some(REMOTE_SCHEME) => remote(req, &state, &path),
            Some(CID_SCHEME) => inline(req, &state, &path),
            _ => fail(req, "unknown scheme"),
        }
    }
}

/// A view for `state`, wired to the shared context and the ephemeral session.
pub fn new_view(state: Rc<MsgState>, content: &webkit6::UserContentManager) -> WebView {
    ENV.with(|e| {
        let view = WebView::builder().web_context(&e.context).network_session(&e.session).user_content_manager(content).build();

        let mut views = e.views.borrow_mut();
        views.retain(|(w, _)| w.upgrade().is_some());
        views.push((view.downgrade(), state));
        view
    })
}

fn fail(req: &URISchemeRequest, why: &str) {
    req.finish_error(&mut glib::Error::new(glib::FileError::Failed, why));
}

fn finish(req: &URISchemeRequest, bytes: Vec<u8>, mime: &str) {
    let len = bytes.len() as i64;
    let stream = gio::MemoryInputStream::from_bytes(&glib::Bytes::from_owned(bytes));
    req.finish(&stream, len, Some(mime));
}

/// `gears-img`: only when the user allowed images for this message.
fn remote(req: &URISchemeRequest, state: &MsgState, path: &str) {
    // WARN: this check is the gate. The blanked page variant never asks
    // for these URLs; a request that gets here anyway is refused.
    if !state.images_allowed.get() {
        return fail(req, "remote images are blocked");
    }
    #[cfg(test)]
    REMOTE_ALLOWED_REQUESTS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let Some(url) = sanitize::decode_remote(path) else { return fail(req, "bad image address") };

    let req = req.clone();
    state.ctx.fetch_remote(url, move |res| match res {
        Ok(img) => finish(&req, img.bytes, &img.mime),
        Err(e) => fail(&req, &e),
    });
}

/// `gears-cid`: an inline image of this very message, never the network.
fn inline(req: &URISchemeRequest, state: &MsgState, path: &str) {
    let cid = glib::Uri::unescape_string(&sanitize::cid_of(path), None).map(|s| s.to_string()).unwrap_or_default();
    let part = state.parts.iter().find(|a| a.content_id.as_deref() == Some(cid.as_str()) && a.mime.starts_with("image/") && !a.mime.contains("svg"));
    let Some(part) = part else { return fail(req, "no such inline image") };

    let (req, mime) = (req.clone(), part.mime.clone());
    state.ctx.fetch_part(state.msg_id.clone(), part.id.clone(), move |res| match res {
        Ok(bytes) => finish(&req, bytes, &mime),
        Err(e) => fail(&req, &e.to_string()),
    });
}
