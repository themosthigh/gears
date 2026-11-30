mod compose;
mod auth;
mod cache;
mod mail;
mod net;
mod people;
mod prefs;
mod ui;

use relm4::RelmApp;

/// Logging to stderr, filtered by `GEARS_LOG` (default `warn`), e.g.
/// `GEARS_LOG=gears::cache=debug cargo run` for the cache timings.
/// NOTE: events carry counts, milliseconds and flags, never mail content.
fn init_logging() {
    let filter = tracing_subscriber::EnvFilter::try_from_env("GEARS_LOG").unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn"));
    let _ = tracing_subscriber::fmt().with_env_filter(filter).with_writer(std::io::stderr).try_init();
}

fn main() {
    init_logging();

    // NOTE: relm4 defaults to ONE worker thread for every command. A slow
    // cache or network call that blocks it would starve all other commands
    // (loads, avatar lookups, timers), so a few more are allowed.
    let _ = relm4::RELM_THREADS.set(4);

    // Reverse-DNS application ID; also names the GSettings/desktop identity.
    let app = RelmApp::new("dev.themosthigh.gear");
    // NOTE: before any window exists, so the saved scheme is in force on the first frame.
    // NOTE: macOS needs Homebrew's icon directory added or icons render as "missing image".
    ui::icons::register_search_path();
    ui::appearance::apply_saved();
    app.run::<ui::App>(());
}
