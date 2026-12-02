use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, RichText, Rounding, Stroke, Vec2};
use phantom_core::config::{colors, ZOOM_DEFAULT, ZOOM_MAX, ZOOM_MIN};
use phantom_core::zoom::LogLevel;

use crate::state::{DashboardTab, PhantomApp};
use crate::theme::{card_frame, rgb, status_pill};

pub fn render(app: &mut PhantomApp, ui: &mut egui::Ui, ctx: &egui::Context) {
    let mut go_back = false;
    let mut toggle_stealth = false;

    let potas_live = app.macro_eng.as_ref().is_some_and(|m| m.is_spammer_active());

    // --- HEADER ---
    egui::Frame::none()
        .fill(rgb(colors::BG_CARD))
        .stroke(Stroke::new(1.0_f32, rgb(colors::BORDER)))
        .inner_margin(egui::Margin::symmetric(16.0, 12.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let back_btn = egui::Button::new(
                    RichText::new("< VOLVER").size(12.0).color(rgb(colors::TEXT_SEC)),
                )
                .fill(Color32::TRANSPARENT);
                if ui.add(back_btn).clicked() {
                    go_back = true;
                }

                ui.add_space(10.0);
                let pid_text = app
                    .selected_pid
                    .map(|p| format!("PID {p}"))
                    .unwrap_or_else(|| "PID -".into());
                status_pill(ui, &pid_text, rgb(colors::BG_ELEVATED), rgb(colors::ACCENT));

                status_pill(
                    ui,
                    if potas_live { "POTAS: ON" } else { "POTAS: OFF" },
                    if potas_live { rgb(colors::SUCCESS) } else { rgb(colors::BG_ELEVATED) },
                    if potas_live { Color32::BLACK } else { rgb(colors::TEXT_MUTED) },
                );

                status_pill(
                    ui,
                    if app.combo_armed { "COMBO: ON" } else { "COMBO: OFF" },
                    if app.combo_armed { rgb(colors::WARNING) } else { rgb(colors::BG_ELEVATED) },
                    if app.combo_armed { Color32::BLACK } else { rgb(colors::TEXT_MUTED) },
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let stealth_fill = if app.stealth_active {
                        rgb(colors::SUCCESS)
                    } else {
                        rgb(colors::BG_ELEVATED)
                    };
                    let stealth_txt_col = if app.stealth_active {
                        Color32::BLACK
                    } else {
                        rgb(colors::TEXT)
                    };
                    let stealth_lbl = if app.stealth_active {
                        "STEALTH: ON"
                    } else {
                        "STEALTH: OFF"
                    };
                    let btn = egui::Button::new(
                        RichText::new(stealth_lbl)
                            .size(12.0)
                            .strong()
                            .color(stealth_txt_col),
                    )
                    .fill(stealth_fill)
                    .min_size(Vec2::new(124.0, 28.0));
                    if ui.add(btn).clicked() {
                        toggle_stealth = true;
                    }
                });
            });
        });

    if go_back {
        app.enter_selector();
        return;
    }
    if toggle_stealth {
        app.toggle_stealth();
    }

    // --- TABS + FEEDBACK ---
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        ui.add_space(20.0);
        for (tab_id, label) in [
            (DashboardTab::MacrosZoom, "MACROS & ZOOM"),
            (DashboardTab::Camouflage, "CAMUFLAJE"),
            (DashboardTab::Logs, "LOGS & DEBUG"),
        ] {
            let selected = app.tab == tab_id;
            let fill = if selected {
                rgb(colors::ACCENT)
            } else {
                rgb(colors::BG_CARD)
            };
            let btn = egui::Button::new(
                RichText::new(label)
                    .size(13.0)
                    .strong()
                    .color(Color32::WHITE),
            )
            .fill(fill)
            .min_size(Vec2::new(156.0, 32.0));
            if ui.add(btn).clicked() {
                app.tab = tab_id;
            }
            ui.add_space(6.0);
        }

        if let Some((msg, until)) = &app.save_feedback {
            if Instant::now() < *until {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(24.0);
                    status_pill(ui, msg, rgb(colors::SUCCESS), Color32::BLACK);
                });
            }
        }
    });

    ui.add_space(6.0);

    egui::Frame::none()
        .fill(rgb(colors::BG_DARK))
        .stroke(Stroke::new(1.0_f32, rgb(colors::BORDER)))
        .rounding(Rounding::same(10.0))
        .outer_margin(egui::Margin::symmetric(20.0, 6.0))
        .inner_margin(egui::Margin::same(14.0))
        .show(ui, |ui| match app.tab {
            DashboardTab::MacrosZoom => render_tab_main(app, ui),
            DashboardTab::Camouflage => render_tab_camo(app, ui, ctx),
            DashboardTab::Logs => render_tab_logs(app, ui),
        });
}

