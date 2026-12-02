use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::Arc;
use std::thread;

use eframe::egui;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{
    Icon as TrayIconImg, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    SetForegroundWindow, ShowWindow, SW_HIDE, SW_RESTORE, SW_SHOW,
};

pub const ICON_ICO_BYTES: &[u8] = include_bytes!("../../../assets/icon.ico");

pub fn load_egui_icon() -> Option<egui::IconData> {
    let img = image::load_from_memory(ICON_ICO_BYTES).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn load_tray_icon_image() -> Option<TrayIconImg> {
    let img = image::load_from_memory(ICON_ICO_BYTES).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    TrayIconImg::from_rgba(img.into_raw(), width, height).ok()
}

pub fn hide_to_tray(hwnd: isize, is_hidden: &AtomicBool) {
    if hwnd != 0 {
        is_hidden.store(true, Ordering::Release);
        unsafe {
            let _ = ShowWindow(HWND(hwnd as *mut c_void), SW_HIDE);
        }
    }
}

pub fn restore_from_tray(hwnd: isize, is_hidden: &AtomicBool, ctx: &egui::Context) {
    is_hidden.store(false, Ordering::Release);
    if hwnd != 0 {
        unsafe {
            let h = HWND(hwnd as *mut c_void);
            let _ = ShowWindow(h, SW_SHOW);
            let _ = ShowWindow(h, SW_RESTORE);
            let _ = SetForegroundWindow(h);
        }
    }
    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
    ctx.request_repaint();
}

pub struct TrayController {
    tray: TrayIcon,
    show_item: MenuItem,
}

impl TrayController {
    pub fn init(
        hwnd_ref: Arc<AtomicIsize>,
        is_hidden: Arc<AtomicBool>,
        should_exit: Arc<AtomicBool>,
        ctx: egui::Context,
    ) -> Option<Self> {
        let icon = load_tray_icon_image()?;
        let menu = Menu::new();
        let show_item = MenuItem::new("Mostrar Phantom OS", true, None);
        let quit_item = MenuItem::new("Salir", true, None);
        let show_id = show_item.id().clone();
        let quit_id = quit_item.id().clone();

        let _ = menu.append(&show_item);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&quit_item);

        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("Phantom OS")
            .with_icon(icon)
            .build()
            .ok()?;

        // Hilo para eventos del menú contextual (funciona incluso con la ventana oculta)
        let hwnd_menu = Arc::clone(&hwnd_ref);
        let hidden_menu = Arc::clone(&is_hidden);
        let exit_menu = Arc::clone(&should_exit);
        let ctx_menu = ctx.clone();
        thread::spawn(move || {
            let rx = MenuEvent::receiver();
            while let Ok(ev) = rx.recv() {
                if ev.id == show_id {
                    restore_from_tray(hwnd_menu.load(Ordering::Acquire), &hidden_menu, &ctx_menu);
                } else if ev.id == quit_id {
                    exit_menu.store(true, Ordering::Release);
                    restore_from_tray(hwnd_menu.load(Ordering::Acquire), &hidden_menu, &ctx_menu);
                    ctx_menu.send_viewport_cmd(egui::ViewportCommand::Close);
                    break;
                }
            }
        });

        // Hilo para doble clic / clic izquierdo sobre el ícono en la bandeja
        let hwnd_click = Arc::clone(&hwnd_ref);
        let hidden_click = Arc::clone(&is_hidden);
        let ctx_click = ctx;
        thread::spawn(move || {
            let rx = TrayIconEvent::receiver();
            while let Ok(ev) = rx.recv() {
                let should_restore = matches!(
                    ev,
                    TrayIconEvent::DoubleClick {
                        button: MouseButton::Left,
                        ..
                    } | TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    }
                );
                if should_restore {
                    restore_from_tray(hwnd_click.load(Ordering::Acquire), &hidden_click, &ctx_click);
                }
            }
        });

        Some(Self { tray, show_item })
    }

    pub fn set_tooltip(&self, tooltip: &str) {
        let _ = self.tray.set_tooltip(Some(tooltip));
    }

    pub fn set_camouflage(&self, disguised_title: &str, rgba_icon: Option<(Vec<u8>, u32, u32)>) {
        let _ = self.tray.set_tooltip(Some(disguised_title));
        self.show_item.set_text(format!("Mostrar {disguised_title}"));
        if let Some((rgba, w, h)) = rgba_icon {
            if let Ok(icon) = tray_icon::Icon::from_rgba(rgba, w, h) {
                let _ = self.tray.set_icon(Some(icon));
            }
        }
    }

    pub fn restore_identity(&self) {
        self.show_item.set_text("Mostrar Phantom OS");
        let _ = self.tray.set_tooltip(Some("Phantom OS"));
        if let Some(icon) = load_tray_icon_image() {
            let _ = self.tray.set_icon(Some(icon));
        }
    }
}
