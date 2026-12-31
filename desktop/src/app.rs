use crate::autostart::set_autostart;
use crate::config::{detect_common_folders, AppConfig};
use crate::discovery::{discover_devices, DiscoveredDevice};
use crate::sender::ping_device;
use crate::state::SharedState;
use eframe::egui::{
    self, Color32, Frame, Margin, RichText, Rounding, ScrollArea, Stroke, Vec2,
    ViewportCommand,
};
use std::collections::HashSet;
use std::sync::atomic::Ordering;
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::Duration;

const BG: Color32 = Color32::from_rgb(10, 10, 12);
const SURFACE: Color32 = Color32::from_rgb(19, 19, 24);
const SURFACE_2: Color32 = Color32::from_rgb(28, 28, 36);
const BORDER: Color32 = Color32::from_rgb(42, 42, 54);
const TEXT: Color32 = Color32::from_rgb(243, 243, 247);
const MUTED: Color32 = Color32::from_rgb(139, 139, 153);
const ACCENT: Color32 = Color32::from_rgb(239, 68, 68);
const OK: Color32 = Color32::from_rgb(34, 197, 94);
const WARN: Color32 = Color32::from_rgb(245, 158, 11);

enum BgResult {
    Devices(Vec<DiscoveredDevice>),
    Ping(Result<String, String>),
}

pub struct ClipDropApp {
    state: Arc<SharedState>,
    draft: AppConfig,
    extensions_text: String,
    port_text: String,
    new_folder_text: String,
    selected_folders: HashSet<usize>,
    discovered: Vec<DiscoveredDevice>,
    scanning: bool,
    pinging: bool,
    status_msg: Option<(String, bool)>,
    rx: mpsc::Receiver<BgResult>,
    tx: mpsc::Sender<BgResult>,
    start_hidden: bool,
    hidden_once: bool,
}

