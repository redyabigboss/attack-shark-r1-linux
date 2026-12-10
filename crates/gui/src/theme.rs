use eframe::egui::{self, Color32};

pub const ACCENT: Color32 = Color32::from_rgb(245, 158, 11);
pub const ACCENT_HI: Color32 = Color32::from_rgb(255, 178, 44);
pub const ON_ACCENT: Color32 = Color32::from_rgb(24, 29, 31);
pub const BG: Color32 = Color32::from_rgb(32, 42, 44);
pub const PANEL: Color32 = Color32::from_rgb(40, 51, 54);
pub const CARD: Color32 = Color32::from_rgb(45, 57, 60);
pub const CARD_HI: Color32 = Color32::from_rgb(52, 66, 70);
pub const BORDER: Color32 = Color32::from_rgb(62, 78, 82);
pub const TEXT: Color32 = Color32::from_rgb(232, 236, 237);
pub const MUTED: Color32 = Color32::from_rgb(143, 160, 163);
pub const OK: Color32 = Color32::from_rgb(111, 207, 123);
pub const WARN: Color32 = Color32::from_rgb(232, 180, 74);
pub const ERROR: Color32 = Color32::from_rgb(239, 96, 92);

pub fn apply(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = PANEL;
    v.extreme_bg_color = Color32::from_rgb(26, 34, 36);
    v.faint_bg_color = CARD;
    v.override_text_color = Some(TEXT);
    v.selection.bg_fill = ACCENT.gamma_multiply(0.55);
    v.selection.stroke = egui::Stroke::new(1.0_f32, ACCENT);
    v.hyperlink_color = ACCENT;
    v.slider_trailing_fill = true;
    v.widgets.noninteractive.bg_fill = CARD;
    v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, BORDER);
    v.widgets.noninteractive.corner_radius = egui::CornerRadius::same(6);
    v.widgets.inactive.bg_fill = CARD_HI;
    v.widgets.inactive.weak_bg_fill = CARD_HI;
    v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, BORDER);
    v.widgets.inactive.corner_radius = egui::CornerRadius::same(6);
    v.widgets.hovered.bg_fill = Color32::from_rgb(62, 78, 82);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(62, 78, 82);
    v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, ACCENT_HI);
    v.widgets.hovered.corner_radius = egui::CornerRadius::same(6);
    v.widgets.active.bg_fill = ACCENT;
    v.widgets.active.weak_bg_fill = ACCENT;
    v.widgets.active.bg_stroke = egui::Stroke::new(1.0_f32, ACCENT_HI);
    v.widgets.active.corner_radius = egui::CornerRadius::same(6);
    v.widgets.open.bg_fill = CARD_HI;
    v.widgets.open.corner_radius = egui::CornerRadius::same(6);
    style.visuals = v;
    style.spacing.item_spacing = egui::vec2(10.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    style.spacing.slider_width = 260.0;
    style.spacing.interact_size.y = 24.0;
    use egui::{FontFamily, FontId, TextStyle};
    style.text_styles = [
        (TextStyle::Heading, FontId::new(20.0, FontFamily::Proportional)),
        (TextStyle::Body, FontId::new(14.0, FontFamily::Proportional)),
        (TextStyle::Button, FontId::new(14.0, FontFamily::Proportional)),
        (TextStyle::Small, FontId::new(12.0, FontFamily::Proportional)),
        (TextStyle::Monospace, FontId::new(13.0, FontFamily::Monospace)),
    ]
    .into();
    ctx.set_style(style);
}

pub fn card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(CARD)
        .stroke(egui::Stroke::new(1.0_f32, BORDER))
        .corner_radius(egui::CornerRadius::same(10))
        .inner_margin(egui::Margin::same(16))
}
