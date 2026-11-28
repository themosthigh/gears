// DUMMY
//! Dialog listing every signed-in account: switch to one or remove it.

use crate::ui::icons;
use std::collections::HashMap;
use std::rc::Rc;

use relm4::adw;
use relm4::adw::prelude::*;
use relm4::gtk;

use crate::auth::Account;
use crate::ui::components::{avatar, badge};

/// `on_switch` gets the chosen email, `on_remove` the account to remove (the
/// caller is expected to confirm first, see `remove_account::confirm`).
pub fn show(
    parent: &impl IsA<gtk::Widget>,
    accounts: &[Account],
    active: Option<&Account>,
    unread: &HashMap<String, u32>,
    on_switch: impl Fn(String) + 'static,
    on_remove: impl Fn(Account) + 'static,
) {
    let dialog = adw::Dialog::new();
    dialog.set_title("Manage accounts");
    dialog.set_content_width(420);

    let list = gtk::ListBox::new();
    list.add_css_class("boxed-list");
    list.set_selection_mode(gtk::SelectionMode::None);

    let on_switch = Rc::new(on_switch);
    let on_remove = Rc::new(on_remove);

    for a in accounts {
        let row = adw::ActionRow::new();
        row.set_title(a.name.as_deref().unwrap_or(&a.email));
        if a.name.is_some() {
            row.set_subtitle(&a.email);
        }
        row.add_prefix(&avatar::build(&avatar::compose(a.name.as_deref().unwrap_or(""), &a.email), avatar::Size::Row));
        row.set_activatable(true);

        row.add_suffix(&badge::badge(unread.get(&a.email).copied().unwrap_or(0)));

        // The active account gets a check; picking it again just closes.
        let check = gtk::Image::from_icon_name(icons::account::ACTIVE);
        check.set_visible(active == Some(a));
        row.add_suffix(&check);

        let remove = gtk::Button::from_icon_name(icons::account::REMOVE);
        remove.add_css_class("flat");
        remove.set_valign(gtk::Align::Center);
        remove.set_tooltip_text(Some("Remove account"));
        row.add_suffix(&remove);

        let (d, cb, acct) = (dialog.clone(), on_remove.clone(), a.clone());
        remove.connect_clicked(move |_| {
            d.close();
            cb(acct.clone());
        });

        let (d, cb, email) = (dialog.clone(), on_switch.clone(), a.email.clone());
        row.connect_activated(move |_| {
            d.close();
            if Some(&email) != active_email(&d).as_ref() {
                cb(email.clone());
            }
        });
        list.append(&row);
    }

    let page = adw::Clamp::new();
    page.set_maximum_size(420);
    page.set_margin_top(12);
    page.set_margin_bottom(12);
    page.set_margin_start(12);
    page.set_margin_end(12);
    page.set_child(Some(&list));

    let scroller = gtk::ScrolledWindow::new();
    scroller.set_propagate_natural_height(true);
    scroller.set_max_content_height(480);
    scroller.set_child(Some(&page));

    let view = adw::ToolbarView::new();
    view.add_top_bar(&adw::HeaderBar::new());
    view.set_content(Some(&scroller));

    // Remembered on the dialog so the row handlers can skip a no-op switch.
    dialog.set_widget_name(active.map_or("", |a| a.email.as_str()));
    dialog.set_child(Some(&view));
    dialog.present(Some(parent));
}

fn active_email(dialog: &adw::Dialog) -> Option<String> {
    let name = dialog.widget_name();
    (!name.is_empty()).then(|| name.to_string())
}