impl ClipDropApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        state: Arc<SharedState>,
        start_hidden: bool,
    ) -> Self {
        apply_theme(&cc.egui_ctx);
        if let Ok(mut guard) = state.egui_ctx.lock() {
            *guard = Some(cc.egui_ctx.clone());
        }

        let draft = state.config.lock().map(|c| c.clone()).unwrap_or_default();
        let extensions_text = draft.extensions.join(", ");
        let port_text = draft.device_port.to_string();
        let (tx, rx) = mpsc::channel();

        Self {
            state,
            draft,
            extensions_text,
            port_text,
            new_folder_text: String::new(),
            selected_folders: HashSet::new(),
            discovered: Vec::new(),
            scanning: false,
            pinging: false,
            status_msg: None,
            rx,
            tx,
            start_hidden,
            hidden_once: false,
        }
    }

    fn save_config(&mut self) {
        self.draft.device_host = self.draft.device_host.trim().to_string();
        self.draft.device_pin = self.draft.device_pin.trim().to_string();
        self.draft.device_name = self.draft.device_name.trim().to_string();
        self.draft.device_port = self.port_text.trim().parse::<u16>().unwrap_or(48765);
        self.draft.extensions = self
            .extensions_text
            .split(',')
            .map(|s| s.trim().trim_start_matches('.').to_ascii_lowercase())
            .filter(|s| !s.is_empty())
            .collect();

        if let Err(e) = set_autostart(self.draft.autostart) {
            self.status_msg = Some((format!("Autostart warning: {e}"), false));
        }

        match self.draft.save() {
            Ok(()) => {
                if let Ok(mut cfg) = self.state.config.lock() {
                    *cfg = self.draft.clone();
                }
                self.state.bump_watcher();
                self.status_msg = Some(("Settings saved & watcher updated".to_string(), true));
            }
            Err(e) => {
                self.status_msg = Some((format!("Save failed: {e}"), false));
            }
        }
    }

    fn add_folder_unique(&mut self, path: String) -> bool {
        let trimmed = path.trim().to_string();
        if trimmed.is_empty() {
            return false;
        }
        if self
            .draft
            .watch_folders
            .iter()
            .any(|existing| existing.eq_ignore_ascii_case(&trimmed))
        {
            return false;
        }
        self.draft.watch_folders.push(trimmed);
        true
    }

    fn pick_multiple_folders(&mut self) {
        if let Some(paths) = rfd::FileDialog::new()
            .set_title("Select folders to watch (NVIDIA, OBS, ShareX, etc.)")
            .pick_folders()
        {
            let mut added = 0;
            for p in paths {
                if self.add_folder_unique(p.to_string_lossy().to_string()) {
                    added += 1;
                }
            }
            if added > 0 {
                self.save_config();
                self.status_msg = Some((format!("Added {added} folder(s)"), true));
            }
        }
    }

    fn auto_detect_folders(&mut self) {
        let found = detect_common_folders();
        let mut added = 0;
        for f in found {
            if self.add_folder_unique(f) {
                added += 1;
            }
        }
        if added > 0 {
            self.save_config();
            self.status_msg = Some((format!("Auto-detected {added} new folder(s)"), true));
        } else {
            self.status_msg = Some(("No new standard clip folders found".to_string(), true));
        }
    }

    fn start_scan(&mut self) {
        if self.scanning {
            return;
        }
        self.scanning = true;
        self.discovered.clear();
        self.status_msg = Some(("Scanning local network...".to_string(), true));
        let tx = self.tx.clone();
        let st = self.state.clone();
        thread::spawn(move || {
            let devices = discover_devices(Duration::from_millis(1600));
            let _ = tx.send(BgResult::Devices(devices));
            st.request_repaint();
        });
    }

    fn start_ping(&mut self) {
        if self.pinging {
            return;
        }
        let host = self.draft.device_host.trim().to_string();
        let port = self.port_text.trim().parse::<u16>().unwrap_or(48765);
        self.pinging = true;
        let tx = self.tx.clone();
        let st = self.state.clone();
        thread::spawn(move || {
            let res = ping_device(&host, port).map(|d| d.name);
            let _ = tx.send(BgResult::Ping(res));
            st.request_repaint();
        });
    }

    fn poll_background(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                BgResult::Devices(devs) => {
                    self.scanning = false;
                    let count = devs.len();
                    self.discovered = devs;
                    self.status_msg = if count == 0 {
                        Some(("No phones found on LAN / VPN".to_string(), false))
                    } else {
                        Some((format!("Found {count} device(s)"), true))
                    };
                }
                BgResult::Ping(Ok(name)) => {
                    self.pinging = false;
                    self.status_msg = Some((format!("Online: {name}"), true));
                }
                BgResult::Ping(Err(e)) => {
                    self.pinging = false;
                    self.status_msg = Some((format!("Offline: {e}"), false));
                }
            }
        }
    }
}

