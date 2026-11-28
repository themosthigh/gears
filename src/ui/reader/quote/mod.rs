//! Quoted-reply detection: which part of a message is the history of the
//! conversation, so the reader can fold it behind a "•••" chip. No widgets in
//! here; the HTML side works on sanitised markup, the text side on plain text.

pub mod html;
pub mod marks;
mod scan;
pub mod text;

pub use html::fold as fold_html;
pub use text::{Seg, segments};

#[cfg(test)]
mod html_tests;
#[cfg(test)]
mod samples;
#[cfg(test)]
mod text_tests;