fn render_tab_main(app: &mut PhantomApp, ui: &mut egui::Ui) {
    let addr_count = app.zoom_eng.as_ref().map_or(0, |z| z.addr_count());
    let potas_live = app.macro_eng.as_ref().is_some_and(|m| m.is_spammer_active());

    egui::ScrollArea::vertical().show(ui, |ui| {
        // ================= ZOOM =================
        card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("CONTROL DE CAMARA (Zoom)")
                        .size(14.0)
                        .strong()
                        .color(rgb(colors::ACCENT)),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    status_pill(
                        ui,
                        if app.zoom_locked { "LOCK ACTIVO" } else { "LOCK OFF" },
                        if app.zoom_locked { rgb(colors::SUCCESS) } else { rgb(colors::BG_ELEVATED) },
                        if app.zoom_locked { Color32::BLACK } else { rgb(colors::TEXT_SEC) },
                    );
                    status_pill(
                        ui,
                        &format!("Dirs: {addr_count}"),
                        rgb(colors::BG_ELEVATED),
                        if addr_count > 0 { rgb(colors::INFO) } else { rgb(colors::TEXT_MUTED) },
                    );
                });
            });

            ui.add_space(10.0);
            ui.vertical_centered(|ui| {
                egui::Frame::none()
                    .fill(rgb(colors::BG_DARKEST))
                    .stroke(Stroke::new(1.0_f32, rgb(colors::BORDER)))
                    .rounding(Rounding::same(8.0))
                    .inner_margin(egui::Margin::symmetric(32.0, 8.0))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(format!("{:.2}", app.zoom_val))
                                .size(30.0)
                                .strong()
                                .monospace()
                                .color(rgb(colors::SUCCESS)),
                        );
                    });

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.add_space(16.0);
                    ui.label(RichText::new(format!("{ZOOM_MIN:.1}")).color(rgb(colors::TEXT_SEC)));
                    let slider = egui::Slider::new(&mut app.zoom_val, ZOOM_MIN..=ZOOM_MAX)
                        .show_value(false);
                    let resp = ui.add_sized(
                        Vec2::new((ui.available_width() - 56.0).max(160.0), 22.0),
                        slider,
                    );
                    if resp.changed() {
                        if let Some(z) = &mut app.zoom_eng {
                            if z.addr_count() > 0 {
                                z.set_keep_value(app.zoom_val);
                                z.write(app.zoom_val);
                            }
                        }
                    }
                    ui.label(RichText::new(format!("{ZOOM_MAX:.1}")).color(rgb(colors::TEXT_SEC)));
                });

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let center_pad = ((ui.available_width() - 480.0) * 0.5).max(0.0);
                    ui.add_space(center_pad);

                    let apply_btn = egui::Button::new(
                        RichText::new("APLICAR").strong().color(Color32::BLACK),
                    )
                    .fill(rgb(colors::SUCCESS))
                    .min_size(Vec2::new(105.0, 32.0));
                    if ui.add(apply_btn).clicked() {
                        let val = app.zoom_val;
                        let mut empty_scan_warn = false;
                        if let Some(z) = &mut app.zoom_eng {
                            if z.addr_count() == 0 && z.rescan(&[val]) == 0 {
                                empty_scan_warn = true;
                            }
                            if !empty_scan_warn {
                                let done = z.apply_zoom(val, true);
                                app.zoom_locked = true;
                                app.add_log(
                                    format!("Zoom {val:.1} aplicado y fijado ({done} direcciones)."),
                                    if done > 0 { LogLevel::Success } else { LogLevel::Warning },
                                );
                            }
                        }
                        if empty_scan_warn {
                            app.add_log(
                                "No se encontraron direcciones. (No muevas la rueda del raton antes de aplicar)",
                                LogLevel::Warning,
                            );
                        }
                        app.persist_config();
                    }

                    let lock_text = if app.zoom_locked { "DETENER LOCK" } else { "MANTENER" };
                    let lock_fill = if app.zoom_locked {
                        rgb(colors::DANGER)
                    } else {
                        rgb(colors::BG_ELEVATED)
                    };
                    let lock_btn = egui::Button::new(
                        RichText::new(lock_text).strong().color(Color32::WHITE),
                    )
                    .fill(lock_fill)
                    .min_size(Vec2::new(120.0, 32.0));
                    if ui.add(lock_btn).clicked() {
                        if app.zoom_locked {
                            if let Some(z) = &mut app.zoom_eng {
                                z.stop_keep();
                            }
                            app.zoom_locked = false;
                            app.add_log("Mantenimiento de zoom desactivado.", LogLevel::Info);
                        } else {
                            let val = app.zoom_val;
                            let mut ok = true;
                            if let Some(z) = &mut app.zoom_eng {
                                if z.addr_count() == 0 && z.rescan(&[val]) == 0 {
                                    ok = false;
                                } else {
                                    z.apply_zoom(val, true);
                                }
                            }
                            if ok {
                                app.zoom_locked = true;
                                app.add_log("Mantenimiento de zoom ACTIVADO.", LogLevel::Success);
                            } else {
                                app.add_log("No se encontraron direcciones para mantener.", LogLevel::Warning);
                            }
                        }
                    }

                    let rescan_btn = egui::Button::new(
                        RichText::new("RE-ESCANEAR").strong().color(Color32::WHITE),
                    )
                    .fill(rgb(colors::BG_ELEVATED))
                    .min_size(Vec2::new(115.0, 32.0));
                    if ui.add(rescan_btn).clicked() {
                        let val = app.zoom_val;
                        if let Some(z) = &mut app.zoom_eng {
                            z.clear_addresses();
                            let count = z.rescan(&[val]);
                            app.add_log(
                                format!("Re-escaneo completo: {count} direcciones detectadas."),
                                if count > 0 { LogLevel::Success } else { LogLevel::Warning },
                            );
                        }
                    }

                    let restore_btn = egui::Button::new(
                        RichText::new("RESTAURAR").strong().color(Color32::WHITE),
                    )
                    .fill(rgb(colors::INFO))
                    .min_size(Vec2::new(105.0, 32.0));
                    if ui.add(restore_btn).clicked() {
                        app.zoom_val = ZOOM_DEFAULT;
                        if let Some(z) = &mut app.zoom_eng {
                            if z.addr_count() > 0 {
                                z.set_keep_value(ZOOM_DEFAULT);
                                z.write(ZOOM_DEFAULT);
                            }
                        }
                        app.persist_config();
                        app.add_log(
                            format!("Zoom restaurado al valor por defecto ({ZOOM_DEFAULT})"),
                            LogLevel::Info,
                        );
                    }
                });
            });
        });

        ui.add_space(10.0);

        // ================= AUTO-POTAS =================
        card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("AUTO-POTAS (Spammer)")
                        .size(14.0)
                        .strong()
                        .color(rgb(colors::SUCCESS)),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    status_pill(
                        ui,
                        if potas_live { "ACTIVO" } else { "EN ESPERA" },
                        if potas_live { rgb(colors::SUCCESS) } else { rgb(colors::BG_ELEVATED) },
                        if potas_live { Color32::BLACK } else { rgb(colors::TEXT_SEC) },
                    );
                });
            });
            ui.add_space(10.0);

            ui.horizontal(|ui| {
                ui.label(RichText::new("Teclas:").strong().color(rgb(colors::TEXT_SEC)));
                for (name, enabled) in &mut app.spam_keys {
                    ui.checkbox(enabled, *name);
                }
            });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("Delay: {:.2}s", app.spam_delay))
                        .strong()
                        .monospace()
                        .color(rgb(colors::TEXT_SEC)),
                );
                ui.add(egui::Slider::new(&mut app.spam_delay, 0.01..=2.0).show_value(false));
                ui.add_space(14.0);
                ui.label(RichText::new("Tecla ON/OFF:").strong().color(rgb(colors::TEXT_SEC)));
                ui.add(
                    egui::TextEdit::singleline(&mut app.spam_hotkey)
                        .desired_width(68.0)
                        .font(egui::TextStyle::Monospace),
                );
            });

            ui.add_space(10.0);
            ui.vertical_centered(|ui| {
                let save_btn = egui::Button::new(
                    RichText::new("GUARDAR CONFIGURACION").strong().color(Color32::WHITE),
                )
                .fill(rgb(colors::BG_ELEVATED))
                .min_size(Vec2::new(210.0, 32.0));
                if ui.add(save_btn).clicked() {
                    let keys: Vec<String> = app
                        .spam_keys
                        .iter()
                        .filter(|(_, on)| *on)
                        .map(|(k, _)| k.to_lowercase())
                        .collect();
                    let hk = app.spam_hotkey.trim().to_uppercase();
                    app.spam_hotkey = hk.clone();
                    let saved_ok = app
                        .macro_eng
                        .as_ref()
                        .is_some_and(|m| m.update_spammer(keys, app.spam_delay, &hk));
                    if saved_ok {
                        app.persist_config();
                        app.save_feedback = Some(("Configuracion guardada".into(), Instant::now() + Duration::from_secs(2)));
                        app.add_log(
                            format!("Auto-Potas guardado. Activar con: {hk}"),
                            LogLevel::Success,
                        );
                    } else {
                        app.add_log(
                            format!("Hotkey no reconocida para Auto-Potas: '{hk}' (ej: F4, F5, Q, ESC)"),
                            LogLevel::Warning,
                        );
                    }
                }
            });
        });

        ui.add_space(10.0);

        // ================= COMBO ROTATIVO =================
        card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("COMBO ROTATIVO")
                        .size(14.0)
                        .strong()
                        .color(rgb(colors::WARNING)),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    status_pill(
                        ui,
                        if app.combo_armed { "ARMADO (L-CTRL)" } else { "APAGADO" },
                        if app.combo_armed { rgb(colors::WARNING) } else { rgb(colors::BG_ELEVATED) },
                        if app.combo_armed { Color32::BLACK } else { rgb(colors::TEXT_SEC) },
                    );
                });
            });
            ui.add_space(10.0);

            let prev_idx = app.selected_combo_idx;
            let current_name = app
                .combos
                .get(app.selected_combo_idx)
                .map(|c| c.name.clone())
                .unwrap_or_default();
            let mut reset_defaults = false;
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("combo_preset_select")
                    .selected_text(&current_name)
                    .width(250.0)
                    .show_ui(ui, |ui| {
                        for (i, preset) in app.combos.iter().enumerate() {
                            ui.selectable_value(&mut app.selected_combo_idx, i, &preset.name);
                        }
                    });
                ui.add_space(12.0);
                ui.label(RichText::new("Cancel Key:").color(rgb(colors::TEXT_SEC)));
                ui.add(
                    egui::TextEdit::singleline(&mut app.combo_cancel_key)
                        .desired_width(56.0)
                        .font(egui::TextStyle::Monospace),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Restaurar defaults").clicked() {
                        reset_defaults = true;
                    }
                });
            });
            if reset_defaults {
                app.reset_combos_to_default();
            }

            if app.selected_combo_idx != prev_idx {
                if let Some(p) = app.combos.get(app.selected_combo_idx) {
                    app.combo_cancel_key = p.cancel_key.clone();
                }
            }

            ui.add_space(10.0);
            if let Some(preset) = app.combos.get_mut(app.selected_combo_idx) {
                egui::ScrollArea::horizontal().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for (i, step) in preset.steps.iter_mut().enumerate() {
                            egui::Frame::none()
                                .fill(rgb(colors::BG_ELEVATED))
                                .stroke(Stroke::new(1.0_f32, rgb(colors::BORDER)))
                                .rounding(Rounding::same(8.0))
                                .inner_margin(egui::Margin::same(10.0))
                                .show(ui, |ui| {
                                    ui.set_width(114.0);
                                    ui.vertical_centered(|ui| {
                                        ui.label(
                                            RichText::new(format!("Skill {}", i + 1))
                                                .size(11.0)
                                                .strong()
                                                .color(rgb(colors::ACCENT)),
                                        );
                                        ui.add(
                                            egui::TextEdit::singleline(&mut step.key)
                                                .desired_width(48.0)
                                                .font(egui::TextStyle::Monospace),
                                        );
                                        ui.label(
                                            RichText::new("Delay (s):")
                                                .size(10.0)
                                                .color(rgb(colors::TEXT_SEC)),
                                        );
                                        ui.add(
                                            egui::DragValue::new(&mut step.delay_secs)
                                                .speed(0.05)
                                                .range(0.01..=5.0)
                                                .fixed_decimals(2),
                                        );
                                    });
                                });
                        }
                    });
                });
            }

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let center_pad = ((ui.available_width() - 300.0) * 0.5).max(0.0);
                ui.add_space(center_pad);

                let save_btn = egui::Button::new(
                    RichText::new("GUARDAR COMBO").strong().color(Color32::WHITE),
                )
                .fill(rgb(colors::BG_ELEVATED))
                .min_size(Vec2::new(150.0, 32.0));
                if ui.add(save_btn).clicked() {
                    let cancel_copy = app.combo_cancel_key.trim().to_string();
                    let mut saved_name = None;
                    if let Some(preset) = app.combos.get_mut(app.selected_combo_idx) {
                        preset.cancel_key = cancel_copy.clone();
                        if let Some(m) = &app.macro_eng {
                            m.update_combo(preset.steps.clone(), &cancel_copy);
                            if app.combo_armed {
                                m.start_combo();
                            }
                        }
                        saved_name = Some(preset.name.clone());
                    }
                    if let Some(name) = saved_name {
                        app.persist_config();
                        app.save_feedback = Some(("Combo guardado".into(), Instant::now() + Duration::from_secs(2)));
                        app.add_log(
                            format!("Combo '{name}' guardado correctamente."),
                            LogLevel::Success,
                        );
                    }
                }

                ui.add_space(12.0);
                let mut armed = app.combo_armed;
                if ui
                    .checkbox(&mut armed, RichText::new("ON/OFF (L-CTRL)").strong())
                    .changed()
                {
                    app.combo_armed = armed;
                    if let Some(m) = &app.macro_eng {
                        if armed {
                            m.start_combo();
                            app.add_log("Autocombo ENCENDIDO (L-CTRL)", LogLevel::Success);
                        } else {
                            m.stop_combo();
                            app.add_log("Autocombo APAGADO", LogLevel::Warning);
                        }
                    }
                }
            });
        });
    });
}

