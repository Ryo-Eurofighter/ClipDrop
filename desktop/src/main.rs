#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod autostart;
mod config;
mod discovery;
mod sender;
mod state;
mod tray;
mod ui;
mod watcher;

use config::AppConfig;
use state::SharedState;
use std::sync::atomic::Ordering;
use std::thread;
use std::time::Duration;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let start_minimized = args.iter().any(|a| a == "--minimized");

    let mut cfg = AppConfig::load();
    cfg.autostart = autostart::is_autostart_enabled();
    let should_open = !start_minimized && cfg.open_dashboard_on_start;

    let state = SharedState::new(cfg);

    let ui_state = state.clone();
    thread::spawn(move || {
        ui::start_ui_server(ui_state);
    });

    // Wait briefly so ui_port reflects the actual bound port
    thread::sleep(Duration::from_millis(120));

    watcher::start_watcher_loop(state.clone());

    if should_open {
        let port = state.ui_port.load(Ordering::Relaxed);
        let _ = open::that(format!("http://127.0.0.1:{port}"));
    }

    tray::run_tray(state);
}
