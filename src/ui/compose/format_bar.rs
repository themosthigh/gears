//! The formatting bar: a slide-up revealer holding every control, in a
//! horizontally scrolling strip so it still fits narrow windows.

use std::cell::Cell;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::glib;
use relm4::gtk::prelude::*;

use super::format_menus as menus;
use super::format_parts::{self as parts, Run};
use crate::compose::command::Command;
use crate::compose::report::Attrs;
use crate::ui::icons::compose as icon;

pub struct FormatBar {
    revealer: gtk::Revealer,
    /// Set while the editor's state is copied onto the toggles, so that
    /// changing them does not run the commands that would flip it back.
    syncing: Rc<Cell<bool>>,
    bold: gtk::ToggleButton,
    italic: gtk::ToggleButton,
    underline: gtk::ToggleButton,
    strike: gtk::ToggleButton,
    ordered: gtk::ToggleButton,
    unordered: gtk::ToggleButton,
    quote: gtk::ToggleButton,
    align: gtk::MenuButton,
}

impl FormatBar {
    /// `on_cmd` receives every command a control produces.
    pub fn new(on_cmd: impl Fn(Command) + 'static) -> Self {
        let run: Run = Rc::new(on_cmd);
        let syncing = Rc::new(Cell::new(false));
        let t = |i, l, s: Option<&str>, c: Command| parts::toggle(i, l, s, move |_| c.clone(), &run, &syncing);
        let b = |i, l, s: Option<&str>, c| parts::button(i, l, s, c, &run);

        let bold = t(icon::BOLD, "Bold", Some("Ctrl+B"), Command::Bold);
        let italic = t(icon::ITALIC, "Italic", Some("Ctrl+I"), Command::Italic);
        let underline = t(icon::UNDERLINE, "Underline", Some("Ctrl+U"), Command::Underline);
        let strike = t(icon::STRIKE, "Strikethrough", None, Command::Strike);
        let ordered = t(icon::NUMBERED, "Numbered list", Some("Ctrl+Shift+7"), Command::OrderedList);
        let unordered = t(icon::BULLETED, "Bulleted list", Some("Ctrl+Shift+8"), Command::UnorderedList);
        // NOTE: a quote toggled off is a different command from toggling it on.
        let quote = parts::toggle(icon::QUOTE, "Quote", Some("Ctrl+Shift+9"), |on| if on { Command::Quote } else { Command::Unquote }, &run, &syncing);
        let align = menus::align_menu(&run);

        // Gmail's order. Undo and redo are not buttons here: WebKit binds Ctrl+Z
        // and Ctrl+Shift+Z itself.
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        row.add_css_class("format-strip");
        row.set_halign(gtk::Align::Start);
        let fonts = parts::linked(&[menus::font_family(&run).upcast_ref(), menus::font_size(&run).upcast_ref()]);
        let chars = parts::linked(&[bold.upcast_ref(), italic.upcast_ref(), underline.upcast_ref(), menus::colour_menu(&run).upcast_ref()]);
        let blocks = parts::linked(&[
            align.upcast_ref(),
            ordered.upcast_ref(),
            unordered.upcast_ref(),
            b(icon::OUTDENT, "Decrease indent", None, Command::Outdent).upcast_ref(),
            b(icon::INDENT, "Increase indent", None, Command::Indent).upcast_ref(),
            quote.upcast_ref(),
        ]);
        let strike_box = parts::linked(&[strike.upcast_ref()]);
        let clear = parts::linked(&[b(icon::CLEAR_FORMAT, "Remove formatting", None, Command::RemoveFormat).upcast_ref()]);

        for (i, g) in [fonts.upcast_ref::<gtk::Widget>(), chars.upcast_ref(), blocks.upcast_ref(), strike_box.upcast_ref(), clear.upcast_ref()].into_iter().enumerate() {
            if i > 0 {
                row.append(&parts::separator());
            }
            row.append(g);
        }

        let scroll = gtk::ScrolledWindow::new();
        scroll.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Never);
        scroll.set_propagate_natural_height(true);
        scroll.set_child(Some(&row));

        let revealer = gtk::Revealer::new();
        revealer.set_transition_type(gtk::RevealerTransitionType::SlideUp);
        revealer.set_child(Some(&scroll));

        FormatBar { revealer, syncing, bold, italic, underline, strike, ordered, unordered, quote, align }
    }

    pub fn widget(&self) -> &gtk::Revealer {
        &self.revealer
    }

    /// Copies the editor's formatting at the caret onto the controls.
    pub fn sync(&self, a: &Attrs) {
        self.syncing.set(true);
        self.bold.set_active(a.bold);
        self.italic.set_active(a.italic);
        self.underline.set_active(a.underline);
        self.strike.set_active(a.strike);
        self.ordered.set_active(a.ordered);
        self.unordered.set_active(a.unordered);
        self.quote.set_active(a.quote);
        self.align.set_icon_name(menus::align_icon(a.align));
        self.syncing.set(false);
    }

    /// Shortcuts for a window that hosts the editor. They run before the
    /// web view sees the keys, so WebKit's own Ctrl+B and friends never
    /// double up with ours.
    // NOTE: Ctrl+Enter is deliberately unbound; it belongs to Send (M4.6).
    pub fn shortcuts(&self, on_cmd: impl Fn(Command) + 'static, link: &gtk::MenuButton) -> gtk::ShortcutController {
        let run: Run = Rc::new(on_cmd);
        let ctl = gtk::ShortcutController::new();
        ctl.set_propagation_phase(gtk::PropagationPhase::Capture);

        let add = |keys: &str, f: Box<dyn Fn()>| {
            let action = gtk::CallbackAction::new(move |_, _| {
                f();
                glib::Propagation::Stop
            });
            ctl.add_shortcut(gtk::Shortcut::new(gtk::ShortcutTrigger::parse_string(keys), Some(action)));
        };

        for (keys, cmd) in [("<Control>b", Command::Bold), ("<Control>i", Command::Italic), ("<Control>u", Command::Underline)] {
            let run = run.clone();
            add(keys, Box::new(move || run(cmd.clone())));
        }
        for (keys, cmd) in [("<Control><Shift>7", Command::OrderedList), ("<Control><Shift>8", Command::UnorderedList)] {
            let run = run.clone();
            add(keys, Box::new(move || run(cmd.clone())));
        }

        let quote = self.quote.clone();
        add("<Control><Shift>9", Box::new(move || quote.set_active(!quote.is_active())));
        let link = link.clone();
        add("<Control>k", Box::new(move || link.popup()));
        ctl
    }
}