fn render_tab_camo(app: &mut PhantomApp, ui: &mut egui::Ui, ctx: &egui::Context) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("CAMUFLAJE DE PROCESO")
                        .size(14.0)
                        .strong()
                        .color(rgb(colors::ACCENT)),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    status_pill(
                        ui,
                        if app.camo_active { "CAMUFLADO" } else { "SIN CAMUFLAR" },
                        if app.camo_active { rgb(colors::SUCCESS) } else { rgb(colors::WARNING) },
                        Color32::BLACK,
                    );
                });
            });
            ui.add_space(6.0);
            ui.label(
                RichText::new(if app.camo_active {
                    format!("Ventana, barra de tareas y tray ocultos como: {}", app.current_title)
                } else {
                    "Disfraza ventana, icono de barra de tareas y bandeja del sistema (tray).".into()
                })
                .size(12.0)
                .color(rgb(colors::TEXT_SEC)),
            );
        });

        ui.add_space(8.0);
        card_frame().show(ui, |ui| {
            ui.label(
                RichText::new("1. Selecciona una app o ventana (para titulo e icono):")
                    .size(12.0)
                    .strong()
                    .color(rgb(colors::TEXT)),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let selected_label = app
                    .camo_options
                    .get(app.selected_camo_idx)
                    .map(|o| o.label.as_str())
                    .unwrap_or("Google Chrome");
                egui::ComboBox::from_id_salt("camo_select")
                    .selected_text(selected_label)
                    .width((ui.available_width() - 140.0).max(200.0))
                    .show_ui(ui, |ui| {
                        for (i, opt) in app.camo_options.iter().enumerate() {
                            ui.selectable_value(&mut app.selected_camo_idx, i, &opt.label);
                        }
                    });
                if ui.button("REFRESCAR").clicked() {
                    app.refresh_camo_options();
                    app.add_log("Lista de camuflaje actualizada.", LogLevel::Info);
                }
            });

            ui.add_space(10.0);
            ui.label(
                RichText::new("2. Titulo personalizado (opcional):")
                    .size(12.0)
                    .strong()
                    .color(rgb(colors::TEXT)),
            );
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut app.camo_custom_title)
                        .hint_text("Vacio = usar nombre del disfraz seleccionado")
                        .desired_width((ui.available_width() - 100.0).max(220.0)),
                );
                if !app.camo_custom_title.is_empty() && ui.button("LIMPIAR").clicked() {
                    app.camo_custom_title.clear();
                }
            });

            ui.add_space(16.0);
            ui.horizontal(|ui| {
                let pad = ((ui.available_width() - 440.0) * 0.5).max(0.0);
                ui.add_space(pad);

                let apply_label = if app.camo_active {
                    "CAMBIAR DISFRAZ"
                } else {
                    "APLICAR CAMUFLAJE"
                };
                let apply_btn = egui::Button::new(
                    RichText::new(apply_label).strong().color(Color32::BLACK),
                )
                .fill(rgb(colors::SUCCESS))
                .min_size(Vec2::new(200.0, 38.0));
                if ui.add(apply_btn).clicked() {
                    app.apply_camouflage(ctx);
                }

                ui.add_space(20.0);
                let restore_btn = egui::Button::new(
                    RichText::new("RESTAURAR IDENTIDAD").strong().color(Color32::WHITE),
                )
                .fill(rgb(colors::DANGER))
                .min_size(Vec2::new(200.0, 38.0));
                if ui.add_enabled(app.camo_active, restore_btn).clicked() {
                    app.restore_identity(ctx);
                }
            });
        });

        ui.add_space(8.0);
        card_frame().show(ui, |ui| {
            ui.label(RichText::new("CONSEJOS").strong().color(rgb(colors::ACCENT)));
            ui.add_space(4.0);
            ui.label(
                RichText::new(
                    "• Extrae el icono real desde la ventana [LIVE] o directamente desde el .exe en Windows aunque la app este cerrada.\n\
                     • Camufla tambien el icono, tooltip y menu del tray del sistema (sin mostrar 'Phantom OS').\n\
                     • Combinalo con STEALTH: ON para excluir la ventana de capturas de pantalla.\n\
                     • Al cerrar Phantom OS, la identidad y los handles GDI se limpian automaticamente.",
                )
                .size(12.0)
                .color(rgb(colors::TEXT_SEC)),
            );
        });
    });
}

