use eframe::egui::{self, Color32, RichText, Rounding, Stroke, Vec2};
use phantom_core::config::{colors, APP_NAME, PROCESS_TARGET};

use crate::state::PhantomApp;
use crate::theme::{card_frame, rgb, status_pill};

fn format_process_label(title: &str, pid: u32) -> String {
    let lower = title.to_lowercase();
    let mut display = title.to_string();
    for tag in ["nick", "pj", "character", "name"] {
        if let Some(idx) = lower.find(tag) {
            let rest = &title[idx + tag.len()..];
            let trimmed = rest.trim_start_matches(|c: char| c == ' ' || c == ':' || c == '-');
            let nick: String = trimmed
                .trim_start_matches('[')
                .chars()
                .take_while(|&c| c != ']' && c != ' ')
                .collect();
            if !nick.is_empty() {
                display = format!("[{}] {title}", nick.to_uppercase());
                break;
            }
        }
    }

    if display.chars().count() > 48 {
        let short: String = display.chars().take(45).collect();
        display = format!("{short}...");
    }

    format!("{display}   (PID: {pid})")
}

pub fn render(app: &mut PhantomApp, ui: &mut egui::Ui) {
    let avail = ui.available_size();
    let box_w = 720.0_f32.min(avail.x - 40.0);

    ui.vertical_centered(|ui| {
        ui.add_space(32.0);
        ui.label(
            RichText::new(APP_NAME.to_uppercase())
                .size(32.0)
                .strong()
                .color(rgb(colors::ACCENT)),
        );
        ui.add_space(4.0);
        ui.label(
            RichText::new("Selecciona un cliente de MU Online para inyectar")
                .size(14.0)
                .color(rgb(colors::TEXT_SEC)),
        );
        ui.add_space(20.0);

        let procs = app.processes.lock().unwrap().clone();
        let mut clicked_pid: Option<u32> = None;

        card_frame().show(ui, |ui| {
            ui.set_width(box_w);

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("CLIENTES DETECTADOS")
                        .size(12.0)
                        .strong()
                        .color(rgb(colors::TEXT_SEC)),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let count_lbl = format!("{} activo(s)", procs.len());
                    let pill_col = if procs.is_empty() {
                        rgb(colors::BG_ELEVATED)
                    } else {
                        rgb(colors::SUCCESS)
                    };
                    let pill_fg = if procs.is_empty() {
                        rgb(colors::TEXT_SEC)
                    } else {
                        Color32::BLACK
                    };
                    status_pill(ui, &count_lbl, pill_col, pill_fg);
                });
            });

            ui.add_space(10.0);

            egui::ScrollArea::vertical().max_height(340.0).show(ui, |ui| {
                ui.set_min_height(300.0);
                if procs.is_empty() {
                    ui.vertical_centered(|ui| {
                        ui.add_space(105.0);
                        ui.label(
                            RichText::new(format!("Esperando cliente {PROCESS_TARGET}..."))
                                .size(15.0)
                                .strong()
                                .color(rgb(colors::WARNING)),
                        );
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new("Abre tu juego e ingresa al mapa con tu personaje.")
                                .size(12.0)
                                .color(rgb(colors::TEXT_MUTED)),
                        );
                    });
                } else {
                    for p in &procs {
                        egui::Frame::none()
                            .fill(rgb(colors::BG_ELEVATED))
                            .stroke(Stroke::new(1.0_f32, rgb(colors::BORDER)))
                            .rounding(Rounding::same(8.0))
                            .inner_margin(egui::Margin::symmetric(14.0, 10.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    status_pill(ui, "ONLINE", rgb(colors::SUCCESS), Color32::BLACK);
                                    ui.add_space(8.0);
                                    ui.label(
                                        RichText::new(format_process_label(&p.title, p.pid))
                                            .size(14.0)
                                            .strong()
                                            .color(rgb(colors::TEXT)),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            let btn = egui::Button::new(
                                                RichText::new("INYECTAR")
                                                    .size(12.0)
                                                    .strong()
                                                    .color(Color32::BLACK),
                                            )
                                            .fill(rgb(colors::SUCCESS))
                                            .min_size(Vec2::new(115.0, 32.0));
                                            if ui.add(btn).clicked() {
                                                clicked_pid = Some(p.pid);
                                            }
                                        },
                                    );
                                });
                            });
                        ui.add_space(8.0);
                    }
                }
            });
        });

        if let Some(pid) = clicked_pid {
            app.inject_process(pid);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_process_label_with_nick_tag() {
        let lbl = format_process_label("MU Online - Nick: [DarkKnight] Server 1", 4321);
        assert!(lbl.starts_with("[DARKKNIGHT]"));
        assert!(lbl.contains("(PID: 4321)"));
    }

    #[test]
    fn truncates_long_process_titles() {
        let long_title = "A".repeat(80);
        let lbl = format_process_label(&long_title, 99);
        assert!(lbl.contains("...   (PID: 99)"));
    }
}
