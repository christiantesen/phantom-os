use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, Key, RichText, Rounding, Stroke, Vec2};
use phantom_core::auth::{save_license, verify_license};
use phantom_core::config::colors;

use crate::state::{AppScreen, PhantomApp};
use crate::theme::{card_frame, rgb, status_pill};

fn try_activate(app: &mut PhantomApp) {
    let key = app.license_input.trim().to_string();
    if verify_license(&app.hwid, &key) {
        let _ = save_license(&key);
        app.login_error.clear();
        app.scanner_active.store(true, std::sync::atomic::Ordering::Release);
        app.screen = AppScreen::Selector;
    } else {
        app.login_error = "Llave invalida o no corresponde a este HWID.".to_string();
    }
}

pub fn render(app: &mut PhantomApp, ui: &mut egui::Ui) {
    let avail = ui.available_size();
    let card_w = 480.0_f32.min(avail.x - 40.0);

    ui.vertical_centered(|ui| {
        ui.add_space((avail.y - 400.0).max(20.0) * 0.5);

        ui.label(
            RichText::new("PHANTOM OS")
                .size(36.0)
                .strong()
                .color(rgb(colors::ACCENT)),
        );
        ui.add_space(6.0);
        status_pill(
            ui,
            "SISTEMA BLOQUEADO - LICENCIA REQUERIDA",
            rgb(colors::DANGER),
            Color32::WHITE,
        );
        ui.add_space(20.0);

        card_frame().show(ui, |ui| {
            ui.set_width(card_w);
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new("Tu Hardware ID (envialo al administrador):")
                        .size(12.0)
                        .color(rgb(colors::TEXT_SEC)),
                );
                ui.add_space(10.0);

                egui::Frame::none()
                    .fill(rgb(colors::BG_DARKEST))
                    .stroke(Stroke::new(1.0_f32, rgb(colors::BORDER)))
                    .rounding(Rounding::same(8.0))
                    .inner_margin(egui::Margin::symmetric(14.0, 8.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let mut hwid_ro = app.hwid.as_str();
                            ui.add(
                                egui::TextEdit::singleline(&mut hwid_ro)
                                    .font(egui::TextStyle::Monospace)
                                    .desired_width(185.0)
                                    .frame(false),
                            );
                            let just_copied = app
                                .copied_hwid_until
                                .is_some_and(|t| Instant::now() < t);
                            let copy_lbl = if just_copied { "Copiado!" } else { "Copiar" };
                            let copy_fill = if just_copied {
                                rgb(colors::SUCCESS)
                            } else {
                                rgb(colors::BG_ELEVATED)
                            };
                            let copy_fg = if just_copied { Color32::BLACK } else { Color32::WHITE };
                            let btn = egui::Button::new(RichText::new(copy_lbl).strong().color(copy_fg))
                                .fill(copy_fill);
                            if ui.add(btn).clicked() {
                                ui.ctx().copy_text(app.hwid.clone());
                                app.copied_hwid_until = Some(Instant::now() + Duration::from_secs(2));
                            }
                        });
                    });

                ui.add_space(18.0);
                ui.label(
                    RichText::new("Ingresa tu llave de activacion:")
                        .size(12.0)
                        .color(rgb(colors::TEXT_SEC)),
                );
                ui.add_space(6.0);

                let edit = egui::TextEdit::singleline(&mut app.license_input)
                    .hint_text("XXXX-XXXX-XXXX-XXXX")
                    .font(egui::TextStyle::Monospace)
                    .desired_width(card_w - 40.0);
                let resp = ui.add(edit);

                if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    try_activate(app);
                }

                if !app.login_error.is_empty() {
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(&app.login_error)
                            .size(12.0)
                            .color(rgb(colors::DANGER)),
                    );
                }

                ui.add_space(16.0);
                let btn = egui::Button::new(
                    RichText::new("ACTIVAR Y ENTRAR")
                        .size(14.0)
                        .strong()
                        .color(Color32::BLACK),
                )
                .fill(rgb(colors::SUCCESS))
                .min_size(Vec2::new(220.0, 40.0));

                if ui.add(btn).clicked() {
                    try_activate(app);
                }
            });
        });
    });
}
