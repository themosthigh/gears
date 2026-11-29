//! Wraps sanitized message HTML into the page the web view loads: the
//! policy meta, the reader's base style, and the measuring hook. Pure
//! strings, so it is tested without a display.

use super::sanitize::CSP;
use super::palette::{self, web::{self as web_palette, QUOTE_BORDER}};

#[path = "dark/mod.rs"]
pub mod dark;

pub use dark::Look;

/// Name of the script message handler the height reports arrive on.
pub const HEIGHT_HANDLER: &str = "gearsHeight";
/// Isolated JavaScript world of our own script; the page never sees it.
pub const WORLD: &str = "gears";
/// Id of the element whose height is the message's height.
const ROOT_ID: &str = "gears-root";

/// Runs in the isolated world only. Reports the height of the page root now
/// and whenever it changes (images arriving, the window being resized), after
/// shrinking content that is wider than the view (fixed-width newsletter
/// tables) to fit it, so nothing is cut off.
// NOTE: the page itself cannot run scripts (CSP `script-src 'none'` and the
// sanitizer); this one is injected by the application.
pub fn measure_script() -> String {
    format!(
        "(function(){{var r=document.getElementById('{ROOT_ID}');if(!r)return;\
         var s=function(){{r.style.zoom=1;var w=r.scrollWidth,c=document.documentElement.clientWidth;\
         if(c>0&&w>c)r.style.zoom=c/w;\
         window.webkit.messageHandlers.{HEIGHT_HANDLER}.postMessage(Math.ceil(r.getBoundingClientRect().height));}};\
         new ResizeObserver(s).observe(r);window.addEventListener('resize',s);s();}})();"
    )
}

/// Layout rules that keep any message inside the view's width. The view is
/// sized by the pane, so the page must never push back.
// WARN: do not add `min-width`/`width` in px here; wide author content is
// clipped by `overflow-x:hidden` and scaled down by the measuring script.
const FIT_CSS: &str = "html,body{max-width:100%;overflow-x:hidden}\
    body{overflow-wrap:anywhere;word-break:break-word}\
    a,td,th,p,li,div,span{overflow-wrap:anywhere}\
    img,video,svg,canvas{max-width:100%;height:auto}\
    table{max-width:100%;table-layout:auto}\
    pre,code{white-space:pre-wrap;overflow-wrap:anywhere;max-width:100%}";

/// The framed white card designed mail sits on in dark mode: it reads as a
/// deliberate sheet of paper, not as a hole in the dark page.
// NOTE: the frame lives on the root element, so the measuring script counts it in the height.
const PAPER_CSS: &str = "#gears-root{background:#fff;color:#1f1f1f;border:1px solid rgba(0,0,0,.16);\
    border-radius:8px;padding:10px 12px;box-sizing:border-box}";

/// The page for `body` painted as `look` (see `dark::choose`).
pub fn document(body: &str, look: Look) -> String {
    let dark = matches!(look, Look::Theme { dark: true } | Look::Adapted);
    let scheme = if dark { "dark" } else { "light" };
    // NOTE: the page paints the reader's one shared surface (see `palette::SURFACE_DARK`), also around
    // paper cards, which only exist in the dark app. It matches what the pane behind it shows.
    let surface = palette::surface(look != Look::Theme { dark: false });
    let (text, extra) = match look {
        Look::Theme { dark: true } => ("CanvasText".to_string(), String::new()),
        Look::Theme { dark: false } => ("#1f1f1f".to_string(), String::new()),
        Look::Paper => ("#1f1f1f".to_string(), PAPER_CSS.to_string()),
        // NOTE: the colours here are the ones the adaptation measured its contrast against.
        Look::Adapted => (web_palette::DARK.text.to_string(), format!("a:link,a:visited{{color:{}}}", web_palette::DARK.focus)),
    };
    let canvas = format!("background:{surface};color:{text}");

    let fold = web_palette::fold_css(dark);

    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\">\
         <meta http-equiv=\"Content-Security-Policy\" content=\"{CSP}\">\
         <style>:root{{color-scheme:{scheme}}}\
         html,body{{margin:0;padding:0;{canvas}}}\
         body{{font:14px/1.5 system-ui,sans-serif}}\
         #{ROOT_ID}{{display:flow-root;padding:0 0 4px 0}}{FIT_CSS}{fold}{extra}\
         blockquote{{margin-left:0;padding-left:12px;border-left:3px solid {QUOTE_BORDER}}}\
         </style></head><body><div id=\"{ROOT_ID}\">{body}</div></body></html>"
    )
}

