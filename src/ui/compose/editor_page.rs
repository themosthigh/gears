//! The page the composer's editor loads: policy meta, light and dark CSS and
//! the reporting script. Pure strings, tested without a display.

use crate::ui::reader::palette;

/// Name of the script message handler the reports arrive on.
pub const HANDLER: &str = "gearsCompose";
/// Isolated JavaScript world of our own script; the page never sees it.
pub const WORLD: &str = "gears-compose";
/// Isolated-world function returning the current report at once.
pub const SNAPSHOT: &str = "gearsSnapshot";
/// Id of the element whose content is the message body.
pub const ROOT_ID: &str = "gears-editor";

/// No network of any kind; the only image source is inline `data:`.
// WARN: do not widen this. Pasted markup can name remote images or styles,
// and this policy is what stops them loading while the person types.
pub const CSP: &str = "default-src 'none'; img-src data:; style-src 'unsafe-inline'; script-src 'none'";

/// Constants the app evaluates to switch theme; never built from input.
pub const SET_DARK: &str = "document.documentElement.setAttribute('data-theme','dark')";
pub const SET_LIGHT: &str = "document.documentElement.setAttribute('data-theme','light')";
/// Puts the caret at the start of the first block, so typing has somewhere to go.
pub const CARET_TO_START: &str = "(function(){var r=document.getElementById('gears-editor');if(!r||!r.firstChild)return;var g=document.createRange();g.setStart(r.firstChild,0);g.collapse(true);var s=getSelection();s.removeAllRanges();s.addRange(g);})()";
pub const HIDE_QUOTE: &str = "document.documentElement.setAttribute('data-quote','hidden')";
pub const SHOW_QUOTE: &str = "document.documentElement.setAttribute('data-quote','shown')";

/// Page colours as (canvas, text, placeholder, link, quote rule); the contrast
/// tests in `reader::palette_tests` check each against the canvas.
#[cfg_attr(not(test), allow(dead_code))]
pub const LIGHT: [&str; 5] = [palette::SURFACE_LIGHT, "#1f1f1f", "#6b6b6b", "#1a5fb4", "#8c8c8c"];
#[cfg_attr(not(test), allow(dead_code))]
pub const DARK: [&str; 5] = [palette::SURFACE_DARK, "#ebebeb", "#a8a8a8", "#78aeed", "#8c8c8c"];

/// Quote folding, page side: hides the trailing quoted original while the
/// page says `data-quote=hidden`. It stays in the document, so it is still sent.
const QUOTE_CSS: &str = "html[data-quote=hidden] #gears-editor>blockquote:last-child{display:none}";

const CSS: &str = "\
:root{color-scheme:light;--bg:@LIGHT@;--fg:#1f1f1f;--hint:#6b6b6b;--rule:#8c8c8c;--link:#1a5fb4}\
:root[data-theme=dark]{color-scheme:dark;--bg:@DARK@;--fg:#ebebeb;--hint:#a8a8a8;--link:#78aeed}\
#gears-editor[data-empty]>:first-child::before{content:attr(data-placeholder);color:var(--hint);pointer-events:none;position:absolute}\
html,body{margin:0;padding:0;background:var(--bg);color:var(--fg)}\
body{font:14px/1.5 system-ui,sans-serif;min-height:100vh;overflow-wrap:anywhere;caret-color:var(--fg)}\
#gears-editor{display:flow-root;min-height:3em;padding:12px;outline:none}\
a{color:var(--link)}\
blockquote{margin:0 0 0 4px;padding-left:12px;border-left:3px solid var(--rule)}\
ul,ol{margin:0;padding-left:28px}\
img{max-width:100%}";

/// Runs in the isolated world only. Reports `{html, height, state}` as one
/// JSON string, debounced, on input, selection change and resize; cleans
/// pasted markup; and keeps dropped files from navigating the view.
// NOTE: `state` holds block-level formatting only; character attributes come
// from WebKit's own typing attributes on the Rust side.
pub fn report_script() -> String {
    format!(
        "(function(){{var r=document.getElementById('{ROOT_ID}');if(!r)return;\
var q=function(c){{try{{return document.queryCommandState(c)}}catch(e){{return false}}}};\
var snap=function(){{var n=window.getSelection().anchorNode,e=n&&(n.nodeType==1?n:n.parentElement);\
var st={{ol:q('insertOrderedList'),ul:q('insertUnorderedList'),left:q('justifyLeft'),center:q('justifyCenter'),right:q('justifyRight'),\
quote:!!(e&&e.closest&&e.closest('blockquote'))}};\
var c=r.cloneNode(true);var qn=c.querySelector(':scope>blockquote:last-child');if(qn)qn.remove();var own=c.textContent.trim().length>0;\
r.toggleAttribute('data-empty',!own);\
return JSON.stringify({{html:r.innerHTML,height:r.getBoundingClientRect().height,state:st,own:own,quote:!!r.querySelector(':scope>blockquote:last-child')}});}};\
var post=function(){{window.webkit.messageHandlers.{HANDLER}.postMessage(snap());}};window.{SNAPSHOT}=snap;\
var t=0,soon=function(){{clearTimeout(t);t=setTimeout(post,80);}};\
document.addEventListener('input',soon);document.addEventListener('selectionchange',soon);\
new ResizeObserver(soon).observe(r);\
document.addEventListener('paste',function(ev){{var d=ev.clipboardData;if(!d)return;ev.preventDefault();var h=d.getData('text/html');\
if(!h){{document.execCommand('insertText',false,d.getData('text/plain'));return;}}\
var tp=document.createElement('template');tp.innerHTML=h;\
tp.content.querySelectorAll('script,style,img,iframe,object,embed,link,meta,svg,form,input,video,audio,base').forEach(function(x){{x.remove()}});\
tp.content.querySelectorAll('*').forEach(function(x){{[].slice.call(x.attributes).forEach(function(a){{var k=a.name.toLowerCase();\
if(!/^(href|style|color|face|size)$/.test(k)||(k=='href'&&!/^(https?:|mailto:)/i.test(a.value)))x.removeAttribute(a.name)}})}});\
var w=document.createElement('div');w.appendChild(tp.content);document.execCommand('insertHTML',false,w.innerHTML);}});\
var files=function(ev){{var d=ev.dataTransfer;if(d&&[].indexOf.call(d.types||[],'Files')>=0)ev.preventDefault();}};\
document.addEventListener('dragover',files);document.addEventListener('drop',files);\
soon();}})();"
    )
}

/// The whole page around `body` (already sanitized by the caller).
/// `placeholder` shows while nothing is written; `fold_quote` starts with the
/// trailing quoted original hidden.
pub fn document(body: &str, dark: bool, placeholder: &str, fold_quote: bool) -> String {
    let css = CSS.replace("@LIGHT@", palette::SURFACE_LIGHT).replace("@DARK@", palette::SURFACE_DARK);
    let theme = if dark { "dark" } else { "light" };
    let fold = if fold_quote { "hidden" } else { "shown" };
    let hint = placeholder.replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;").replace('>', "&gt;");
    format!(
        "<!doctype html><html data-theme=\"{theme}\" data-quote=\"{fold}\"><head><meta charset=\"utf-8\">\
         <meta http-equiv=\"Content-Security-Policy\" content=\"{CSP}\">\
         <style>{css}{QUOTE_CSS}</style></head><body><div id=\"{ROOT_ID}\" data-placeholder=\"{hint}\">{body}</div></body></html>"
    )
}

#[cfg(test)]
#[path = "editor_page_tests.rs"]
mod tests;
