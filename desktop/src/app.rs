use crate::autostart::set_autostart;
use crate::config::{detect_common_folders, AppConfig};
use crate::discovery::{discover_devices, DiscoveredDevice};
use crate::i18n::{tr, Lang};
use crate::sender::ping_device;
use crate::state::SharedState;
use crate::updater::{check_for_update, download_and_launch, UpdateInfo, CURRENT_VERSION};
use eframe::egui::{
    self, Color32, Frame, Margin, RichText, Rounding, ScrollArea, Stroke, Vec2, ViewportCommand,
};
use std::collections::HashSet;
use std::sync::atomic::Ordering;
use std::sync::{mpsc, Arc};
use std::thread;

const BG: Color32 = Color32::from_rgb(24, 25, 28);
const SIDEBAR: Color32 = Color32::from_rgb(20, 21, 24);
const PANEL: Color32 = Color32::from_rgb(32, 34, 38);
const INPUT_BG: Color32 = Color32::from_rgb(18, 19, 22);
const BORDER: Color32 = Color32::from_rgb(45, 48, 54);
const TEXT: Color32 = Color32::from_rgb(230, 232, 236);
const MUTED: Color32 = Color32::from_rgb(144, 150, 162);
const ACCENT: Color32 = Color32::from_rgb(79, 140, 255);
const OK: Color32 = Color32::from_rgb(63, 185, 128);
const WARN: Color32 = Color32::from_rgb(217, 165, 64);
const ERR: Color32 = Color32::from_rgb(220, 96, 96);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Folders,
    Device,
    Activity,
    General,
}

enum BgResult {
    Devices(Vec<DiscoveredDevice>),
    Ping(Result<String, String>),
    UpdateCheck(Result<Option<UpdateInfo>, String>),
    UpdateLaunched(Result<(), String>),
}

pub struct ClipDropApp {
    state: Arc<SharedState>,
    draft: AppConfig,
    lang: Lang,
    tab: Tab,
    extensions_text: String,
    port_text: String,
    new_folder_text: String,
    selected_folders: HashSet<usize>,
    discovered: Vec<DiscoveredDevice>,
    scanning: bool,
    pinging: bool,
    checking_update: bool,
    installing_update: bool,
    available_update: Option<UpdateInfo>,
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
        let lang = Lang::from_code(&draft.language);
        let extensions_text = draft.extensions.join(", ");
        let port_text = draft.device_port.to_string();
        let (tx, rx) = mpsc::channel();

