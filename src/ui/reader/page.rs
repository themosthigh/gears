//! Wraps sanitized message HTML into the page the web view loads: the
//! policy meta, the reader's base style, and the measuring hook. Pure
//! strings, so it is tested without a display.

use super::sanitize::CSP;
use super::palette::web::{self as web_palette, QUOTE_BORDER};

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

/// Messages without any author colours or layout tables look right in the
/// theme's own colours; everything else was designed for white paper.
pub fn follows_theme(html: &str) -> bool {
    let lower = html.to_ascii_lowercase();
    !["color", "background", "<table", "<font"].iter().any(|k| lower.contains(k))
}

/// Light text on dark only when the app is dark and the message has no
/// colours of its own (see [`follows_theme`]); otherwise a white canvas, so
/// author-coloured text stays readable.
pub fn document(body: &str, dark: bool) -> String {
    let (scheme, canvas) = match (dark, follows_theme(body)) {
        (true, true) => ("dark", "background:transparent;color:CanvasText"),
        (true, false) => ("light", "background:#fff;color:#1f1f1f"),
        (false, _) => ("light", "background:transparent;color:#1f1f1f"),
    };

    let fold = web_palette::fold_css(scheme == "dark");

    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\">\
         <meta http-equiv=\"Content-Security-Policy\" content=\"{CSP}\">\
         <style>:root{{color-scheme:{scheme}}}\
         html,body{{margin:0;padding:0;{canvas}}}\
         body{{font:14px/1.5 system-ui,sans-serif}}\
         #{ROOT_ID}{{display:flow-root;padding:0 0 4px 0}}{FIT_CSS}{fold}\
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
        let doc = document(&format!("<p>{text}</p>"), false);

        let (policy, content) = (doc.find("Content-Security-Policy").unwrap(), doc.find(&text).unwrap());
        assert!(policy < content);
        assert!(doc.contains("default-src 'none'"));
        assert!(doc.contains("id=\"gears-root\""));
    }

    #[test]
    fn plain_markup_follows_the_dark_theme() {
        let doc = document(&format!("<p>{}</p>", generate_sample_text()), true);
        assert!(doc.contains("color-scheme:dark"));
    }

    #[test]
    fn designed_mail_gets_a_white_canvas_in_dark_mode() {
        let doc = document("<table><tr><td style=\"color:#000\">x</td></tr></table>", true);
        assert!(doc.contains("color-scheme:light") && doc.contains("background:#fff"));
    }

    #[test]
    fn light_mode_never_goes_dark() {
        assert!(document("<p>x</p>", false).contains("color-scheme:light"));
    }

    #[test]
    fn long_unbreakable_content_cannot_widen_the_page() {
        let doc = document("<p>x</p>", false);
        for rule in ["overflow-wrap:anywhere", "overflow-x:hidden", "max-width:100%", "pre-wrap"] {
            assert!(doc.contains(rule), "missing {rule}");
        }
        assert!(doc.contains("table{max-width:100%"));
        assert!(doc.contains("img,video,svg,canvas{max-width:100%"));
    }

    #[test]
    fn the_page_styles_the_fold_chip_and_adds_no_script() {
        let doc = document("<p>x</p>", false);
        assert!(doc.contains("details.gears-fold>summary") && doc.contains("script-src 'none'"));
        assert!(!doc.contains("<script"));
    }

    #[test]
    fn the_page_does_not_pad_the_right_edge() {
        assert!(document("<p>x</p>", false).contains("padding:0 0 4px 0"));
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
