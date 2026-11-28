//! The format bar's controls that open something: drop-downs, colour
//! choosers, the alignment menu and the link popover.

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::format_parts::{self as parts, Run};
use crate::compose::command::{Align, Command};
use crate::compose::format::{self, DEFAULT_SIZE, FONTS, SIZES};
use crate::ui::icons;

fn drop_down(labels: impl Iterator<Item = &'static str>, name: &str, initial: u32, make: fn(u32) -> Option<Command>, run: &Run) -> gtk::DropDown {
    let labels: Vec<&str> = labels.collect();
    let d = gtk::DropDown::from_strings(&labels);
    d.set_selected(initial);
    d.set_focus_on_click(false);
    d.add_css_class("flat");
    parts::describe(&d, name, None);

    let run = run.clone();
    d.connect_selected_notify(move |d| {
        if let Some(cmd) = make(d.selected()) {
            run(cmd);
        }
    });
    d
}

pub fn font_family(run: &Run) -> gtk::DropDown {
    drop_down(FONTS.iter().map(|f| f.0), "Font family", 0, format::font_command, run)
}

pub fn font_size(run: &Run) -> gtk::DropDown {
    // NOTE: the initial choice is set before the handler exists, so building
    // the bar never runs a command; the page starts at "Normal" as well.
    drop_down(SIZES.iter().map(|s| s.0), "Font size", DEFAULT_SIZE, format::size_command, run)
}

/// A colour chooser that applies each picked colour. `make` picks text or highlight.
fn colour(label: &str, initial: gtk::gdk::RGBA, make: fn(String) -> Command, run: &Run) -> gtk::ColorDialogButton {
    let b = gtk::ColorDialogButton::new(Some(gtk::ColorDialog::new()));
    b.set_rgba(&initial);
    b.set_focus_on_click(false);
    parts::describe(&b, label, None);

    let run = run.clone();
    b.connect_rgba_notify(move |b| {
        let c = b.rgba();
        run(make(format::hex_color(c.red(), c.green(), c.blue())));
    });
    b
}

/// Text colour with a caret; its popover also holds the highlight colour.
pub fn colour_menu(run: &Run) -> gtk::MenuButton {
    let grid = gtk::Grid::builder().row_spacing(6).column_spacing(12).margin_top(8).margin_bottom(8).margin_start(8).margin_end(8).build();
    let text = colour("Text colour", gtk::gdk::RGBA::BLACK, Command::ForeColor, run);
    let mark = colour("Highlight colour", gtk::gdk::RGBA::new(1.0, 0.95, 0.4, 1.0), Command::BackColor, run);
    for (row, (label, w)) in [("Text", &text), ("Highlight", &mark)].into_iter().enumerate() {
        grid.attach(&gtk::Label::builder().label(label).xalign(0.0).build(), 0, row as i32, 1, 1);
        grid.attach(w, 1, row as i32, 1, 1);
    }

    let pop = gtk::Popover::new();
    pop.set_child(Some(&grid));
    let m = gtk::MenuButton::new();
    m.set_icon_name(icons::compose::COLOUR);
    m.set_always_show_arrow(true);
    m.set_popover(Some(&pop));
    m.add_css_class("flat");
    m.set_focus_on_click(false);
    parts::describe(&m, "Colours", None);
    m
}

/// Alignment menu; its icon follows the caret via [`align_icon`].
pub fn align_menu(run: &Run) -> gtk::MenuButton {
    let pop = gtk::Popover::new();
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    row.add_css_class("linked");

    for (icon, label, align) in [
        (icons::compose::ALIGN_LEFT, "Align left", Align::Left),
        (icons::compose::ALIGN_CENTER, "Align centre", Align::Center),
        (icons::compose::ALIGN_RIGHT, "Align right", Align::Right),
    ] {
        let b = parts::button(icon, label, None, Command::Align(align), run);
        let p = pop.clone();
        b.connect_clicked(move |_| p.popdown());
        row.append(&b);
    }
    pop.set_child(Some(&row));

    let m = gtk::MenuButton::new();
    m.set_icon_name(icons::compose::ALIGN_LEFT);
    m.set_always_show_arrow(true);
    m.set_popover(Some(&pop));
    m.add_css_class("flat");
    m.set_focus_on_click(false);
    parts::describe(&m, "Alignment", None);
    m
}

pub fn align_icon(a: Option<Align>) -> &'static str {
    match a {
        Some(Align::Center) => icons::compose::ALIGN_CENTER,
        Some(Align::Right) => icons::compose::ALIGN_RIGHT,
        _ => icons::compose::ALIGN_LEFT,
    }
}

/// Link popover: optional text and an address. With no text the link goes
/// on the current selection.
pub fn link_menu(run: &Run) -> gtk::MenuButton {
    let text = gtk::Entry::builder().placeholder_text("Text (empty links the selection)").build();
    let url = gtk::Entry::builder().placeholder_text("https://example.com").input_purpose(gtk::InputPurpose::Url).build();
    let insert = gtk::Button::with_label("Insert");
    insert.add_css_class("suggested-action");
    insert.set_sensitive(false);
    parts::describe(&text, "Link text", None);
    parts::describe(&url, "Link address", None);

    let form = gtk::Box::new(gtk::Orientation::Vertical, 6);
    form.set_width_request(280);
    [text.upcast_ref::<gtk::Widget>(), url.upcast_ref(), insert.upcast_ref()].iter().for_each(|w| form.append(*w));
    let pop = gtk::Popover::new();
    pop.set_child(Some(&form));

    // The button only works for an address `compose::command` accepts.
    let ins = insert.clone();
    url.connect_changed(move |u| {
        let s = u.text().to_string();
        let ok = Command::Link { url: s.clone() }.is_valid();
        ins.set_sensitive(ok);
        if ok || s.is_empty() { u.remove_css_class("error") } else { u.add_css_class("error") }
    });

    let (run, t, u, p) = (run.clone(), text.clone(), url.clone(), pop.clone());
    let apply = move || {
        let (label, addr) = (t.text().trim().to_string(), u.text().trim().to_string());
        let cmd = if label.is_empty() { Command::Link { url: addr } } else { Command::InsertLink { text: label, url: addr } };
        if cmd.is_valid() {
            run(cmd);
            p.popdown();
            t.set_text("");
            u.set_text("");
        }
    };
    let again = apply.clone();
    insert.connect_clicked(move |_| apply());
    url.connect_activate(move |_| again());

    let m = gtk::MenuButton::new();
    m.set_icon_name(icons::compose::LINK);
    m.set_popover(Some(&pop));
    m.add_css_class("flat");
    m.set_focus_on_click(false);
    parts::describe(&m, "Insert link", Some("Ctrl+K"));
    m
}
