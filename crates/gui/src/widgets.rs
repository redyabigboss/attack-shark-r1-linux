use eframe::egui::{self, Color32, RichText, Sense, Stroke, Vec2};

use crate::theme;

pub fn card<R>(
    ui: &mut egui::Ui,
    title: &str,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    theme::card_frame()
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(3.0, 16.0), Sense::hover());
                ui.painter().rect_filled(rect, 2, theme::ACCENT);
                ui.label(RichText::new(title).strong().size(15.0));
            });
            ui.add_space(10.0);
            add(ui)
        })
        .inner
}

pub fn toggle(ui: &mut egui::Ui, on: &mut bool) -> egui::Response {
    let size = Vec2::new(40.0, 22.0);
    let (rect, mut resp) = ui.allocate_exact_size(size, Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let track = if *on { theme::ACCENT } else { theme::CARD_HI };
    ui.painter()
        .rect_filled(rect, rect.height() / 2.0, track);
    if !*on {
        ui.painter()
            .rect_stroke(rect, rect.height() / 2.0, Stroke::new(1.0_f32, theme::BORDER), egui::StrokeKind::Inside);
    }
    let knob_x = if *on {
        rect.right() - rect.height() / 2.0
    } else {
        rect.left() + rect.height() / 2.0
    };
    let knob = egui::pos2(knob_x, rect.center().y);
    ui.painter()
        .circle_filled(knob, rect.height() / 2.0 - 3.0, theme::TEXT);
    resp
}

pub fn stage_chip(ui: &mut egui::Ui, index: usize, active: bool, enabled: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(28.0, 28.0), Sense::click());
    let fill = if active {
        theme::ACCENT
    } else if enabled {
        theme::CARD_HI
    } else {
        Color32::from_rgb(38, 48, 51)
    };
    ui.painter().rect_filled(rect, 8, fill);
    if !active {
        ui.painter().rect_stroke(
            rect,
            8,
            Stroke::new(1.0_f32, theme::BORDER),
            egui::StrokeKind::Inside,
        );
    }
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        format!("{}", index + 1),
        egui::FontId::proportional(13.0),
        if active {
            theme::ON_ACCENT
        } else if enabled {
            theme::TEXT
        } else {
            theme::MUTED
        },
    );
    resp
}

pub fn battery_pill(ui: &mut egui::Ui, level: Option<u8>) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(58.0, 22.0), Sense::hover());
    let p = ui.painter();
    p.rect_stroke(rect, 6, Stroke::new(1.0_f32, theme::BORDER), egui::StrokeKind::Inside);
    let nub = egui::Rect::from_min_size(
        egui::pos2(rect.right() + 1.0, rect.center().y - 3.0),
        Vec2::new(3.0, 6.0),
    );
    p.rect_filled(nub, 1, theme::BORDER);
    let Some(level) = level else {
        p.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "--",
            egui::FontId::proportional(11.0),
            theme::MUTED,
        );
        return;
    };
    let colour = if level > 50 {
        theme::OK
    } else if level > 20 {
        theme::WARN
    } else {
        theme::ERROR
    };
    let inner = rect.shrink(3.0);
    let filled = egui::Rect::from_min_size(
        inner.min,
        Vec2::new(inner.width() * (level.min(100) as f32 / 100.0), inner.height()),
    );
    p.rect_filled(filled, 4, colour);
    p.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        format!("{level}%"),
        egui::FontId::proportional(11.0),
        Color32::from_rgb(16, 22, 24),
    );
}

pub fn link_badge(ui: &mut egui::Ui, online: bool, label: &str) {
    let font = egui::FontId::proportional(11.0);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, theme::MUTED);
    let width = galley.size().x + 30.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 22.0), Sense::hover());
    ui.painter().rect_filled(rect, 11, theme::CARD);
    let dot = egui::pos2(rect.left() + 12.0, rect.center().y);
    ui.painter()
        .circle_filled(dot, 4.0, if online { theme::OK } else { theme::ERROR });
    ui.painter().galley(
        egui::pos2(rect.left() + 22.0, rect.center().y - galley.size().y / 2.0),
        galley,
        theme::MUTED,
    );
}

pub fn row_label(ui: &mut egui::Ui, text: &str, width: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 24.0), Sense::hover());
    ui.painter().text(
        egui::pos2(rect.left(), rect.center().y),
        egui::Align2::LEFT_CENTER,
        text,
        egui::FontId::proportional(13.0),
        theme::TEXT,
    );
}
