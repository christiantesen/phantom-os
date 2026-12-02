use eframe::egui::{self, Color32, Margin, RichText, Rounding, Stroke, Vec2, Visuals};
use phantom_core::config::colors;

pub fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

pub fn apply_theme(ctx: &egui::Context) {
    let mut visuals = Visuals::dark();

    let bg_darkest = rgb(colors::BG_DARKEST);
    let bg_dark = rgb(colors::BG_DARK);
    let bg_elevated = rgb(colors::BG_ELEVATED);
    let bg_card = rgb(colors::BG_CARD);
    let border = rgb(colors::BORDER);
    let accent = rgb(colors::ACCENT);
    let accent_hover = rgb(colors::ACCENT_HOVER);
    let text = rgb(colors::TEXT);

    visuals.window_fill = bg_darkest;
    visuals.panel_fill = bg_darkest;
    visuals.faint_bg_color = bg_dark;
    visuals.extreme_bg_color = bg_darkest;
    visuals.window_rounding = Rounding::same(10.0);

    visuals.widgets.noninteractive.bg_fill = bg_card;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, text);
    visuals.widgets.noninteractive.rounding = Rounding::same(8.0);

    visuals.widgets.inactive.bg_fill = bg_elevated;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, text);
    visuals.widgets.inactive.rounding = Rounding::same(6.0);

    visuals.widgets.hovered.bg_fill = accent_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, accent);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.5_f32, Color32::WHITE);
    visuals.widgets.hovered.rounding = Rounding::same(6.0);

    visuals.widgets.active.bg_fill = accent;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, accent_hover);
    visuals.widgets.active.fg_stroke = Stroke::new(1.5_f32, Color32::WHITE);
    visuals.widgets.active.rounding = Rounding::same(6.0);

    visuals.selection.bg_fill = accent;
    visuals.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.spacing.button_padding = Vec2::new(12.0, 6.0);
    style.spacing.slider_width = 180.0;
    ctx.set_style(style);
}

pub fn card_frame() -> egui::Frame {
    egui::Frame::none()
        .fill(rgb(colors::BG_CARD))
        .stroke(Stroke::new(1.0_f32, rgb(colors::BORDER)))
        .rounding(Rounding::same(10.0))
        .inner_margin(Margin::same(16.0))
}

pub fn status_pill(ui: &mut egui::Ui, label: &str, fill: Color32, text_color: Color32) {
    egui::Frame::none()
        .fill(fill)
        .rounding(Rounding::same(12.0))
        .inner_margin(Margin::symmetric(10.0, 3.0))
        .show(ui, |ui| {
            ui.label(RichText::new(label).size(11.0).strong().color(text_color));
        });
}