        let mut app = Self {
            state,
            draft,
            lang,
            tab: Tab::Folders,
            extensions_text,
            port_text,
            new_folder_text: String::new(),
            selected_folders: HashSet::new(),
            discovered: Vec::new(),
            scanning: false,
            pinging: false,
            checking_update: false,
            installing_update: false,
            available_update: None,
            status_msg: None,
            rx,
            tx,
            start_hidden,
            hidden_once: false,
        };
        app.start_update_check(true);
        app
    }

    fn set_lang(&mut self, lang: Lang) {
        self.lang = lang;
        self.draft.language = lang.code().to_string();
        let _ = self.draft.save();
        if let Ok(mut cfg) = self.state.config.lock() {
            cfg.language = self.draft.language.clone();
        }
    }

    fn save_config(&mut self) {
        self.draft.device_host = self.draft.device_host.trim().to_string();
        self.draft.device_pin = self.draft.device_pin.trim().to_string();
        self.draft.device_name = self.draft.device_name.trim().to_string();
        self.draft.device_port = self.port_text.trim().parse::<u16>().unwrap_or(48765);
        self.draft.language = self.lang.code().to_string();
        self.draft.extensions = self
            .extensions_text
            .split(',')
            .map(|s| s.trim().trim_start_matches('.').to_ascii_lowercase())
            .filter(|s| !s.is_empty())
            .collect();

        if let Err(e) = set_autostart(self.draft.autostart) {
            self.status_msg = Some((format!("Autostart error: {e}"), false));
        }

        match self.draft.save() {
            Ok(()) => {
                if let Ok(mut cfg) = self.state.config.lock() {
                    *cfg = self.draft.clone();
                }
                self.state.bump_watcher();
                let msg = if self.lang == Lang::Ru {
                    "Сохранено."
                } else {
                    "Saved."
                };
                self.status_msg = Some((msg.to_string(), true));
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
        let title = if self.lang == Lang::Ru {
            "Выбери папки для отслеживания"
        } else {
            "Choose folders to watch"
        };
        if let Some(paths) = rfd::FileDialog::new().set_title(title).pick_folders() {
            let mut added = 0;
            for p in paths {
                if self.add_folder_unique(p.to_string_lossy().to_string()) {
                    added += 1;
                }
            }
            if added > 0 {
                self.save_config();
                let msg = if self.lang == Lang::Ru {
                    format!("Добавлено папок: {added}")
                } else {
                    format!("Added {added} folder(s).")
                };
                self.status_msg = Some((msg, true));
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
            let msg = if self.lang == Lang::Ru {
                format!("Найдено и добавлено: {added}")
            } else {
                format!("Found and added {added} folder(s).")
            };
            self.status_msg = Some((msg, true));
        } else {
            let msg = if self.lang == Lang::Ru {
                "Новых стандартных папок не найдено."
            } else {
                "No new default folders found."
            };
            self.status_msg = Some((msg.to_string(), true));
        }
    }

    fn start_scan(&mut self) {
        if self.scanning {
            return;
        }
        self.scanning = true;
        self.discovered.clear();
        let msg = if self.lang == Lang::Ru {
            "Сканирую локальную сеть..."
        } else {
            "Scanning local network..."
        };
        self.status_msg = Some((msg.to_string(), true));
        let tx = self.tx.clone();
        let st = self.state.clone();
        let port = self.port_text.trim().parse::<u16>().unwrap_or(48765);
        thread::spawn(move || {
            let devices = discover_devices(port);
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

    fn start_update_check(&mut self, silent: bool) {
        if self.checking_update || self.installing_update {
            return;
        }
        self.checking_update = true;
        if !silent {
            let m = if self.lang == Lang::Ru {
                "Проверяю обновления..."
            } else {
                "Checking for updates..."
            };
            self.status_msg = Some((m.to_string(), true));
        }
        let tx = self.tx.clone();
        let st = self.state.clone();
        thread::spawn(move || {
            let res = check_for_update();
            let _ = tx.send(BgResult::UpdateCheck(res));
            st.request_repaint();
        });
    }

    fn start_install_update(&mut self) {
        let Some(info) = self.available_update.clone() else {
            return;
        };
        if self.installing_update {
            return;
        }
        self.installing_update = true;
        let m = if self.lang == Lang::Ru {
            format!("Скачиваю обновление v{}...", info.version)
        } else {
            format!("Downloading update v{}...", info.version)
        };
        self.status_msg = Some((m, true));
        let tx = self.tx.clone();
        let st = self.state.clone();
        thread::spawn(move || {
            let res = download_and_launch(&info).map(|_| ());
            let _ = tx.send(BgResult::UpdateLaunched(res));
            st.request_repaint();
        });
    }

    fn poll_background(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                BgResult::UpdateCheck(Ok(Some(info))) => {
                    self.checking_update = false;
                    let m = if self.lang == Lang::Ru {
                        format!("Доступна новая версия: v{}", info.version)
                    } else {
                        format!("Update available: v{}", info.version)
                    };
                    self.available_update = Some(info);
                    self.status_msg = Some((m, true));
                }
                BgResult::UpdateCheck(Ok(None)) => {
                    self.checking_update = false;
                }
                BgResult::UpdateCheck(Err(e)) => {
                    self.checking_update = false;
                    self.status_msg = Some((e, false));
                }
                BgResult::UpdateLaunched(Ok(())) => {
                    self.installing_update = false;
                    self.state.request_quit();
                }
                BgResult::UpdateLaunched(Err(e)) => {
                    self.installing_update = false;
                    self.status_msg = Some((e, false));
                }
                BgResult::Devices(devs) => {
                    self.scanning = false;
                    let count = devs.len();
                    self.discovered = devs;
                    self.status_msg = if count == 0 {
                        Some((
                            if self.lang == Lang::Ru {
                                "В сети ничего не найдено."
                            } else {
                                "No devices responded on LAN."
                            }
                            .to_string(),
                            false,
                        ))
                    } else {
                        Some((
                            if self.lang == Lang::Ru {
                                format!("Найдено устройств: {count}")
                            } else {
                                format!("Found {count} device(s).")
                            },
                            true,
                        ))
                    };
                }
                BgResult::Ping(Ok(name)) => {
                    self.pinging = false;
                    let m = if self.lang == Lang::Ru {
                        format!("На связи: {name}")
                    } else {
                        format!("Connected: {name}")
                    };
                    self.status_msg = Some((m, true));
                }
                BgResult::Ping(Err(e)) => {
                    self.pinging = false;
                    let m = if self.lang == Lang::Ru {
                        format!("Нет связи: {e}")
                    } else {
                        format!("Unreachable: {e}")
                    };
                    self.status_msg = Some((m, false));
                }
            }
        }
    }

    fn draw_folders(&mut self, ui: &mut egui::Ui) {
        let s = tr(self.lang);
        ui.label(RichText::new(s.folders_title).size(16.0).strong().color(TEXT));
        ui.label(RichText::new(s.folders_desc).size(12.0).color(MUTED));
        ui.add_space(12.0);

        ui.horizontal(|ui| {
            if primary_button(ui, s.add_folders).clicked() {
                self.pick_multiple_folders();
            }
            if ui.button(s.auto_detect).clicked() {
                self.auto_detect_folders();
            }
            if !self.selected_folders.is_empty()
                && ui
                    .button(format!("{} ({})", s.remove_selected, self.selected_folders.len()))
                    .clicked()
            {
                let mut idx: Vec<usize> = self.selected_folders.drain().collect();
                idx.sort_unstable_by(|a, b| b.cmp(a));
                for i in idx {
                    if i < self.draft.watch_folders.len() {
                        self.draft.watch_folders.remove(i);
                    }
                }
                self.save_config();
            }
        });

        ui.add_space(10.0);

        Frame::none()
            .fill(INPUT_BG)
            .stroke(Stroke::new(1.0_f32, BORDER))
            .rounding(Rounding::same(5.0))
            .inner_margin(Margin::same(6.0))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.set_min_height(180.0);

                if self.draft.watch_folders.is_empty() {
                    ui.add_space(64.0);
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new(s.no_folders).size(12.5).color(MUTED));
                        ui.label(RichText::new(s.no_folders_hint).size(11.5).color(MUTED));
                    });
                } else {
                    let mut remove_single: Option<usize> = None;
                    ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                        for (i, folder) in self.draft.watch_folders.iter().enumerate() {
                            ui.horizontal(|ui| {
                                let mut checked = self.selected_folders.contains(&i);
                                if ui.checkbox(&mut checked, "").changed() {
                                    if checked {
                                        self.selected_folders.insert(i);
                                    } else {
                                        self.selected_folders.remove(&i);
                                    }
                                }
                                ui.label(RichText::new(folder).size(12.5).color(TEXT));
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.small_button(s.remove).clicked() {
                                            remove_single = Some(i);
                                        }
                                    },
                                );
                            });
                            if i + 1 < self.draft.watch_folders.len() {
                                ui.separator();
                            }
                        }
                    });
                    if let Some(idx) = remove_single {
                        self.draft.watch_folders.remove(idx);
                        self.selected_folders.clear();
                        self.save_config();
                    }
                }
            });

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.new_folder_text)
                    .hint_text(s.paste_path_hint)
                    .desired_width(ui.available_width() - 80.0),
            );
            if ui.button(s.add).clicked() {
                let p = std::mem::take(&mut self.new_folder_text);
                if self.add_folder_unique(p) {
                    self.save_config();
                }
            }
        });

        ui.add_space(14.0);
        ui.separator();
        ui.add_space(10.0);

        ui.checkbox(&mut self.draft.include_subdirectories, s.watch_subfolders);
        ui.add_space(6.0);
        ui.label(RichText::new(s.extensions).size(12.0).color(MUTED));
        ui.add(
            egui::TextEdit::singleline(&mut self.extensions_text).desired_width(f32::INFINITY),
        );
    }

    fn draw_device(&mut self, ui: &mut egui::Ui) {
        let s = tr(self.lang);
        ui.label(RichText::new(s.device_title).size(16.0).strong().color(TEXT));
        ui.label(RichText::new(s.device_desc).size(12.0).color(MUTED));
        ui.add_space(14.0);

        egui::Grid::new("device_form")
            .num_columns(2)
            .spacing([14.0, 10.0])
            .show(ui, |ui| {
                ui.label(RichText::new(s.ip_address).color(MUTED));
                ui.add(
                    egui::TextEdit::singleline(&mut self.draft.device_host)
                        .hint_text("192.168.1.42")
                        .desired_width(240.0),
                );
                ui.end_row();

                ui.label(RichText::new(s.port).color(MUTED));
                ui.add(
                    egui::TextEdit::singleline(&mut self.port_text).desired_width(100.0),
                );
                ui.end_row();

                ui.label(RichText::new(s.pin_label).color(MUTED));
                ui.add(
                    egui::TextEdit::singleline(&mut self.draft.device_pin)
                        .hint_text("482910")
                        .desired_width(140.0),
                );
                ui.end_row();

                ui.label(RichText::new(s.label_field).color(MUTED));
                ui.add(
                    egui::TextEdit::singleline(&mut self.draft.device_name)
                        .hint_text(s.label_hint)
                        .desired_width(240.0),
                );
                ui.end_row();
            });

        ui.add_space(14.0);
        ui.horizontal(|ui| {
            let scan_lbl = if self.scanning { s.scanning } else { s.scan_network };
            if ui.button(scan_lbl).clicked() {
                self.start_scan();
            }
            let ping_lbl = if self.pinging { s.checking } else { s.test_connection };
            if ui.button(ping_lbl).clicked() {
                self.start_ping();
            }
            if primary_button(ui, s.save).clicked() {
                self.save_config();
            }
        });

        if !self.discovered.is_empty() {
            ui.add_space(16.0);
            ui.label(RichText::new(s.found_on_network).size(12.0).strong().color(MUTED));
            ui.add_space(6.0);
            let mut picked: Option<DiscoveredDevice> = None;
            Frame::none()
                .fill(INPUT_BG)
                .stroke(Stroke::new(1.0_f32, BORDER))
                .rounding(Rounding::same(5.0))
                .inner_margin(Margin::same(6.0))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    for (i, d) in self.discovered.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&d.name).strong().color(TEXT));
                            ui.label(
                                RichText::new(format!("{}:{}  [{}]", d.host, d.port, d.via))
                                    .size(12.0)
                                    .color(MUTED),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.small_button(s.use_btn).clicked() {
                                        picked = Some(d.clone());
                                    }
                                },
                            );
                        });
                        if i + 1 < self.discovered.len() {
                            ui.separator();
                        }
                    }
                });
            if let Some(d) = picked {
                self.draft.device_host = d.host;
                self.draft.device_port = d.port;
                self.port_text = d.port.to_string();
                self.draft.device_name = d.name.clone();
                let m = if self.lang == Lang::Ru {
                    format!("Выбран {}. Впиши PIN и нажми «Сохранить».", d.name)
                } else {
                    format!("Selected {}. Enter PIN and click Save.", d.name)
                };
                self.status_msg = Some((m, true));
            }
        }
    }

    fn draw_activity(&mut self, ui: &mut egui::Ui) {
        let s = tr(self.lang);
        let sent = self.state.total_sent.load(Ordering::Relaxed);
        let failed = self.state.total_failed.load(Ordering::Relaxed);

        ui.horizontal(|ui| {
            ui.label(RichText::new(s.activity_title).size(16.0).strong().color(TEXT));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("{sent} {}  ·  {failed} {}", s.sent_word, s.failed_word))
                        .size(12.0)
                        .color(MUTED),
                );
            });
        });
        ui.add_space(10.0);

        let history = self
            .state
            .history
            .lock()
            .map(|h| h.iter().cloned().collect::<Vec<_>>())
            .unwrap_or_default();

        Frame::none()
            .fill(INPUT_BG)
            .stroke(Stroke::new(1.0_f32, BORDER))
            .rounding(Rounding::same(5.0))
            .inner_margin(Margin::same(8.0))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.set_min_height(300.0);
                if history.is_empty() {
                    ui.add_space(120.0);
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new(s.nothing_sent).color(MUTED));
                    });
                } else {
                    ScrollArea::vertical().max_height(340.0).show(ui, |ui| {
                        for (i, item) in history.iter().enumerate() {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(&item.timestamp).size(11.5).color(MUTED));
                                let (st_txt, st_col) = if item.ok {
                                    ("OK", OK)
                                } else {
                                    ("ERR", ERR)
                                };
                                ui.label(RichText::new(st_txt).size(11.0).strong().color(st_col));
                                ui.label(RichText::new(&item.filename).size(12.5).color(TEXT));
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let tail = if item.ok {
                                            fmt_bytes(item.bytes)
                                        } else {
                                            item.message.clone()
                                        };
                                        ui.label(
                                            RichText::new(tail)
                                                .size(11.5)
                                                .color(if item.ok { MUTED } else { ERR }),
                                        );
                                    },
                                );
                            });
                            if i + 1 < history.len() {
                                ui.separator();
                            }
                        }
                    });
                }
            });
    }

    fn draw_general(&mut self, ui: &mut egui::Ui) {
        let s = tr(self.lang);
        ui.label(RichText::new(s.general_title).size(16.0).strong().color(TEXT));
        ui.add_space(14.0);

        ui.label(RichText::new(s.language).size(12.0).color(MUTED));
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            for candidate in [Lang::En, Lang::Ru] {
                let selected = self.lang == candidate;
                let btn = egui::Button::new(
                    RichText::new(candidate.label()).color(if selected {
                        Color32::WHITE
                    } else {
                        TEXT
                    }),
                )
                .fill(if selected { ACCENT } else { PANEL })
                .rounding(Rounding::same(4.0));
                if ui.add(btn).clicked() {
                    self.set_lang(candidate);
                }
            }
        });

        ui.add_space(14.0);
        ui.checkbox(&mut self.draft.autostart, s.autostart_label);
        ui.add_space(6.0);
        ui.checkbox(&mut self.draft.paused, s.pause_watching_label);

        ui.add_space(14.0);
        if primary_button(ui, s.apply_save).clicked() {
            self.save_config();
        }

        ui.add_space(16.0);
        ui.separator();
        ui.add_space(10.0);

        ui.label(
            RichText::new(if self.lang == Lang::Ru {
                format!("Обновления (текущая: v{CURRENT_VERSION})")
            } else {
                format!("Updates (current: v{CURRENT_VERSION})")
            })
            .size(12.0)
            .color(MUTED),
        );
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let check_lbl = if self.checking_update {
                if self.lang == Lang::Ru { "Проверка..." } else { "Checking..." }
            } else if self.lang == Lang::Ru {
                "Проверить обновления"
            } else {
                "Check for updates"
            };
            if ui.button(check_lbl).clicked() {
                self.start_update_check(false);
            }
            if let Some(ref info) = self.available_update {
                let install_lbl = if self.installing_update {
                    if self.lang == Lang::Ru {
                        "Скачиваю...".to_string()
                    } else {
                        "Downloading...".to_string()
                    }
                } else if self.lang == Lang::Ru {
                    format!("Установить v{}", info.version)
                } else {
                    format!("Install v{}", info.version)
                };
                if primary_button(ui, &install_lbl).clicked() {
                    self.start_install_update();
                }
            }
        });

        ui.add_space(16.0);
        ui.separator();
        ui.add_space(10.0);

        ui.label(RichText::new(s.config_file).size(12.0).color(MUTED));
        ui.label(
            RichText::new(AppConfig::config_path().to_string_lossy().to_string())
                .size(11.5)
                .color(TEXT),
        );
        ui.add_space(8.0);
        ui.label(RichText::new(s.tray_hint).size(11.5).color(MUTED));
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

        if ctx.input(|i| i.viewport().close_requested())
            && !self.state.should_quit.load(Ordering::Relaxed)
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            return;
        }

        if let Ok(cfg) = self.state.config.lock() {
            if cfg.paused != self.draft.paused {
                self.draft.paused = cfg.paused;
            }
        }

        self.poll_background();
        let s = tr(self.lang);

        // Bottom status bar
        egui::TopBottomPanel::bottom("status_bar")
            .frame(
                Frame::none()
                    .fill(SIDEBAR)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .inner_margin(Margin::symmetric(12.0, 5.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let active = self.state.active_file.lock().ok().and_then(|a| a.clone());
                    let (dot_col, state_txt) = if let Some(ref f) = active {
                        (
                            ACCENT,
                            if self.lang == Lang::Ru {
                                format!("Отправляю {f}...")
                            } else {
                                format!("Sending {f}...")
                            },
                        )
                    } else if self.draft.paused {
                        (WARN, s.paused.to_string())
                    } else {
                        (
                            OK,
                            if self.lang == Lang::Ru {
                                format!("Папок: {}", self.draft.watch_folders.len())
                            } else {
                                format!("Watching {} folder(s)", self.draft.watch_folders.len())
                            },
                        )
                    };

                    let (r, _) = ui.allocate_exact_size(Vec2::splat(8.0), egui::Sense::hover());
                    ui.painter().circle_filled(r.center(), 3.5, dot_col);
                    ui.label(RichText::new(state_txt).size(11.5).color(MUTED));

                    if let Some((ref msg, ok)) = self.status_msg {
                        ui.separator();
                        ui.label(
                            RichText::new(msg)
                                .size(11.5)
                                .color(if ok { TEXT } else { ERR }),
                        );
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let sent = self.state.total_sent.load(Ordering::Relaxed);
                        let target = if self.draft.device_host.is_empty() {
                            s.no_device_set.to_string()
                        } else {
                            format!("{}:{}", self.draft.device_host, self.port_text)
                        };
                        ui.label(
                            RichText::new(format!("{target}  |  {sent} {}", s.sent_word))
                                .size(11.5)
                                .color(MUTED),
                        );
                    });
                });
            });

        // Left sidebar navigation
        egui::SidePanel::left("sidebar")
            .resizable(false)
            .exact_width(156.0)
            .frame(
                Frame::none()
                    .fill(SIDEBAR)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .inner_margin(Margin::same(10.0)),
            )
            .show(ctx, |ui| {
                ui.add_space(4.0);
                ui.label(RichText::new("ClipDrop").size(16.0).strong().color(TEXT));
                ui.label(RichText::new(format!("v{CURRENT_VERSION}")).size(11.0).color(MUTED));
                ui.add_space(16.0);

                nav_item(ui, &mut self.tab, Tab::Folders, s.nav_folders);
                nav_item(ui, &mut self.tab, Tab::Device, s.nav_device);
                nav_item(ui, &mut self.tab, Tab::Activity, s.nav_activity);
                nav_item(ui, &mut self.tab, Tab::General, s.nav_general);

                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if ui
                            .selectable_label(self.lang == Lang::En, "EN")
                            .clicked()
                        {
                            self.set_lang(Lang::En);
                        }
                        if ui
                            .selectable_label(self.lang == Lang::Ru, "RU")
                            .clicked()
                        {
                            self.set_lang(Lang::Ru);
                        }
                    });
                    ui.add_space(6.0);
                    let pause_lbl = if self.draft.paused { s.resume } else { s.pause };
                    if ui
                        .add_sized([ui.available_width(), 28.0], egui::Button::new(pause_lbl))
                        .clicked()
                    {
                        self.draft.paused = !self.draft.paused;
                        let _ = self.draft.save();
                        if let Ok(mut cfg) = self.state.config.lock() {
                            cfg.paused = self.draft.paused;
                        }
                    }
                    ui.add_space(4.0);
                    if ui
                        .add_sized(
                            [ui.available_width(), 28.0],
                            egui::Button::new(RichText::new(s.save).color(Color32::WHITE))
                                .fill(ACCENT),
                        )
                        .clicked()
                    {
                        self.save_config();
                    }
                });
            });

        egui::CentralPanel::default()
            .frame(Frame::none().fill(BG).inner_margin(Margin::same(20.0)))
            .show(ctx, |ui| match self.tab {
                Tab::Folders => self.draw_folders(ui),
                Tab::Device => self.draw_device(ui),
                Tab::Activity => self.draw_activity(ui),
                Tab::General => self.draw_general(ui),
            });
    }
}

