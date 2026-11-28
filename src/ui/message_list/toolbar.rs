// DUMMY
//! SelectionToolbar: the list header while rows are ticked.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use relm4::adw;
use relm4::adw::prelude::*;
use relm4::gtk;
use relm4::prelude::*;

use super::actions::{self, Act, Available};
use super::selection::{SelectKind, Tri};
use super::state::{MessageList, Msg};
use crate::mail::Folder;
use crate::ui::{components::menu_item::{item, lock, relabel}, icons};

pub struct SelectionToolbar {
    root: adw::HeaderBar,
    check: gtk::CheckButton,
    /// Set while the checkbox changes from code (no click).
    quiet: Rc<Cell<bool>>,
    count: gtk::Label,
    archive: gtk::Button,
    spam: gtk::Button,
    delete: gtk::Button,
    read: gtk::Button,
    unread: gtk::Button,
    star: gtk::Button,
    move_list: gtk::Box,
    /// Archive, spam, delete and move (`Caps::move_`), and the More menu (`Caps::flags`).
    moves: Vec<gtk::Widget>,
    flag_menu: gtk::Widget,
    read_only: Cell<bool>,
    /// Folder ids the move list was built for.
    move_key: RefCell<Vec<String>>,
    sender: ComponentSender<MessageList>,
}

fn icon_button(icon: &str, tip: &str, sender: &ComponentSender<MessageList>, act: Act) -> gtk::Button {
    let b = gtk::Button::from_icon_name(icon);
    b.set_tooltip_text(Some(tip));
    let s = sender.clone();
    b.connect_clicked(move |_| s.input(Msg::Act(act.clone())));
    b
}

fn popover_box(into: &gtk::MenuButton) -> gtk::Box {
    let inner = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let pop = gtk::Popover::new();
    pop.set_child(Some(&inner));
    into.set_popover(Some(&pop));
    inner
}

impl SelectionToolbar {
    pub fn new(sender: &ComponentSender<MessageList>) -> Self {
        let root = adw::HeaderBar::new();
        let clear = gtk::Button::from_icon_name(icons::chrome::CLOSE);
        clear.set_tooltip_text(Some("Clear selection (Esc)"));
        let s = sender.clone();
        clear.connect_clicked(move |_| s.input(Msg::ClearSelection));
        root.pack_start(&clear);

        // Select-all checkbox with the Gmail dropdown next to it.
        let quiet = Rc::new(Cell::new(false));
        let check = gtk::CheckButton::new();
        let (s, q) = (sender.clone(), quiet.clone());
        check.connect_toggled(move |_| {
            if !q.get() {
                s.input(Msg::ToggleAll);
            }
        });
        let kinds = gtk::MenuButton::new();
        kinds.add_css_class("flat");
        let list = popover_box(&kinds);
        for (kind, label) in SelectKind::ALL {
            let b = gtk::Button::with_label(label);
            b.add_css_class("flat");
            let (s, k) = (sender.clone(), kinds.clone());
            b.connect_clicked(move |_| {
                k.popdown();
                s.input(Msg::SelectKind(kind));
            });
            list.append(&b);
        }
        let pick = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        pick.append(&check);
        pick.append(&kinds);
        root.pack_start(&pick);

        let count = gtk::Label::new(None);
        count.set_ellipsize(gtk::pango::EllipsizeMode::End);
        root.set_title_widget(Some(&count));

        // Right to left: More, Move to, Delete, Spam, Archive appear reversed.
        // NOTE: read/unread and star live in More; the list pane is narrow and
        // eight icons do not fit next to the count.
        let more = gtk::MenuButton::new();
        more.set_icon_name(icons::chrome::MORE);
        more.set_tooltip_text(Some("More"));
        let menu = popover_box(&more);
        let read = item(icons::message::READ, "Mark as read", None);
        let unread = item(icons::message::UNREAD, "Mark as unread", None);
        let star = item(icons::message::STARRED, "Add star", None);
        for (b, act) in [(&read, Act::Read), (&unread, Act::Unread), (&star, Act::Star)] {
            let (s, m) = (sender.clone(), more.clone());
            let act = act.clone();
            b.connect_clicked(move |_| {
                m.popdown();
                s.input(Msg::Act(act.clone()));
            });
            menu.append(b);
        }
        root.pack_end(&more);

        let mv = gtk::MenuButton::new();
        mv.set_icon_name(icons::message::MOVE_TO);
        mv.set_tooltip_text(Some("Move to"));
        let move_list = popover_box(&mv);
        root.pack_end(&mv);

        let delete = icon_button(icons::message::DELETE, "Delete", sender, Act::Delete);
        let spam = icon_button(icons::message::SPAM, "Report spam", sender, Act::Spam);
        let archive = icon_button(icons::message::ARCHIVE, "Archive", sender, Act::Archive);
        for b in [&delete, &spam, &archive] {
            root.pack_end(b);
        }

        let moves = [&archive, &spam, &delete].map(|b| b.clone().upcast::<gtk::Widget>()).into_iter();
        let moves = moves.chain([mv.upcast::<gtk::Widget>()]).collect();

        SelectionToolbar {
            root, check, quiet, count, archive, spam, delete, read, unread, star, move_list,
            moves,
            flag_menu: more.upcast::<gtk::Widget>(),
            read_only: Cell::new(false),
            move_key: RefCell::default(),
            sender: sender.clone(),
        }
    }