#[cfg(test)]
mod tests {
    use fake::Fake;
    use fake::faker::lorem::en::Sentence;

    use super::*;

    fn generate_sample_text() -> String {
        Sentence(3..6).fake()
    }

    #[test]
    fn every_page_carries_the_policy_before_the_content() {
        let text = generate_sample_text();
        let doc = document(&format!("<p>{text}</p>"), Look::Theme { dark: false });

        let (policy, content) = (doc.find("Content-Security-Policy").unwrap(), doc.find(&text).unwrap());
        assert!(policy < content);
        assert!(doc.contains("default-src 'none'"));
        assert!(doc.contains("id=\"gears-root\""));
    }

    #[test]
    fn themed_markup_follows_the_dark_theme() {
        let doc = document(&format!("<p>{}</p>", generate_sample_text()), Look::Theme { dark: true });
        assert!(doc.contains("color-scheme:dark") && doc.contains("CanvasText") && !doc.contains("#fff"));
    }

    #[test]
    fn paper_is_a_framed_white_card_on_the_dark_page() {
        let doc = document("<table><tr><td style=\"color:#000\">x</td></tr></table>", Look::Paper);
        assert!(doc.contains("color-scheme:light") && doc.contains("background:#fff"));
        assert!(doc.contains("border-radius:8px") && doc.contains("box-sizing:border-box"));
    }

    #[test]
    fn adapted_mail_is_dark_with_the_measured_colours() {
        let doc = document("<p>x</p>", Look::Adapted);
        assert!(doc.contains("color-scheme:dark") && !doc.contains("background:#fff"));
        assert!(doc.contains(&format!("color:{}", web_palette::DARK.text)));
        assert!(doc.contains(&format!("a:link,a:visited{{color:{}}}", web_palette::DARK.focus)));
    }

    #[test]
    fn light_mode_never_goes_dark() {
        let doc = document("<p>x</p>", Look::Theme { dark: false });
        assert!(doc.contains("color-scheme:light") && !doc.contains("border-radius:8px"));
    }

    #[test]
    fn long_unbreakable_content_cannot_widen_the_page() {
        let doc = document("<p>x</p>", Look::Theme { dark: false });
        for rule in ["overflow-wrap:anywhere", "overflow-x:hidden", "max-width:100%", "pre-wrap"] {
            assert!(doc.contains(rule), "missing {rule}");
        }
        assert!(doc.contains("table{max-width:100%"));
        assert!(doc.contains("img,video,svg,canvas{max-width:100%"));
    }

    #[test]
    fn the_page_styles_the_fold_chip_and_adds_no_script() {
        let doc = document("<p>x</p>", Look::Theme { dark: false });
        assert!(doc.contains("details.gears-fold>summary") && doc.contains("script-src 'none'"));
        assert!(!doc.contains("<script"));
    }

    #[test]
    fn the_page_does_not_pad_the_right_edge() {
        assert!(document("<p>x</p>", Look::Theme { dark: false }).contains("padding:0 0 4px 0"));
    }

    #[test]
    fn the_script_scales_wide_content_and_follows_resizes() {
        let js = measure_script();
        assert!(js.contains("style.zoom") && js.contains("scrollWidth") && js.contains("'resize'"));
    }

    #[test]
    fn the_script_reports_to_the_registered_handler() {
        let js = measure_script();
        assert!(js.contains(HEIGHT_HANDLER) && js.contains("ResizeObserver") && js.contains(ROOT_ID));
    }
}