impl eframe::App for ClipDropApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.start_hidden && !self.hidden_once {
            self.hidden_once = true;
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        }

        if self.state.should_quit.load(Ordering::Relaxed) {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }

        if self.state.show_window_requested.swap(false, Ordering::Relaxed) {
            ctx.send_viewport_cmd(ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(ViewportCommand::Focus);
        }

        // Intercept close button -> minimize to tray instead of quitting
        if ctx.input(|i| i.viewport().close_requested())
            && !self.state.should_quit.load(Ordering::Relaxed)
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            return;
        }

        // Sync paused state in case tray toggled it
        if let Ok(cfg) = self.state.config.lock() {
            if cfg.paused != self.draft.paused {
                self.draft.paused = cfg.paused;
            }
        }

        self.poll_background();

        egui::CentralPanel::default()
            .frame(Frame::none().fill(BG).inner_margin(Margin::same(18.0)))
            .show(ctx, |ui| {
                // Header
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(12.0), egui::Sense::hover());
                    ui.painter().circle_filled(rect.center(), 5.5, ACCENT);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("ClipDrop").size(20.0).strong().color(TEXT));
                        ui.label(
                            RichText::new("Native clip & screenshot streamer for Android")
                                .size(11.5)
                                .color(MUTED),
                        );
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(RichText::new("Save").strong().color(Color32::WHITE))
                                    .fill(ACCENT)
                                    .rounding(Rounding::same(8.0)),
                            )
                            .clicked()
                        {
                            self.save_config();
                        }

                        let pause_label = if self.draft.paused { "Resume" } else { "Pause" };
                        if ui
                            .add(
                                egui::Button::new(pause_label)
                                    .fill(SURFACE_2)
                                    .stroke(Stroke::new(1.0_f32, BORDER))
                                    .rounding(Rounding::same(8.0)),
                            )
                            .clicked()
                        {
                            self.draft.paused = !self.draft.paused;
                            let _ = self.draft.save();
                            if let Ok(mut cfg) = self.state.config.lock() {
                                cfg.paused = self.draft.paused;
                            }
                        }

                        let status_color = if self.draft.paused { WARN } else { OK };
                        let status_text = if self.draft.paused { "Paused" } else { "Watching" };
                        Frame::none()
                            .fill(SURFACE)
                            .stroke(Stroke::new(1.0_f32, BORDER))
                            .rounding(Rounding::same(20.0))
                            .inner_margin(Margin::symmetric(10.0, 5.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let (r, _) = ui
                                        .allocate_exact_size(Vec2::splat(8.0), egui::Sense::hover());
                                    ui.painter().circle_filled(r.center(), 4.0, status_color);
                                    ui.label(RichText::new(status_text).size(12.0).strong().color(TEXT));
                                });
                            });
                    });
                });

                ui.add_space(10.0);

                if let Some(active) = self.state.active_file.lock().ok().and_then(|a| a.clone()) {
                    Frame::none()
                        .fill(Color32::from_rgba_unmultiplied(239, 68, 68, 35))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(239, 68, 68, 90)))
                        .rounding(Rounding::same(10.0))
                        .inner_margin(Margin::symmetric(12.0, 7.0))
                        .show(ui, |ui| {
                            ui.label(RichText::new(format!("Streaming: {active}")).color(TEXT));
                        });
                    ui.add_space(8.0);
                }

                if let Some((ref msg, ok)) = self.status_msg {
                    ui.label(
                        RichText::new(msg)
                            .size(12.0)
                            .color(if ok { OK } else { ACCENT }),
                    );
                    ui.add_space(6.0);
                }

                ScrollArea::vertical().show(ui, |ui| {
                    ui.columns(2, |cols| {
                        // LEFT: Watch Folders
                        card(&mut cols[0], "WATCH FOLDERS", |ui| {
                            ui.horizontal(|ui| {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("+ Add Folders...").strong().color(TEXT),
                                        )
                                        .fill(ACCENT.linear_multiply(0.85))
                                        .rounding(Rounding::same(8.0)),
                                    )
                                    .clicked()
                                {
                                    self.pick_multiple_folders();
                                }
                                if ui.button("Auto-detect").clicked() {
                                    self.auto_detect_folders();
                                }
                                if !self.selected_folders.is_empty()
                                    && ui.button(format!("Remove ({})", self.selected_folders.len())).clicked()
                                {
                                    let mut idx: Vec<usize> =
                                        self.selected_folders.drain().collect();
                                    idx.sort_unstable_by(|a, b| b.cmp(a));
                                    for i in idx {
                                        if i < self.draft.watch_folders.len() {
                                            self.draft.watch_folders.remove(i);
                                        }
                                    }
                                    self.save_config();
                                }
                            });

                            ui.add_space(8.0);

                            if self.draft.watch_folders.is_empty() {
                                ui.label(
                                    RichText::new("No folders selected yet. Click \"+ Add Folders...\" to pick NVIDIA, OBS, ShareX, etc.")
                                        .size(12.0)
                                        .color(MUTED),
                                );
                            } else {
                                let mut remove_single: Option<usize> = None;
                                for (i, folder) in self.draft.watch_folders.iter().enumerate() {
                                    Frame::none()
                                        .fill(SURFACE_2)
                                        .stroke(Stroke::new(1.0_f32, BORDER))
                                        .rounding(Rounding::same(8.0))
                                        .inner_margin(Margin::symmetric(8.0, 5.0))
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                let mut checked = self.selected_folders.contains(&i);
                                                if ui.checkbox(&mut checked, "").changed() {
                                                    if checked {
                                                        self.selected_folders.insert(i);
                                                    } else {
                                                        self.selected_folders.remove(&i);
                                                    }
                                                }
                                                ui.label(RichText::new(folder).size(12.0).color(TEXT));
                                                ui.with_layout(
                                                    egui::Layout::right_to_left(egui::Align::Center),
                                                    |ui| {
                                                        if ui.small_button("×").clicked() {
                                                            remove_single = Some(i);
                                                        }
                                                    },
                                                );
                                            });
                                        });
                                    ui.add_space(4.0);
                                }
                                if let Some(idx) = remove_single {
                                    self.draft.watch_folders.remove(idx);
                                    self.selected_folders.clear();
                                    self.save_config();
                                }
                            }

                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.new_folder_text)
                                        .hint_text("Or paste folder path...")
                                        .desired_width(ui.available_width() - 56.0),
                                );
                                if ui.button("Add").clicked() {
                                    let p = std::mem::take(&mut self.new_folder_text);
                                    if self.add_folder_unique(p) {
                                        self.save_config();
                                    }
                                }
                            });

                            ui.add_space(8.0);
                            ui.label(RichText::new("Extensions").size(11.5).color(MUTED));
                            ui.add(
                                egui::TextEdit::singleline(&mut self.extensions_text)
                                    .desired_width(f32::INFINITY),
                            );
                            ui.add_space(6.0);
                            ui.checkbox(&mut self.draft.include_subdirectories, "Include subfolders");
                            ui.checkbox(&mut self.draft.autostart, "Start with Windows (minimized to tray)");
                        });

                        // RIGHT: Android Device
                        card(&mut cols[1], "ANDROID DEVICE", |ui| {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(RichText::new("Device IP (LAN / VPN)").size(11.5).color(MUTED));
                                    ui.add(
                                        egui::TextEdit::singleline(&mut self.draft.device_host)
                                            .hint_text("192.168.1.42")
                                            .desired_width(180.0),
                                    );
                                });
                                ui.vertical(|ui| {
                                    ui.label(RichText::new("Port").size(11.5).color(MUTED));
                                    ui.add(
                                        egui::TextEdit::singleline(&mut self.port_text)
                                            .desired_width(80.0),
                                    );
                                });
                            });
                            ui.add_space(6.0);
                            ui.label(RichText::new("6-Digit PIN (from ClipDrop Android app)").size(11.5).color(MUTED));
                            ui.add(
                                egui::TextEdit::singleline(&mut self.draft.device_pin)
                                    .hint_text("e.g. 482910")
                                    .desired_width(f32::INFINITY),
                            );
                            ui.add_space(6.0);
                            ui.label(RichText::new("Device Label (optional)").size(11.5).color(MUTED));
                            ui.add(
                                egui::TextEdit::singleline(&mut self.draft.device_name)
                                    .hint_text("My Phone")
                                    .desired_width(f32::INFINITY),
                            );

                            ui.add_space(10.0);
                            ui.horizontal(|ui| {
                                let scan_lbl = if self.scanning { "Scanning..." } else { "Scan LAN" };
                                if ui.button(scan_lbl).clicked() {
                                    self.start_scan();
                                }
                                let ping_lbl = if self.pinging { "Pinging..." } else { "Test Connection" };
                                if ui.button(ping_lbl).clicked() {
                                    self.start_ping();
                                }
                            });

                            if !self.discovered.is_empty() {
                                ui.add_space(8.0);
                                let mut picked: Option<DiscoveredDevice> = None;
                                for d in &self.discovered {
                                    if ui
                                        .button(format!("{}  ({}:{})", d.name, d.host, d.port))
                                        .clicked()
                                    {
                                        picked = Some(d.clone());
                                    }
                                }
                                if let Some(d) = picked {
                                    self.draft.device_host = d.host;
                                    self.draft.device_port = d.port;
                                    self.port_text = d.port.to_string();
                                    self.draft.device_name = d.name.clone();
                                    self.status_msg = Some((
                                        format!("Selected {d_name} — enter PIN and click Save", d_name = d.name),
                                        true,
                                    ));
                                }
                            }
                        });
                    });

                    ui.add_space(14.0);

                    // Activity Card
                    card(ui, "TRANSFER ACTIVITY", |ui| {
                        let sent = self.state.total_sent.load(Ordering::Relaxed);
                        let failed = self.state.total_failed.load(Ordering::Relaxed);
                        let folders = self.draft.watch_folders.len();
                        ui.horizontal(|ui| {
                            stat_box(ui, "Delivered", &sent.to_string(), OK);
                            stat_box(ui, "Failed", &failed.to_string(), if failed > 0 { ACCENT } else { TEXT });
                            stat_box(ui, "Folders", &folders.to_string(), TEXT);
                        });
                        ui.add_space(10.0);

                        let history = self
                            .state
                            .history
                            .lock()
                            .map(|h| h.iter().cloned().collect::<Vec<_>>())
                            .unwrap_or_default();

                        if history.is_empty() {
                            ui.label(
                                RichText::new("No transfers yet. Save a clip or screenshot to send it automatically.")
                                    .size(12.0)
                                    .color(MUTED),
                            );
                        } else {
                            for item in history.iter().take(25) {
                                let border = if item.ok {
                                    BORDER
                                } else {
                                    Color32::from_rgba_unmultiplied(239, 68, 68, 120)
                                };
                                Frame::none()
                                    .fill(SURFACE_2)
                                    .stroke(Stroke::new(1.0_f32, border))
                                    .rounding(Rounding::same(8.0))
                                    .inner_margin(Margin::symmetric(10.0, 6.0))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.vertical(|ui| {
                                                ui.label(RichText::new(&item.filename).strong().color(TEXT));
                                                let meta = if item.ok {
                                                    format!("{} · {} · {}", item.timestamp, fmt_bytes(item.bytes), item.message)
                                                } else {
                                                    format!("{} · {}", item.timestamp, item.message)
                                                };
                                                ui.label(RichText::new(meta).size(11.0).color(MUTED));
                                            });
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    let (lbl, col) = if item.ok {
                                                        ("OK", OK)
                                                    } else {
                                                        ("FAIL", ACCENT)
                                                    };
                                                    ui.label(RichText::new(lbl).size(11.0).strong().color(col));
                                                },
                                            );
                                        });
                                    });
                                ui.add_space(4.0);
                            }
                        }
                    });
                });
            });
    }
}

