use crate::config::AppConfig;
use chrono::Local;
use serde::Serialize;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

const MAX_HISTORY: usize = 60;

#[derive(Debug, Clone, Serialize)]
pub struct TransferRecord {
    pub timestamp: String,
    pub filename: String,
    pub path: String,
    pub bytes: u64,
    pub ok: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct StatusSnapshot {
    pub config: AppConfig,
    pub history: Vec<TransferRecord>,
    pub active_file: Option<String>,
    pub total_sent: u64,
    pub total_failed: u64,
    pub ui_port: u16,
    pub watcher_version: u64,
}

pub struct SharedState {
    pub config: Mutex<AppConfig>,
    pub history: Mutex<VecDeque<TransferRecord>>,
    pub active_file: Mutex<Option<String>>,
    pub total_sent: AtomicU64,
    pub total_failed: AtomicU64,
    pub watcher_version: AtomicU64,
    pub should_quit: AtomicBool,
    pub ui_port: AtomicU64,
}

impl SharedState {
    pub fn new(config: AppConfig) -> Arc<Self> {
        let port = config.ui_port as u64;
        Arc::new(Self {
            config: Mutex::new(config),
            history: Mutex::new(VecDeque::with_capacity(MAX_HISTORY)),
            active_file: Mutex::new(None),
            total_sent: AtomicU64::new(0),
            total_failed: AtomicU64::new(0),
            watcher_version: AtomicU64::new(1),
            should_quit: AtomicBool::new(false),
            ui_port: AtomicU64::new(port),
        })
    }

    pub fn record(&self, filename: String, path: String, bytes: u64, ok: bool, message: String) {
        if ok {
            self.total_sent.fetch_add(1, Ordering::Relaxed);
        } else {
            self.total_failed.fetch_add(1, Ordering::Relaxed);
        }
        let rec = TransferRecord {
            timestamp: Local::now().format("%H:%M:%S").to_string(),
            filename,
            path,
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
    }

    pub fn set_active(&self, name: Option<String>) {
        if let Ok(mut a) = self.active_file.lock() {
            *a = name;
        }
    }

    pub fn bump_watcher(&self) {
        self.watcher_version.fetch_add(1, Ordering::Relaxed);
    }

    pub fn snapshot(&self) -> StatusSnapshot {
        let config = self.config.lock().map(|c| c.clone()).unwrap_or_default();
        let history = self
            .history
            .lock()
            .map(|h| h.iter().cloned().collect())
            .unwrap_or_default();
        let active_file = self.active_file.lock().ok().and_then(|a| a.clone());
        StatusSnapshot {
            config,
            history,
            active_file,
            total_sent: self.total_sent.load(Ordering::Relaxed),
            total_failed: self.total_failed.load(Ordering::Relaxed),
            ui_port: self.ui_port.load(Ordering::Relaxed) as u16,
            watcher_version: self.watcher_version.load(Ordering::Relaxed),
        }
    }
}
