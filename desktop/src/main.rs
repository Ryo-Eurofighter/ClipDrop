#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod autostart;
mod config;
mod discovery;
mod i18n;
mod sender;
mod state;
mod tray;
mod updater;
mod watcher;

use app::ClipDropApp;
use config::AppConfig;
use eframe::egui;
use state::SharedState;
use std::sync::Arc;

const ICON_64_RGBA: &[u8] = include_bytes!("../assets/icon_64.rgba");

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let start_minimized = args.iter().any(|a| a == "--minimized");

    let mut cfg = AppConfig::load();
    cfg.autostart = autostart::is_autostart_enabled();

    let state = SharedState::new(cfg);

    watcher::start_watcher_loop(state.clone());
    tray::spawn_tray_thread(state.clone());

    let icon = egui::IconData {
        rgba: ICON_64_RGBA.to_vec(),
        width: 64,
        height: 64,
    };

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("ClipDrop")
            .with_inner_size([860.0, 600.0])
            .with_min_inner_size([680.0, 460.0])
            .with_icon(Arc::new(icon)),
        ..Default::default()
    };

    let app_state = state.clone();
    eframe::run_native(
        "ClipDrop",
        options,
        Box::new(move |cc| Ok(Box::new(ClipDropApp::new(cc, app_state, start_minimized)))),
    )
}
