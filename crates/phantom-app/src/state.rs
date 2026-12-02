use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crossbeam_channel::{unbounded, Receiver, Sender};
use eframe::egui;
use phantom_core::auth::{get_hwid, load_license, verify_license};
use phantom_core::config::{
    default_combos, load_user_config, save_user_config, ComboPreset, UserConfig, APP_NAME,
    CAMO_PRESETS, MAX_LOG_ENTRIES, PROCESS_TARGET,
};
use phantom_core::macros::MacroEngine;
use phantom_core::winapi::{
    apply_camouflage_icon, destroy_cloned_icons, get_visible_windows, is_process_alive,
    list_processes_by_name, restore_window_icons, save_window_icons, set_window_stealth,
    set_window_title, ProcessInfo, SavedIcons,
};
use phantom_core::zoom::{LogEvent, LogLevel, ZoomEngine};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use crate::theme::{apply_theme, rgb};
use crate::tray::{hide_to_tray, load_egui_icon, TrayController};
use crate::{ui_dashboard, ui_login, ui_selector};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppScreen {
    Login,
    Selector,
    Dashboard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DashboardTab {
    MacrosZoom,
    Camouflage,
    Logs,
}

#[derive(Debug, Clone)]
pub struct UiLogEntry {
    pub line: String,
    pub level: LogLevel,
}

#[derive(Debug, Clone)]
pub struct CamoOption {
    pub label: String,
    pub clean_title: String,
    pub source_hwnd: Option<isize>,
}

pub struct PhantomApp {
    pub screen: AppScreen,
    pub tab: DashboardTab,

    // Auth
    pub hwid: String,
    pub license_input: String,
    pub login_error: String,
    pub copied_hwid_until: Option<Instant>,

    // Selector de procesos
    pub processes: Arc<Mutex<Vec<ProcessInfo>>>,
    pub scanner_active: Arc<AtomicBool>,
    pub selected_pid: Option<u32>,

    // Motores
    pub zoom_eng: Option<ZoomEngine>,
    pub macro_eng: Option<MacroEngine>,
    log_tx: Sender<LogEvent>,
    log_rx: Receiver<LogEvent>,
    pub logs: VecDeque<UiLogEntry>,
    pub disk_log_enabled: bool,

    // Estado UI: Zoom
    pub zoom_val: f32,
    pub zoom_locked: bool,

    // Estado UI: Spammer
    pub spam_keys: Vec<(&'static str, bool)>,
    pub spam_delay: f32,
    pub spam_hotkey: String,

    // Estado UI: Combo
    pub combos: Vec<ComboPreset>,
    pub selected_combo_idx: usize,
    pub combo_cancel_key: String,
    pub combo_armed: bool,

    // Feedback visual temporal
    pub save_feedback: Option<(String, Instant)>,

    // Estado UI: Stealth & Camuflaje
    pub stealth_active: bool,
    pub camo_active: bool,
    pub camo_options: Vec<CamoOption>,
    pub selected_camo_idx: usize,
    pub camo_custom_title: String,
    pub saved_icons: Option<SavedIcons>,
    pub cloned_icons: Option<SavedIcons>,
    pub current_title: String,

    // Ventana / Tray
    pub hwnd: Arc<AtomicIsize>,
    pub is_hidden: Arc<AtomicBool>,
    pub should_exit: Arc<AtomicBool>,
    tray: Option<TrayController>,
    last_tooltip: String,
    stealth_initialized: bool,
}

impl PhantomApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        apply_theme(&cc.egui_ctx);

        let hwid = get_hwid();
        let initial_screen = match load_license() {
            Some(saved) if verify_license(&hwid, &saved) => AppScreen::Selector,
            _ => AppScreen::Login,
        };

        let user_cfg = load_user_config();
        let (log_tx, log_rx) = unbounded();
        let processes = Arc::new(Mutex::new(Vec::new()));
        let scanner_active = Arc::new(AtomicBool::new(initial_screen == AppScreen::Selector));
        let is_hidden = Arc::new(AtomicBool::new(false));

        // Escáner de procesos en segundo plano (solo activo en la vista Selector y cuando no está oculto)
        {
            let procs_ref = Arc::clone(&processes);
            let active_ref = Arc::clone(&scanner_active);
            let hidden_ref = Arc::clone(&is_hidden);
            let ctx = cc.egui_ctx.clone();
            thread::spawn(move || loop {
                if active_ref.load(Ordering::Acquire) && !hidden_ref.load(Ordering::Acquire) {
                    let found = list_processes_by_name(PROCESS_TARGET);
                    let mut guard = procs_ref.lock().unwrap();
                    if *guard != found {
                        *guard = found;
                        ctx.request_repaint();
                    }
                }
                thread::sleep(Duration::from_secs(2));
            });
        }

        let hwnd = Arc::new(AtomicIsize::new(0));
        let should_exit = Arc::new(AtomicBool::new(false));
        let tray = TrayController::init(
            Arc::clone(&hwnd),
            Arc::clone(&is_hidden),
            Arc::clone(&should_exit),
            cc.egui_ctx.clone(),
        );

        let combo_cancel_key = user_cfg
            .combos
            .get(user_cfg.selected_combo_idx)
            .map(|c| c.cancel_key.clone())
            .unwrap_or_default();

        let spam_keys: Vec<(&'static str, bool)> = ["Q", "W", "E", "R", "SPACE"]
            .iter()
            .map(|&k| (k, user_cfg.spam_keys.iter().any(|sk| sk.eq_ignore_ascii_case(k))))
            .collect();

        let mut app = Self {
            screen: initial_screen,
            tab: DashboardTab::MacrosZoom,
            hwid,
            license_input: String::new(),
            login_error: String::new(),
            copied_hwid_until: None,
            processes,
            scanner_active,
            selected_pid: None,
            zoom_eng: None,
            macro_eng: None,
            log_tx,
            log_rx,
            logs: VecDeque::with_capacity(MAX_LOG_ENTRIES),
            disk_log_enabled: false,
            zoom_val: user_cfg.zoom_val,
            zoom_locked: false,
            spam_keys,
            spam_delay: user_cfg.spam_delay,
            spam_hotkey: user_cfg.spam_hotkey,
            combos: user_cfg.combos,
            selected_combo_idx: user_cfg.selected_combo_idx,
            combo_cancel_key,
            combo_armed: false,
            save_feedback: None,
            stealth_active: false,
            camo_active: false,
            camo_options: Vec::new(),
            selected_camo_idx: 0,
            camo_custom_title: String::new(),
            saved_icons: None,
            cloned_icons: None,
            current_title: APP_NAME.to_string(),
            hwnd,
            is_hidden,
            should_exit,
            tray,
            last_tooltip: "Phantom OS".into(),
            stealth_initialized: false,
        };
        app.refresh_camo_options();
        app
    }

    pub fn add_log(&mut self, msg: impl Into<String>, level: LogLevel) {
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() % 86_400)
            .unwrap_or(0);
        let h = secs / 3600;
        let m = (secs % 3600) / 60;
        let s = secs % 60;
        let line = format!("[{h:02}:{m:02}:{s:02}] {}", msg.into());
        if self.logs.len() >= MAX_LOG_ENTRIES {
            self.logs.pop_front();
        }
        self.logs.push_back(UiLogEntry { line, level });
    }

    pub fn persist_config(&self) {
        let active_keys: Vec<String> = self
            .spam_keys
            .iter()
            .filter(|(_, on)| *on)
            .map(|(k, _)| (*k).to_string())
            .collect();
        let cfg = UserConfig {
            zoom_val: self.zoom_val,
            spam_keys: active_keys,
            spam_delay: self.spam_delay,
            spam_hotkey: self.spam_hotkey.trim().to_uppercase(),
            selected_combo_idx: self.selected_combo_idx,
            combos: self.combos.clone(),
        };
        let _ = save_user_config(&cfg);
    }

    pub fn reset_combos_to_default(&mut self) {
        self.combos = default_combos();
        self.selected_combo_idx = 0;
        self.combo_cancel_key = self
            .combos
            .first()
            .map(|c| c.cancel_key.clone())
            .unwrap_or_default();
        if let Some(preset) = self.combos.first() {
            if let Some(m) = &self.macro_eng {
                m.update_combo(preset.steps.clone(), &self.combo_cancel_key);
            }
        }
        self.persist_config();
        self.add_log("Combos restaurados a los valores por defecto.", LogLevel::Info);
    }

    fn drain_engine_logs(&mut self) {
        while let Ok(ev) = self.log_rx.try_recv() {
            self.add_log(ev.message, ev.level);
        }
    }

    fn update_tray_tooltip(&mut self) {
        let next = if self.camo_active {
            self.current_title.clone()
        } else if self.screen == AppScreen::Dashboard {
            let potas = if self.macro_eng.as_ref().is_some_and(|m| m.is_spammer_active()) {
                "ON"
            } else {
                "OFF"
            };
            let combo = if self.combo_armed { "ON" } else { "OFF" };
            let lock = if self.zoom_locked { "ON" } else { "OFF" };
            format!("Phantom OS | ZoomLock: {lock} | Potas: {potas} | Combo: {combo}")
        } else {
            "Phantom OS".to_string()
        };

        if next != self.last_tooltip {
            self.last_tooltip = next.clone();
            if let Some(t) = &self.tray {
                t.set_tooltip(&next);
            }
        }
    }

    pub fn enter_selector(&mut self) {
        self.persist_config();
        if let Some(mut z) = self.zoom_eng.take() {
            z.stop_keep();
        }
        if let Some(mut m) = self.macro_eng.take() {
            m.cleanup();
        }
        self.selected_pid = None;
        self.zoom_locked = false;
        self.combo_armed = false;
        self.logs.clear();
        self.scanner_active.store(true, Ordering::Release);
        self.screen = AppScreen::Selector;
        self.update_tray_tooltip();
    }

    pub fn inject_process(&mut self, pid: u32) {
        if !is_process_alive(pid) {
            self.add_log(format!("El proceso PID {pid} ya no esta disponible."), LogLevel::Danger);
            return;
        }

        self.scanner_active.store(false, Ordering::Release);
        self.selected_pid = Some(pid);
        self.add_log(format!("Enganchando a PID {pid}..."), LogLevel::Info);

        let zoom_eng = ZoomEngine::new(pid, Some(self.log_tx.clone()));
        zoom_eng.set_disk_log(self.disk_log_enabled);

        let macro_eng = MacroEngine::new(pid, Some(self.log_tx.clone()));

        // Aplicar configuración persistida de Auto-Potas y Combo al motor recién creado
        let active_keys: Vec<String> = self
            .spam_keys
            .iter()
            .filter(|(_, on)| *on)
            .map(|(k, _)| k.to_lowercase())
            .collect();
        let _ = macro_eng.update_spammer(active_keys, self.spam_delay, &self.spam_hotkey);

        if let Some(preset) = self.combos.get(self.selected_combo_idx) {
            self.combo_cancel_key = preset.cancel_key.clone();
            macro_eng.update_combo(preset.steps.clone(), &self.combo_cancel_key);
        }

        self.zoom_eng = Some(zoom_eng);
        self.macro_eng = Some(macro_eng);
        self.tab = DashboardTab::MacrosZoom;
        self.screen = AppScreen::Dashboard;
        self.update_tray_tooltip();
    }

    pub fn toggle_stealth(&mut self) {
        let hwnd = self.hwnd.load(Ordering::Acquire);
        let next = !self.stealth_active;
        if set_window_stealth(hwnd, next) {
            self.stealth_active = next;
            if next {
                self.add_log("Modo Stealth ACTIVADO. Invisible para capturas.", LogLevel::Success);
            } else {
                self.add_log("Modo Stealth DESACTIVADO. La ventana es visible.", LogLevel::Warning);
            }
        } else {
            self.add_log("Error al cambiar Modo Stealth en esta sesion.", LogLevel::Danger);
        }
    }

    pub fn refresh_camo_options(&mut self) {
        let mut opts: Vec<CamoOption> = CAMO_PRESETS
            .iter()
            .map(|&name| CamoOption {
                label: name.to_string(),
                clean_title: name.to_string(),
                source_hwnd: None,
            })
            .collect();

        for (title, w_hwnd) in get_visible_windows() {
            if title == APP_NAME || title == self.current_title {
                continue;
            }
            if let Some(existing) = opts.iter_mut().find(|o| o.clean_title == title) {
                existing.source_hwnd = Some(w_hwnd);
            } else {
                opts.push(CamoOption {
                    label: format!("[LIVE] {title}"),
                    clean_title: title,
                    source_hwnd: Some(w_hwnd),
                });
            }
        }

        self.camo_options = opts;
        if self.selected_camo_idx >= self.camo_options.len() {
            self.selected_camo_idx = 0;
        }
    }

    pub fn apply_camouflage(&mut self, ctx: &egui::Context) {
        let Some(opt) = self.camo_options.get(self.selected_camo_idx).cloned() else {
            return;
        };
        let our_hwnd = self.hwnd.load(Ordering::Acquire);
        if our_hwnd == 0 {
            return;
        }
        if self.saved_icons.is_none() {
            self.saved_icons = Some(save_window_icons(our_hwnd));
        }
        if let Some(old_cloned) = self.cloned_icons.take() {
            destroy_cloned_icons(old_cloned);
        }

        let custom = self.camo_custom_title.trim();
        let final_title = if custom.is_empty() {
            opt.clean_title.clone()
        } else {
            custom.to_string()
        };

        let _ = set_window_title(our_hwnd, &final_title);
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(final_title.clone()));
        self.current_title = final_title.clone();

        let matched_hwnd = opt.source_hwnd.or_else(|| {
            let needle = opt.clean_title.to_ascii_lowercase();
            get_visible_windows()
                .into_iter()
                .find(|(title, _)| {
                    let t = title.to_ascii_lowercase();
                    t == needle || t.contains(&needle)
                })
                .map(|(_, h)| h)
        });

        let res = apply_camouflage_icon(matched_hwnd, &opt.clean_title, our_hwnd);
        self.cloned_icons = res.cloned_icons;

        if let Some((ref rgba, w, h)) = res.tray_rgba {
            ctx.send_viewport_cmd(egui::ViewportCommand::Icon(Some(Arc::new(
                egui::IconData {
                    rgba: rgba.clone(),
                    width: w,
                    height: h,
                },
            ))));
        }
        if let Some(tray) = &self.tray {
            tray.set_camouflage(&final_title, res.tray_rgba.clone());
            self.last_tooltip = final_title.clone();
        }

        self.camo_active = true;
        if res.icon_cloned {
            self.add_log(
                format!(
                    "Camuflaje completo ({}): titulo + icono + tray -> \"{}\"",
                    res.source_kind, final_title
                ),
                LogLevel::Success,
            );
        } else {
            self.add_log(
                format!(
                    "Camuflaje parcial: titulo + tray -> \"{}\" (sin icono ejecutable local)",
                    final_title
                ),
                LogLevel::Warning,
            );
        }
    }

    pub fn restore_identity(&mut self, ctx: &egui::Context) {
        let our_hwnd = self.hwnd.load(Ordering::Acquire);
        if our_hwnd != 0 {
            let _ = set_window_title(our_hwnd, APP_NAME);
            if let Some(saved) = self.saved_icons {
                restore_window_icons(our_hwnd, saved);
            }
        }
        if let Some(old_cloned) = self.cloned_icons.take() {
            destroy_cloned_icons(old_cloned);
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Icon(load_egui_icon().map(Arc::new)));
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(APP_NAME.to_string()));
        if let Some(tray) = &self.tray {
            tray.restore_identity();
            self.last_tooltip = "Phantom OS".into();
        }
        self.current_title = APP_NAME.to_string();
        self.camo_active = false;
        self.add_log("Identidad restaurada: Phantom OS", LogLevel::Info);
    }

    fn shutdown_cleanup(&mut self) {
        self.persist_config();
        if self.camo_active {
            let our_hwnd = self.hwnd.load(Ordering::Acquire);
            if our_hwnd != 0 {
                let _ = set_window_title(our_hwnd, APP_NAME);
                if let Some(saved) = self.saved_icons {
                    restore_window_icons(our_hwnd, saved);
                }
            }
        }
        if let Some(old_cloned) = self.cloned_icons.take() {
            destroy_cloned_icons(old_cloned);
        }
        if let Some(mut m) = self.macro_eng.take() {
            m.cleanup();
        }
        if let Some(mut z) = self.zoom_eng.take() {
            z.stop_keep();
        }
    }
}