    /// Greys out the kinds of action the source cannot persist (selecting keeps working).
    pub fn set_caps(&self, flags: bool, move_: bool) {
        self.read_only.set(!move_);
        self.moves.iter().filter(|_| !move_).for_each(lock);
        Some(&self.flag_menu).filter(|_| !flags).map(lock);
    }

    pub fn widget(&self) -> &adw::HeaderBar {
        &self.root
    }

    /// Shows only the actions that apply (see [`actions::available`]).
    pub fn update(&self, n: usize, tri: Tri, av: &Available, folders: &[Folder], view: &str) {
        self.count.set_label(&format!("{n} selected"));

        self.quiet.set(true);
        self.check.set_active(tri == Tri::All);
        self.check.set_inconsistent(tri == Tri::Some);
        self.quiet.set(false);

        self.archive.set_visible(av.archive);
        self.spam.set_visible(av.spam || av.not_spam);
        // NOTE: a read-only source keeps the "Read-only for now" tooltips.
        if !self.read_only.get() {
            self.spam.set_tooltip_text(Some(if av.not_spam { "Not spam" } else { "Report spam" }));
            self.delete.set_tooltip_text(Some(if av.delete_forever { "Delete forever" } else { "Delete" }));
        }

        self.read.set_visible(av.mark_read);
        self.unread.set_visible(av.mark_unread);
        relabel(&self.star, icons::message::STARRED, if av.add_star { "Add star" } else { "Remove star" });

        self.fill_moves(&actions::move_targets(folders, view));
    }

    fn fill_moves(&self, targets: &[(String, String)]) {
        let key: Vec<String> = targets.iter().map(|t| t.0.clone()).collect();
        if *self.move_key.borrow() == key {
            return;
        }
        while let Some(c) = self.move_list.first_child() {
            self.move_list.remove(&c);
        }
        for (id, name) in targets {
            let b = gtk::Button::with_label(name);
            b.add_css_class("flat");
            let (s, id) = (self.sender.clone(), id.clone());
            b.connect_clicked(move |b| {
                if let Some(p) = b.ancestor(gtk::Popover::static_type()).and_downcast::<gtk::Popover>() {
                    p.popdown();
                }
                s.input(Msg::Act(Act::Move(id.clone())));
            });
            self.move_list.append(&b);
        }
        *self.move_key.borrow_mut() = key;
    }
}
