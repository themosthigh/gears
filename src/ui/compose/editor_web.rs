//! The composer's own locked-down web view. Deliberately separate from the
//! reader's: this page is editable and receives pasted markup, so it gets no
//! way out (no navigation, not even to open links) and no network.

use std::cell::OnceCell;

use relm4::gtk;
use webkit6::prelude::*;
use webkit6::{
    NetworkSession, PolicyDecisionType, Settings, UserContentInjectedFrames, UserContentManager, UserScript,
    UserScriptInjectionTime, WebContext, WebView,
};

use super::editor_page::{HANDLER, WORLD, report_script};

thread_local! {
    /// One context and one ephemeral session for every editor: no cookies,
    /// cache or storage ever reach the disk, and no custom URL schemes exist.
    static ENV: OnceCell<(WebContext, NetworkSession)> = const { OnceCell::new() };
}

/// Only the app loading its own page (`load_html` has the address
/// `about:blank`) may navigate. Links, drops and redirects never do.
pub fn allow_navigation(uri: &str, by_app: bool) -> bool {
    by_app && uri.starts_with("about:")
}

pub fn settings() -> Settings {
    let s = Settings::new();
    // NOTE: JavaScript stays on for the API (our script and its message
    // handler) but is off for markup, so nothing pasted can run.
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
    // WARN: clipboard access from page script stays off; pasting goes
    // through the user's own paste, which our paste handler then cleans.
    s.set_javascript_can_access_clipboard(false);
    s
}

/// Turns spell checking on or off for every composer view.
pub fn set_spell_check(on: bool) {
    ENV.with(|env| {
        let (context, _) = env.get_or_init(|| (WebContext::new(), NetworkSession::new_ephemeral()));
        context.set_spell_checking_enabled(on);
    });
}

/// An editable view whose reports (JSON text) go to `on_report`.
pub fn new_view(on_report: impl Fn(String) + 'static) -> WebView {
    let content = UserContentManager::new();
    content.register_script_message_handler(HANDLER, Some(WORLD));
    content.add_script(&UserScript::for_world(
        &report_script(),
        UserContentInjectedFrames::TopFrame,
        UserScriptInjectionTime::End,
        WORLD,
        &[],
        &[],
    ));
    // NOTE: the payload is only ever parsed as data (see `compose::report`).
    content.connect_script_message_received(Some(HANDLER), move |_, value| {
        if value.is_string() {
            on_report(value.to_str().to_string());
        }
    });

    let view = ENV.with(|env| {
        let (context, session) = env.get_or_init(|| (WebContext::new(), NetworkSession::new_ephemeral()));
        WebView::builder().web_context(context).network_session(session).user_content_manager(&content).build()
    });

    view.set_settings(&settings());
    view.set_editable(true);
    view.set_background_color(&gtk::gdk::RGBA::new(0.0, 0.0, 0.0, 0.0));
    harden(&view);
    view
}

fn harden(view: &WebView) {
    view.connect_decide_policy(|_, decision, kind| {
        let nav = match kind {
            PolicyDecisionType::NavigationAction | PolicyDecisionType::NewWindowAction => {
                decision.downcast_ref::<webkit6::NavigationPolicyDecision>().and_then(|d| d.navigation_action())
            }
            _ => return false,
        };
        let Some(mut action) = nav else { return false };

        let uri = action.request().and_then(|r| r.uri()).map(|u| u.to_string()).unwrap_or_default();
        let by_app = kind == PolicyDecisionType::NavigationAction && action.navigation_type() == webkit6::NavigationType::Other;

        if allow_navigation(&uri, by_app) {
            decision.use_();
        } else {
            decision.ignore();
        }
        true
    });

    // TODO: offer a cut/copy/paste/spelling menu of our own; the stock one
    // carries "open link", "save image" and similar entries.
    view.connect_context_menu(|_, _, _| true);
    view.connect_permission_request(|_, req| {
        req.deny();
        true
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_apps_own_page_may_navigate() {
        assert!(allow_navigation("about:blank", true));
        for (uri, by_app) in [("about:blank", false), ("https://a.io", true), ("file:///etc/passwd", true), ("javascript:1", true), ("", true)] {
            assert!(!allow_navigation(uri, by_app), "{uri} {by_app}");
        }
    }
}