fn nav_item(ui: &mut egui::Ui, current: &mut Tab, tab: Tab, label: &str) {
    let selected = *current == tab;
    let fill = if selected { PANEL } else { Color32::TRANSPARENT };
    let text_col = if selected { TEXT } else { MUTED };
    let btn = egui::Button::new(RichText::new(label).size(13.0).color(text_col))
        .fill(fill)
        .stroke(if selected {
            Stroke::new(1.0_f32, BORDER)
        } else {
            Stroke::NONE
        })
        .rounding(Rounding::same(5.0))
        .min_size(Vec2::new(ui.available_width(), 32.0));

    if ui.add(btn).clicked() {
        *current = tab;
    }
    ui.add_space(3.0);
}

fn primary_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).color(Color32::WHITE))
            .fill(ACCENT)
            .rounding(Rounding::same(4.0)),
    )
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
    visuals.window_fill = PANEL;
    visuals.extreme_bg_color = INPUT_BG;
    visuals.widgets.noninteractive.bg_fill = PANEL;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    visuals.widgets.inactive.bg_fill = PANEL;
    visuals.widgets.inactive.weak_bg_fill = PANEL;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    visuals.widgets.inactive.rounding = Rounding::same(4.0);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(44, 47, 54);
    visuals.widgets.hovered.rounding = Rounding::same(4.0);
    visuals.widgets.active.bg_fill = ACCENT;
    visuals.widgets.active.rounding = Rounding::same(4.0);
    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(79, 140, 255, 85);
    ctx.set_visuals(visuals);
}
