use crate::sender::upload_file;
use crate::state::SharedState;
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::HashSet;
use std::fs::OpenOptions;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

pub fn start_watcher_loop(state: Arc<SharedState>) {
    thread::spawn(move || {
        let mut sent_files: HashSet<String> = HashSet::new();

        loop {
            if state.should_quit.load(Ordering::Relaxed) {
                break;
            }

            let version = state.watcher_version.load(Ordering::Relaxed);
            let cfg = match state.config.lock() {
                Ok(c) => c.clone(),
                Err(_) => break,
            };

            let (tx, rx) = mpsc::channel::<notify::Result<Event>>();
            let mut watcher = match RecommendedWatcher::new(tx, notify::Config::default()) {
                Ok(w) => w,
                Err(_) => {
                    thread::sleep(Duration::from_secs(2));
                    continue;
                }
            };

            let mode = if cfg.include_subdirectories {
                RecursiveMode::Recursive
            } else {
                RecursiveMode::NonRecursive
            };

            for folder in &cfg.watch_folders {
                let p = Path::new(folder);
                if p.exists() && p.is_dir() {
                    let _ = watcher.watch(p, mode);
                }
            }

            loop {
                if state.should_quit.load(Ordering::Relaxed)
                    || state.watcher_version.load(Ordering::Relaxed) != version
                {
                    break;
                }

                let event = match rx.recv_timeout(Duration::from_millis(750)) {
                    Ok(Ok(ev)) => ev,
                    Ok(Err(_)) => continue,
                    Err(mpsc::RecvTimeoutError::Timeout) => continue,
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                };

                let is_relevant = matches!(
                    event.kind,
                    EventKind::Create(_) | EventKind::Modify(_)
                );
                if !is_relevant {
                    continue;
                }

                let current_cfg = match state.config.lock() {
                    Ok(c) => c.clone(),
                    Err(_) => break,
                };

                if current_cfg.paused {
                    continue;
                }

                for path in event.paths {
                    if !path.is_file() {
                        continue;
                    }
                    if !has_allowed_ext(&path, &current_cfg.extensions) {
                        continue;
                    }

                    let key = path.to_string_lossy().to_ascii_lowercase();
                    if sent_files.contains(&key) {
                        continue;
                    }

                    if !wait_until_ready(&path, Duration::from_secs(45)) {
                        continue;
                    }

                    // Double-check after waiting in case another event already sent it
                    if sent_files.contains(&key) {
                        continue;
                    }

                    let filename = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("clip")
                        .to_string();

                    let cfg_now = match state.config.lock() {
                        Ok(c) => c.clone(),
                        Err(_) => break,
                    };

                    if cfg_now.paused || cfg_now.device_host.trim().is_empty() {
                        continue;
                    }

                    state.set_active(Some(filename.clone()));
                    let mut ok = false;
                    let mut last_err = String::new();
                    let mut sent_bytes = 0u64;

                    let attempts = cfg_now.max_retries.max(1);
                    for attempt in 1..=attempts {
                        if state.should_quit.load(Ordering::Relaxed) {
                            break;
                        }
                        let res = upload_file(
                            &path,
                            &cfg_now.device_host,
                            cfg_now.device_port,
                            &cfg_now.device_pin,
                        );
                        if res.ok {
                            ok = true;
                            sent_bytes = res.bytes;
                            break;
                        } else {
                            last_err = res.error.unwrap_or_else(|| "Unknown error".to_string());
                            if last_err.contains("Invalid PIN") {
                                break;
                            }
                            if attempt < attempts {
                                thread::sleep(Duration::from_secs(2 * attempt as u64));
                            }
                        }
                    }

                    state.set_active(None);

                    if ok {
                        sent_files.insert(key);
                        state.record(
                            filename,
                            path.to_string_lossy().to_string(),
                            sent_bytes,
                            true,
                            "Delivered to DCIM/ClipDrop".to_string(),
                        );
                    } else {
                        state.record(
                            filename,
                            path.to_string_lossy().to_string(),
                            0,
                            false,
                            last_err,
                        );
                    }
                }
            }
        }
    });
}

fn has_allowed_ext(path: &PathBuf, allowed: &[String]) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    let ext_lower = ext.to_ascii_lowercase();
    allowed.iter().any(|a| a.trim().trim_start_matches('.').eq_ignore_ascii_case(&ext_lower))
}

fn wait_until_ready(path: &Path, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    let mut prev_size: Option<u64> = None;
    let mut stable_ticks = 0u8;

    while Instant::now() < deadline {
        if !path.exists() {
            return false;
        }

        let size = match std::fs::metadata(path) {
            Ok(m) => m.len(),
            Err(_) => {
                thread::sleep(Duration::from_millis(400));
                continue;
            }
        };

        if size == 0 {
            thread::sleep(Duration::from_millis(400));
            continue;
        }

        let can_open = OpenOptions::new().read(true).open(path).is_ok();
        if can_open && prev_size == Some(size) {
            stable_ticks += 1;
            if stable_ticks >= 2 {
                return true;
            }
        } else {
            stable_ticks = 0;
        }

        prev_size = Some(size);
        thread::sleep(Duration::from_millis(450));
    }

    false
}