fn render_tab_logs(app: &mut PhantomApp, ui: &mut egui::Ui) {
    card_frame().show(ui, |ui| {
        ui.horizontal(|ui| {
            let mut disk_log = app.disk_log_enabled;
            if ui
                .checkbox(&mut disk_log, "Guardar phantom_zoom.log en disco")
                .changed()
            {
                app.disk_log_enabled = disk_log;
                if let Some(z) = &app.zoom_eng {
                    z.set_disk_log(disk_log);
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Limpiar logs").clicked() {
                    app.logs.clear();
                }
            });
        });
        ui.add_space(8.0);

        ui.set_min_height(380.0);
        egui::ScrollArea::vertical()
            .stick_to_bottom(true)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                for entry in &app.logs {
                    let (col, tag) = match entry.level {
                        LogLevel::Info => (rgb(colors::INFO), "[INFO]"),
                        LogLevel::Success => (rgb(colors::SUCCESS), "[OK]"),
                        LogLevel::Warning => (rgb(colors::WARNING), "[WARN]"),
                        LogLevel::Danger => (rgb(colors::DANGER), "[ERR]"),
                    };
                    ui.label(
                        RichText::new(format!("{tag} {}", entry.line))
                            .monospace()
                            .size(12.0)
                            .color(col),
                    );
                }
            });
    });
}
