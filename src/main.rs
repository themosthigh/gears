mod auth;
mod mail;
mod ui;

use relm4::RelmApp;

fn main() {
    // Reverse-DNS application ID; also names the GSettings/desktop identity.
    let app = RelmApp::new("dev.themosthigh.gear");
    app.run::<ui::App>(());
}