fn card(ui: &mut egui::Ui, title: &str, add_contents: impl FnOnce(&mut egui::Ui)) {
    Frame::none()
        .fill(SURFACE)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .rounding(Rounding::same(14.0))
        .inner_margin(Margin::same(14.0))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new(title).size(11.0).strong().color(MUTED));
            ui.add_space(8.0);
            add_contents(ui);
        });
}

fn stat_box(ui: &mut egui::Ui, label: &str, value: &str, color: Color32) {
    Frame::none()
        .fill(SURFACE_2)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .rounding(Rounding::same(10.0))
        .inner_margin(Margin::symmetric(14.0, 8.0))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(value).size(18.0).strong().color(color));
                ui.label(RichText::new(label).size(10.5).color(MUTED));
            });
        });
}

fn fmt_bytes(b: u64) -> String {
    if b < 1024 {
        format!("{b} B")
    } else if b < 1_048_576 {
        format!("{:.1} KB", b as f64 / 1024.0)
    } else {
        format!("{:.2} MB", b as f64 / 1_048_576.0)
    }
}

fn apply_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = SURFACE;
    visuals.extreme_bg_color = SURFACE_2;
    visuals.widgets.noninteractive.bg_fill = SURFACE;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    visuals.widgets.inactive.bg_fill = SURFACE_2;
    visuals.widgets.inactive.weak_bg_fill = SURFACE_2;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(38, 38, 48);
    visuals.widgets.active.bg_fill = ACCENT;
    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(239, 68, 68, 90);
    ctx.set_visuals(visuals);
}
