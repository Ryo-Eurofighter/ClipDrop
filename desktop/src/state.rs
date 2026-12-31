use crate::config::AppConfig;
use chrono::Local;
use eframe::egui;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

const MAX_HISTORY: usize = 80;

#[derive(Debug, Clone)]
pub struct TransferRecord {
    pub timestamp: String,
    pub filename: String,
    pub bytes: u64,
    pub ok: bool,
    pub message: String,
}

pub struct SharedState {
    pub config: Mutex<AppConfig>,
    pub history: Mutex<VecDeque<TransferRecord>>,
    pub active_file: Mutex<Option<String>>,
    pub total_sent: AtomicU64,
    pub total_failed: AtomicU64,
    pub watcher_version: AtomicU64,
    pub should_quit: AtomicBool,
    pub show_window_requested: AtomicBool,
    pub egui_ctx: Mutex<Option<egui::Context>>,
}

impl SharedState {
    pub fn new(config: AppConfig) -> Arc<Self> {
        Arc::new(Self {
            config: Mutex::new(config),
            history: Mutex::new(VecDeque::with_capacity(MAX_HISTORY)),
            active_file: Mutex::new(None),
            total_sent: AtomicU64::new(0),
            total_failed: AtomicU64::new(0),
            watcher_version: AtomicU64::new(1),
            should_quit: AtomicBool::new(false),
            show_window_requested: AtomicBool::new(false),
            egui_ctx: Mutex::new(None),
        })
    }

    pub fn request_repaint(&self) {
        if let Ok(guard) = self.egui_ctx.lock() {
            if let Some(ctx) = guard.as_ref() {
                ctx.request_repaint();
            }
        }
    }

    pub fn request_show_window(&self) {
        self.show_window_requested.store(true, Ordering::Relaxed);
        self.request_repaint();
    }

    pub fn request_quit(&self) {
        self.should_quit.store(true, Ordering::Relaxed);
        self.request_repaint();
    }

    pub fn record(&self, filename: String, _path: String, bytes: u64, ok: bool, message: String) {
        if ok {
            self.total_sent.fetch_add(1, Ordering::Relaxed);
        } else {
            self.total_failed.fetch_add(1, Ordering::Relaxed);
        }
        let rec = TransferRecord {
            timestamp: Local::now().format("%H:%M:%S").to_string(),
            filename,
            bytes,
            ok,
            message,
        };
        if let Ok(mut h) = self.history.lock() {
            if h.len() >= MAX_HISTORY {
                h.pop_back();
            }
            h.push_front(rec);
        }
        self.request_repaint();
    }

    pub fn set_active(&self, name: Option<String>) {
        if let Ok(mut a) = self.active_file.lock() {
            *a = name;
        }
        self.request_repaint();
    }

    pub fn bump_watcher(&self) {
        self.watcher_version.fetch_add(1, Ordering::Relaxed);
    }
}
