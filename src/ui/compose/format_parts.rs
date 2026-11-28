//! Small constructors shared by the format bar's controls, so every control
//! gets the same flat style, accessible label and shortcut tooltip.

use std::cell::Cell;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::compose::command::Command;

/// How a control hands its command to the editor.
pub type Run = Rc<dyn Fn(Command)>;

/// Gives `w` an accessible name and a tooltip, with the shortcut if any.
pub fn describe(w: &impl IsA<gtk::Widget>, label: &str, shortcut: Option<&str>) {
    let tip = match shortcut {
        Some(s) => format!("{label} ({s})"),
        None => label.to_string(),
    };
    w.set_tooltip_text(Some(&tip));
    w.upcast_ref::<gtk::Widget>().update_property(&[gtk::accessible::Property::Label(label)]);
}

/// A flat icon button that runs `cmd`.
pub fn button(icon: &str, label: &str, shortcut: Option<&str>, cmd: Command, run: &Run) -> gtk::Button {
    let b = gtk::Button::from_icon_name(icon);
    b.add_css_class("flat");
    // NOTE: never take focus; the editor must keep its caret and selection.
    b.set_focus_on_click(false);
    describe(&b, label, shortcut);

    let run = run.clone();
    b.connect_clicked(move |_| run(cmd.clone()));
    b
}

/// A flat icon toggle that runs `cmd(is_active)` when the person clicks it. Changes made
/// while `syncing` is set come from the editor and must not run anything.
pub fn toggle(icon: &str, label: &str, shortcut: Option<&str>, cmd: impl Fn(bool) -> Command + 'static, run: &Run, syncing: &Rc<Cell<bool>>) -> gtk::ToggleButton {
    let t = gtk::ToggleButton::new();
    t.set_icon_name(icon);
    t.add_css_class("flat");
    t.set_focus_on_click(false);
    describe(&t, label, shortcut);

    let (run, syncing) = (run.clone(), syncing.clone());
    t.connect_toggled(move |t| {
        if !syncing.get() {
            run(cmd(t.is_active()));
        }
    });
    t
}

/// Controls that belong together, drawn as one joined strip.
pub fn linked(children: &[&gtk::Widget]) -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    b.add_css_class("linked");
    children.iter().for_each(|c| b.append(*c));
    b
}

pub fn separator() -> gtk::Separator {
    gtk::Separator::new(gtk::Orientation::Vertical)
}
