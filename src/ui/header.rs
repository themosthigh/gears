// DUMMY
//! Window-level menu model and actions (About, Quit, focus search).

use relm4::actions::{AccelsPlus, RelmAction, RelmActionGroup};
use relm4::gtk::gio;
use relm4::gtk::prelude::*;
use relm4::{adw, new_action_group, new_stateless_action};

use super::dialogs::about;

new_action_group!(WinActions, "win");
new_stateless_action!(AboutAction, WinActions, "about");
new_stateless_action!(SearchAction, WinActions, "search");
new_stateless_action!(ClearCacheAction, WinActions, "clear-cache");

new_action_group!(AppActions, "app");
new_stateless_action!(QuitAction, AppActions, "quit");

/// The hamburger menu. Accelerator hints are shown automatically from the
/// accelerators registered in [`install`].
pub fn primary_menu() -> gio::Menu {
    let menu = gio::Menu::new();
    menu.append(Some("Clear Saved Mail"), Some("win.clear-cache"));
    menu.append(Some("About Gears"), Some("win.about"));
    menu.append(Some("Quit"), Some("app.quit"));
    menu
}

/// Registers `win.about`, `win.search`, `win.clear-cache` and `app.quit` plus
/// their shortcuts. `on_search` runs for Ctrl+F, `on_clear` for "Clear Saved Mail".
pub fn install(window: &adw::ApplicationWindow, on_search: impl Fn() + 'static, on_clear: impl Fn() + 'static) {
    let app = relm4::main_application();

    let mut app_group = RelmActionGroup::<AppActions>::new();
    let quit = {
        let app = app.clone();
        RelmAction::<QuitAction>::new_stateless(move |_| app.quit())
    };
    app_group.add_action(quit);
    app_group.register_for_main_application();

    let mut win_group = RelmActionGroup::<WinActions>::new();
    let parent = window.clone();
    win_group.add_action(RelmAction::<AboutAction>::new_stateless(move |_| about::show(&parent)));
    win_group.add_action(RelmAction::<SearchAction>::new_stateless(move |_| on_search()));
    win_group.add_action(RelmAction::<ClearCacheAction>::new_stateless(move |_| on_clear()));
    win_group.register_for_widget(window);

    app.set_accelerators_for_action::<QuitAction>(&["<Control>q"]);
    app.set_accelerators_for_action::<SearchAction>(&["<Control>f"]);
}