impl eframe::App for PhantomApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if self.hwnd.load(Ordering::Acquire) == 0 {
            if let Ok(wh) = frame.window_handle() {
                if let RawWindowHandle::Win32(win32) = wh.as_raw() {
                    let h = win32.hwnd.get() as isize;
                    self.hwnd.store(h, Ordering::Release);
                    if !self.stealth_initialized {
                        self.stealth_initialized = true;
                        self.stealth_active = set_window_stealth(h, true);
                    }
                }
            }
        }

        let close_req = ctx.input(|i| i.viewport().close_requested());

        if self.should_exit.load(Ordering::Acquire) {
            self.shutdown_cleanup();
            if !close_req {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            return;
        }

        if close_req {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            hide_to_tray(self.hwnd.load(Ordering::Acquire), &self.is_hidden);
        }
        if ctx.input(|i| i.viewport().minimized) == Some(true)
            && !self.is_hidden.load(Ordering::Acquire)
        {
            hide_to_tray(self.hwnd.load(Ordering::Acquire), &self.is_hidden);
        }

        self.drain_engine_logs();
        if let Some(m) = &self.macro_eng {
            let actual_combo = m.is_combo_active();
            if self.combo_armed && !actual_combo {
                self.combo_armed = false;
                self.add_log("Autocombo APAGADO (por cancel key)", LogLevel::Warning);
            }
        }
        if self.zoom_locked {
            if let Some(z) = &mut self.zoom_eng {
                if !z.is_keeping() {
                    if self.selected_pid.is_some_and(is_process_alive) {
                        z.start_keep(self.zoom_val);
                    } else {
                        self.zoom_locked = false;
                    }
                }
            }
        }

        self.update_tray_tooltip();

        // 0% CPU de UI mientras está oculto en la bandeja del sistema
        if self.screen == AppScreen::Dashboard && !self.is_hidden.load(Ordering::Acquire) {
            ctx.request_repaint_after(Duration::from_millis(250));
        }

        let panel_frame = egui::Frame::none().fill(rgb(phantom_core::config::colors::BG_DARKEST));
        egui::CentralPanel::default().frame(panel_frame).show(ctx, |ui| {
            match self.screen {
                AppScreen::Login => ui_login::render(self, ui),
                AppScreen::Selector => ui_selector::render(self, ui),
                AppScreen::Dashboard => ui_dashboard::render(self, ui, ctx),
            }
        });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.shutdown_cleanup();
    }
}
