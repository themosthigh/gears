//! Locks a message web view down: no storage, no media, no navigation, no
//! menus, no permission prompts. Page scripts never run; only our own
//! measuring script does, in an isolated world.

use relm4::gtk;
use relm4::gtk::prelude::*;
use webkit6::prelude::*;
use webkit6::{PolicyDecisionType, Settings, WebView};

/// Links that may leave the app. Everything else (file:, data:, javascript:
/// and so on) is dropped silently.
pub fn may_open(uri: &str) -> bool {
    let lower = uri.trim().to_ascii_lowercase();
    ["https://", "http://", "mailto:"].iter().any(|s| lower.starts_with(s))
}

/// Whether a navigation is the app loading its own page (`load_html` has no
/// base, so the page's address is `about:blank`).
fn is_own_page(uri: &str) -> bool {
    uri.starts_with("about:")
}

pub fn settings() -> Settings {
    let s = Settings::new();
    // NOTE: JavaScript stays on for the API (our injected script and its
    // message handler) but is off for everything the message contains.
    s.set_enable_javascript(true);
    s.set_enable_javascript_markup(false);

    s.set_enable_html5_local_storage(false);
    s.set_enable_html5_database(false);
    s.set_enable_offline_web_application_cache(false);
    s.set_enable_page_cache(false);
    s.set_enable_media(false);
    s.set_enable_mediasource(false);
    s.set_enable_media_stream(false);
    s.set_enable_webaudio(false);
    s.set_enable_webgl(false);
    s.set_enable_webrtc(false);
    s.set_enable_encrypted_media(false);
    s.set_enable_dns_prefetching(false);
    s.set_enable_hyperlink_auditing(false);
    s.set_enable_site_specific_quirks(false);
    s.set_enable_developer_extras(false);
    s.set_allow_file_access_from_file_urls(false);
    s.set_allow_universal_access_from_file_urls(false);
    s.set_allow_modal_dialogs(false);
    s.set_javascript_can_open_windows_automatically(false);
    s.set_javascript_can_access_clipboard(false);
    s
}

/// Connects the policies. The view only ever shows the page it was given.
pub fn harden(view: &WebView) {
    view.set_settings(&settings());
    // The page is drawn on the reader's own background (see `page`).
    view.set_background_color(&gtk::gdk::RGBA::new(0.0, 0.0, 0.0, 0.0));

    view.connect_decide_policy(|_, decision, kind| {
        let nav = match kind {
            PolicyDecisionType::NavigationAction | PolicyDecisionType::NewWindowAction => {
                decision.downcast_ref::<webkit6::NavigationPolicyDecision>().and_then(|d| d.navigation_action())
            }
            // Responses (the page itself, images) follow the default rules.
            _ => return false,
        };
        let Some(mut action) = nav else { return false };
        let uri = action.request().and_then(|r| r.uri()).map(|u| u.to_string()).unwrap_or_default();

        // NOTE: only the app's own `load_html` counts; a clicked link to
        // `about:` something is still a link and gets dropped below.
        let by_app = action.navigation_type() == webkit6::NavigationType::Other;
        if kind == PolicyDecisionType::NavigationAction && by_app && is_own_page(&uri) {
            decision.use_();
            return true;
        }
        // Anything else is a link or a redirect: hand safe ones to the browser.
        if may_open(&uri) {
            if let Err(e) = open::that(&uri) {
                tracing::warn!(error = %e, "could not open a link");
            }
        }
        decision.ignore();
        true
    });

    // No "open in new window", "save image" or "copy link" entries.
    view.connect_context_menu(|_, _, _| true);
    view.connect_permission_request(|_, req| {
        req.deny();
        true
    });
}

/// Hands vertical scrolling to the surrounding scrolled window while the
/// view shows its whole page, so the thread scrolls as one document.
pub fn forward_scroll(into: &gtk::Box, whole_page: impl Fn() -> bool + 'static) {
    let scroll = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
    scroll.set_propagation_phase(gtk::PropagationPhase::Capture);

    let from = into.clone();
    scroll.connect_scroll(move |_, _, dy| {
        if !whole_page() {
            return gtk::glib::Propagation::Proceed;
        }
        let Some(outer) = from.ancestor(gtk::ScrolledWindow::static_type()).and_downcast::<gtk::ScrolledWindow>() else {
            return gtk::glib::Propagation::Proceed;
        };
        let adj = outer.vadjustment();
        adj.set_value(adj.value() + dy * adj.page_size().powf(2.0 / 3.0));
        gtk::glib::Propagation::Stop
    });
    into.add_controller(scroll);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_web_and_mail_links_leave_the_app() {
        for ok in ["https://a.io/x", "HTTP://a.io", "mailto:a@b.io"] {
            assert!(may_open(ok), "{ok}");
        }
        for bad in ["file:///etc/passwd", "javascript:1", "data:text/html,x", "gears-img:///a", "about:blank", ""] {
            assert!(!may_open(bad), "{bad}");
        }
    }

    #[test]
    fn only_the_blank_page_is_our_own() {
        assert!(is_own_page("about:blank"));
        assert!(!is_own_page("https://a.io/"));
    }
}
