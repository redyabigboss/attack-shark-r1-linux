use std::sync::mpsc::{Receiver, Sender};
use std::time::Duration;

use eframe::egui::{self, RichText, Sense, Stroke, Vec2};

use asr1_device::Device;
use asr1_protocol::report::{Buttons, DpiBlock, PowerBlock, Report};
use asr1_protocol::PollingRate;

use crate::i18n::{action_name, table, Lang, ACTIONS};
use crate::theme;
use crate::widgets;

pub struct App {
    lang: Lang,
    tab: Tab,
    dev: Option<Device>,
    error: Option<String>,
    status: Option<String>,
    battery: Option<u8>,
    wired: bool,
    path: Option<String>,
    dpi: DpiBlock,
    stage_dpi: [u16; 8],
    power: PowerBlock,
    polling: PollingRate,
    buttons: Buttons,
    logo: egui::TextureHandle,
    mark: egui::TextureHandle,
    update_tx: Sender<UpdateMsg>,
    update_rx: Receiver<UpdateMsg>,
    update_release: Option<asr1_update::Release>,
    update_status: Option<String>,
    update_busy: bool,
}

enum UpdateMsg {
    Checked(Result<Option<asr1_update::Release>, String>),
    Installed(Result<std::path::PathBuf, String>),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Dpi,
    Polling,
    Power,
    Buttons,
    About,
}

impl App {
    pub fn new(ctx: &egui::Context) -> Self {
        let tab = match std::env::var("ASR1_TAB").unwrap_or_default().as_str() {
            "polling" => Tab::Polling,
            "power" => Tab::Power,
            "buttons" => Tab::Buttons,
            "about" => Tab::About,
            _ => Tab::Dpi,
        };
        let lang = match std::env::var("ASR1_LANG").unwrap_or_default().as_str() {
            "en" => Lang::En,
            _ => Lang::Ru,
        };
        let (update_tx, update_rx) = std::sync::mpsc::channel();
        let mut app = Self {
            lang,
            update_tx,
            update_rx,
            update_release: None,
            update_status: None,
            update_busy: false,
            tab,
            dev: None,
            error: None,
            status: None,
            battery: None,
            wired: false,
            path: None,
            dpi: DpiBlock::default_r1(),
            stage_dpi: [800; 8],
            power: PowerBlock::default_r1(),
            polling: PollingRate::Hz1000,
            buttons: Buttons::default_r1(),
            logo: load_texture(
                ctx,
                "logo",
                include_bytes!("../../../packaging/logo.png"),
            ),
            mark: load_texture(
                ctx,
                "mark",
                include_bytes!("../../../packaging/attack-shark-r1-linux.png"),
            ),
        };
        app.connect();
        app.spawn_check();
        app
    }

    fn spawn_check(&mut self) {
        if self.update_busy {
            return;
        }
        self.update_busy = true;
        let tx = self.update_tx.clone();
        std::thread::spawn(move || {
            let result = asr1_update::check().map_err(|error| error.to_string());
            let _ = tx.send(UpdateMsg::Checked(result));
        });
    }

    fn spawn_install(&mut self) {
        let Some(release) = self.update_release.clone() else {
            return;
        };
        if self.update_busy {
            return;
        }
        self.update_busy = true;
        self.update_status = Some(table(self.lang).update_downloading.to_string());
        let tx = self.update_tx.clone();
        std::thread::spawn(move || {
            let result = asr1_update::stage(&release)
                .and_then(|staged| asr1_update::replace(&staged))
                .map_err(|error| error.to_string());
            let _ = tx.send(UpdateMsg::Installed(result));
        });
    }

    fn poll_update(&mut self, ctx: &egui::Context) {
        while let Ok(message) = self.update_rx.try_recv() {
            match message {
                UpdateMsg::Checked(Ok(Some(release))) => {
                    self.update_busy = false;
                    self.update_release = Some(release);
                    self.update_status = None;
                }
                UpdateMsg::Checked(Ok(None)) => {
                    self.update_busy = false;
                    self.update_release = None;
                    self.update_status = Some(table(self.lang).update_none.to_string());
                }
                UpdateMsg::Checked(Err(error)) => {
                    self.update_busy = false;
                    self.update_status = Some(error);
                }
                UpdateMsg::Installed(Ok(path)) => {
                    self.update_busy = false;
                    self.update_status = Some(table(self.lang).update_ready.to_string());
                    let _ = asr1_update::restart(&path);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                UpdateMsg::Installed(Err(error)) => {
                    self.update_busy = false;
                    self.update_status = Some(format!(
                        "{}: {error}",
                        table(self.lang).update_failed
                    ));
                }
            }
        }
    }

    fn connect(&mut self) {
        self.error = None;
        self.status = None;
        match Device::open() {
            Ok(dev) => {
                self.path = Some(dev.path().display().to_string());
                self.wired = dev.is_wired();
                self.dev = Some(dev);
                self.reload();
                if let Some(dev) = self.dev.as_ref() {
                    self.battery = dev
                        .battery(std::time::Duration::from_millis(2500))
                        .ok()
                        .flatten();
                }
            }
            Err(e) => {
                self.dev = None;
                self.error = Some(e.to_string());
            }
        }
    }

    fn reload(&mut self) {
        self.status = None;
        let result = (|| -> Result<(), String> {
            let dev = self.dev.as_ref().ok_or("no device")?;
            let dpi = DpiBlock::from_bytes(&dev.read_block(0x04, 1).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
            let power =
                PowerBlock::from_bytes(&dev.read_block(0x05, 1).map_err(|e| e.to_string())?)
                    .map_err(|e| e.to_string())?;
            self.polling =
                PollingRate::from_bytes(&dev.read_block(0x06, 1).map_err(|e| e.to_string())?)
                    .map_err(|e| e.to_string())?;
            self.buttons =
                Buttons::from_bytes(&dev.read_block(0x08, 1).map_err(|e| e.to_string())?)
                    .map_err(|e| e.to_string())?;
            for (i, value) in self.stage_dpi.iter_mut().enumerate() {
                *value = dpi.stage_dpi(i as u8 + 1).unwrap_or(100);
            }
            self.dpi = dpi;
            self.power = power;
            Ok(())
        })();
        match result {
            Ok(()) => self.status = Some(table(self.lang).read_ok.to_string()),
            Err(e) => self.error = Some(e),
        }
    }

    fn write(&mut self, report: Report) {
        let Some(dev) = self.dev.as_ref() else {
            return;
        };
        match dev.write_report(&report) {
            Ok(()) => {
                self.error = None;
                self.status = Some(table(self.lang).write_ok.to_string());
            }
            Err(e) => self.error = Some(e.to_string()),
        }
    }

    fn apply_dpi(&mut self) {
        let mut block = self.dpi.clone();
        block.active_stage = self.dpi.active_stage;
        for i in 0..8 {
            block.stages[i].enabled = self.dpi.stages[i].enabled;
            block.stages[i].color = self.dpi.stages[i].color;
            if self.stage_dpi[i] >= 100
                && block.set_stage_dpi(i as u8 + 1, self.stage_dpi[i]).is_err()
            {
                self.stage_dpi[i] = 100;
                let _ = block.set_stage_dpi(i as u8 + 1, 100);
            }
        }
        self.dpi = block.clone();
        self.write(Report::Dpi(block));
    }

    fn apply_power(&mut self) {
        let block = PowerBlock {
            mode: self.power.mode,
            speed: self.power.speed,
            brightness: self.power.brightness,
            color: self.power.color,
            sleep_min: self.power.sleep_min,
            deep_sleep_min: self.power.deep_sleep_min,
            debounce_ms: self.power.debounce_ms,
        };
        match block.to_bytes() {
            Ok(_) => {
                self.power = block.clone();
                self.write(Report::Power(block));
            }
            Err(e) => self.error = Some(e.to_string()),
        }
    }

    fn apply_current(&mut self) {
        match self.tab {
            Tab::Dpi => self.apply_dpi(),
            Tab::Power => self.apply_power(),
            Tab::Buttons => {
                let buttons = self.buttons.clone();
                self.write(Report::Buttons(buttons));
            }
            Tab::Polling => self.write(Report::Polling(self.polling)),
            Tab::About => {}
        }
    }

    fn header(&mut self, ui: &mut egui::Ui) {
        let t = table(self.lang);
        ui.horizontal(|ui| {
            let size = self.logo.size_vec2();
            let height = 30.0;
            let width = height * size.x / size.y;
            ui.add(egui::Image::new((self.logo.id(), Vec2::new(width, height))));
            ui.add_space(10.0);
            ui.vertical(|ui| {
                ui.add_space(1.0);
                ui.label(RichText::new("Attack Shark R1 Linux").size(16.0).strong());
                let sub = match (&self.path, self.wired) {
                    (Some(path), true) => format!("{path}   ·   {}", t.wired),
                    (Some(path), false) => format!("{path}   ·   {}", t.wireless),
                    (None, _) => t.no_device.to_string(),
                };
                ui.label(RichText::new(sub).size(11.0).color(theme::MUTED));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                for (code, lang) in [("EN", Lang::En), ("RU", Lang::Ru)] {
                    let selected = self.lang == lang;
                    let mut text = RichText::new(code).size(12.0);
                    text = if selected {
                        text.strong().color(theme::ON_ACCENT)
                    } else {
                        text.color(theme::MUTED)
                    };
                    let button = egui::Button::new(text)
                        .min_size(Vec2::new(36.0, 26.0))
                        .corner_radius(7)
                        .fill(if selected { theme::ACCENT } else { theme::CARD });
                    if ui.add(button).clicked() {
                        self.lang = lang;
                    }
                }
                ui.add_space(6.0);
                if ui
                    .add(
                        egui::Button::new(RichText::new(t.read).size(12.0))
                            .min_size(Vec2::new(88.0, 26.0))
                            .corner_radius(7)
                            .fill(theme::CARD_HI),
                    )
                    .clicked()
                {
                    self.reload();
                }
                if let Some(release) = self.update_release.clone() {
                    let label = format!("{} {}", t.update_now, release.version);
                    let button = egui::Button::new(
                        RichText::new(label)
                            .size(12.0)
                            .strong()
                            .color(theme::ON_ACCENT),
                    )
                    .min_size(Vec2::new(126.0, 26.0))
                    .corner_radius(7)
                    .fill(theme::ACCENT);
                    if ui.add_enabled(!self.update_busy, button).clicked() {
                        self.spawn_install();
                    }
                    ui.add_space(6.0);
                }
                ui.add_space(10.0);
                widgets::battery_pill(ui, self.battery);
                ui.add_space(2.0);
                widgets::link_badge(
                    ui,
                    self.dev.is_some(),
                    if self.wired { t.wired } else { t.wireless },
                );
            });
        });
    }

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        let t = table(self.lang);
        let items = [
            (Tab::Dpi, t.tab_dpi),
            (Tab::Polling, t.tab_polling),
            (Tab::Power, t.tab_power),
            (Tab::Buttons, t.tab_buttons),
            (Tab::About, t.tab_about),
        ];
        ui.add_space(14.0);
        for (tab, label) in items {
            let selected = self.tab == tab;
            let (rect, resp) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 42.0), Sense::click());
            if selected {
                ui.painter().rect_filled(rect, 9, theme::ACCENT);
            } else if resp.hovered() {
                ui.painter().rect_filled(rect, 9, theme::CARD_HI);
            }
            ui.painter().text(
                egui::pos2(rect.left() + 16.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                label,
                egui::FontId::proportional(14.0),
                if selected { theme::ON_ACCENT } else { theme::MUTED },
            );
            if resp.clicked() {
                self.tab = tab;
            }
            ui.add_space(6.0);
        }
    }

    fn dpi_tab(&mut self, ui: &mut egui::Ui) {
        let t = table(self.lang);
        widgets::card(ui, t.dpi_title, |ui| {
            for i in 0..8 {
                ui.horizontal(|ui| {
                    if widgets::stage_chip(
                        ui,
                        i,
                        self.dpi.active_stage == i as u8 + 1,
                        self.dpi.stages[i].enabled,
                    )
                    .clicked()
                    {
                        self.dpi.active_stage = i as u8 + 1;
                    }
                    let width = (ui.available_width() - 224.0).max(120.0);
                    ui.add_sized(
                        [width, 26.0],
                        egui::Slider::new(&mut self.stage_dpi[i], 100..=18_000)
                            .step_by(100.0)
                            .logarithmic(true)
                            .show_value(false),
                    );
                    let mut value = self.stage_dpi[i];
                    if ui
                        .add_sized(
                            [84.0, 26.0],
                            egui::DragValue::new(&mut value)
                                .speed(25.0)
                                .range(100..=18_000)
                                .suffix(format!(" {}", t.dpi_unit)),
                        )
                        .changed()
                    {
                        self.stage_dpi[i] = (value / 100).max(1) * 100;
                    }
                    let mut rgb = self.dpi.stages[i].color;
                    let changed = ui
                        .scope(|ui| {
                            ui.spacing_mut().interact_size = Vec2::new(34.0, 22.0);
                            egui::color_picker::color_edit_button_srgb(ui, &mut rgb).changed()
                        })
                        .inner;
                    if changed {
                        self.dpi.stages[i].color = rgb;
                    }
                    widgets::toggle(ui, &mut self.dpi.stages[i].enabled);
                });
                if i < 7 {
                    ui.add_space(2.0);
                }
            }
        });
        ui.add_space(12.0);
        widgets::card(ui, t.sensor, |ui| {
            ui.horizontal(|ui| {
                widgets::toggle(ui, &mut self.dpi.angle_snap);
                ui.label(t.angle_snap);
                ui.add_space(32.0);
                widgets::toggle(ui, &mut self.dpi.ripple_control);
                ui.label(t.ripple_control);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(RichText::new(t.reset).size(12.0))
                                .min_size(Vec2::new(140.0, 28.0))
                                .corner_radius(8)
                                .fill(theme::CARD_HI),
                        )
                        .clicked()
                    {
                        self.dpi = DpiBlock::default_r1();
                        for (i, value) in self.stage_dpi.iter_mut().enumerate() {
                            *value = self.dpi.stage_dpi(i as u8 + 1).unwrap_or(100);
                        }
                    }
                });
            });
        });
    }

    fn polling_tab(&mut self, ui: &mut egui::Ui) {
        let t = table(self.lang);
        widgets::card(ui, t.polling_title, |ui| {
            let options = [
                (PollingRate::Hz125, "125"),
                (PollingRate::Hz250, "250"),
                (PollingRate::Hz500, "500"),
                (PollingRate::Hz1000, "1000"),
            ];
            let gap = 10.0;
            let width = (ui.available_width() - gap * 3.0) / 4.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (rate, big) in options {
                    let selected = self.polling == rate;
                    let (rect, resp) =
                        ui.allocate_exact_size(Vec2::new(width, 112.0), Sense::click());
                    let fill = if selected || resp.hovered() {
                        theme::CARD_HI
                    } else {
                        theme::PANEL
                    };
                    ui.painter().rect_filled(rect, 10, fill);
                    ui.painter().rect_stroke(
                        rect,
                        10,
                        Stroke::new(
                            if selected { 2.0_f32 } else { 1.0_f32 },
                            if selected { theme::ACCENT } else { theme::BORDER },
                        ),
                        egui::StrokeKind::Inside,
                    );
                    ui.painter().text(
                        rect.center() - Vec2::new(0.0, 12.0),
                        egui::Align2::CENTER_CENTER,
                        big,
                        egui::FontId::proportional(30.0),
                        if selected { theme::ACCENT } else { theme::MUTED },
                    );
                    ui.painter().text(
                        rect.center() + Vec2::new(0.0, 20.0),
                        egui::Align2::CENTER_CENTER,
                        t.hz_unit,
                        egui::FontId::proportional(12.0),
                        theme::MUTED,
                    );
                    if resp.clicked() {
                        self.polling = rate;
                        self.apply_current();
                    }
                }
            });
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(t.polling_live).size(12.0).color(theme::MUTED));
                ui.label(
                    RichText::new(format!("{} {}", self.polling.hz(), t.hz_unit))
                        .size(13.0)
                        .strong()
                        .color(theme::ACCENT),
                );
            });
        });
    }

    fn power_tab(&mut self, ui: &mut egui::Ui) {
        let t = table(self.lang);
        widgets::card(ui, t.power_title, |ui| {
            let rows: [(&str, &mut u8, u8, u8, &str); 2] = [
                (
                    t.deep_sleep,
                    &mut self.power.deep_sleep_min,
                    1,
                    60,
                    t.minutes,
                ),
                (t.debounce, &mut self.power.debounce_ms, 2, 25, t.milliseconds),
            ];
            for (label, value, min, max, unit) in rows {
                ui.horizontal(|ui| {
                    widgets::row_label(ui, label, 230.0);
                    let width = (ui.available_width() - 120.0).max(120.0);
                    ui.add_sized(
                        [width, 24.0],
                        egui::Slider::new(value, min..=max).suffix(format!(" {unit}")),
                    );
                });
                ui.add_space(8.0);
            }
        });
        ui.add_space(12.0);
        widgets::card(ui, t.battery, |ui| {
            ui.horizontal(|ui| {
                widgets::battery_pill(ui, self.battery);
                ui.add_space(10.0);
                if matches!(self.battery, Some(level) if level <= 20) {
                    ui.label(RichText::new(t.low_battery).color(theme::ERROR));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(RichText::new(t.refresh).size(13.0))
                                .min_size(Vec2::new(120.0, 28.0))
                                .corner_radius(8)
                                .fill(theme::CARD_HI),
                        )
                        .clicked()
                    {
                        if let Some(dev) = self.dev.as_ref() {
                            self.battery = dev
                                .battery(std::time::Duration::from_millis(2500))
                                .ok()
                                .flatten();
                        }
                    }
                });
            });
        });
    }

    fn buttons_tab(&mut self, ui: &mut egui::Ui) {
        let t = table(self.lang);
        widgets::card(ui, t.buttons_title, |ui| {
            let half = (ui.available_width() - 24.0) / 2.0;
            let label_w = 120.0;
            egui::Grid::new("button_slots")
                .num_columns(4)
                .spacing(Vec2::new(12.0, 7.0))
                .show(ui, |ui| {
                    for row in 0..9 {
                        for column in 0..2 {
                            let slot = row + column * 9;
                            let label = slot_name(slot, self.lang);
                            widgets::row_label(ui, &label, label_w);
                            let width = (half - label_w - 12.0).max(110.0);
                            let mut code = self.buttons.entries[slot][0];
                            let selected = if code == 0 {
                                t.none.to_string()
                            } else {
                                action_name(code, self.lang)
                            };
                            if egui::ComboBox::from_id_salt(("btn", slot))
                                .selected_text(selected)
                                .width(width)
                                .show_ui(ui, |ui| {
                                    let mut changed = false;
                                    if ui.selectable_value(&mut code, 0, t.none).changed() {
                                        changed = true;
                                    }
                                    for (value, ru, en) in ACTIONS {
                                        let label = if self.lang.ru() { *ru } else { *en };
                                        if ui.selectable_value(&mut code, *value, label).changed()
                                        {
                                            changed = true;
                                        }
                                    }
                                    changed
                                })
                                .inner
                                .unwrap_or(false)
                            {
                                self.buttons.entries[slot][0] = code;
                            }
                        }
                        ui.end_row();
                    }
                });
        });
    }

    fn about_tab(&mut self, ui: &mut egui::Ui) {
        let t = table(self.lang);
        widgets::card(ui, t.about_title, |ui| {
            ui.horizontal(|ui| {
                ui.add(egui::Image::new((self.mark.id(), Vec2::new(64.0, 64.0))));
                ui.add_space(14.0);
                ui.vertical(|ui| {
                    ui.add_space(6.0);
                    ui.label(RichText::new("Attack Shark R1 Linux").size(17.0).strong());
                    ui.label(RichText::new("1.0.0").size(12.0).color(theme::MUTED));
                });
            });
            ui.add_space(14.0);
            ui.label(t.about_body);
        });
        ui.add_space(12.0);
        widgets::card(ui, t.updates_title, |ui| {
            ui.horizontal(|ui| {
                let action = if self.update_release.is_some() {
                    t.update_now
                } else {
                    t.update_check
                };
                let filled = self.update_release.is_some();
                let button = egui::Button::new(
                    RichText::new(action)
                        .size(12.0)
                        .strong()
                        .color(if filled { theme::ON_ACCENT } else { theme::TEXT }),
                )
                .min_size(Vec2::new(180.0, 30.0))
                .corner_radius(8)
                .fill(if filled { theme::ACCENT } else { theme::CARD_HI });
                if ui.add_enabled(!self.update_busy, button).clicked() {
                    if self.update_release.is_some() {
                        self.spawn_install();
                    } else {
                        self.spawn_check();
                    }
                }
                if let Some(release) = &self.update_release {
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(format!("{} {}", t.update_now, release.version))
                            .size(12.0)
                            .color(theme::ACCENT),
                    );
                }
                if let Some(status) = &self.update_status {
                    ui.add_space(10.0);
                    ui.label(RichText::new(status).size(12.0).color(theme::MUTED));
                }
            });
        });
        ui.add_space(12.0);
        widgets::card(ui, t.specs_title, |ui| {
            let rows = [
                (t.spec_sensor, "PAW3311".to_string()),
                (t.spec_dpi, format!("18 000 {}", t.dpi_unit)),
                (t.spec_poll, format!("1000 {}", t.hz_unit)),
                (t.spec_link, format!("{} / USB-C", t.wireless)),
            ];
            egui::Grid::new("device_specs")
                .num_columns(4)
                .spacing(Vec2::new(18.0, 8.0))
                .show(ui, |ui| {
                    for (index, (name, value)) in rows.iter().enumerate() {
                        widgets::row_label(ui, name, 150.0);
                        ui.label(RichText::new(value).size(13.0).strong());
                        if index % 2 == 1 {
                            ui.end_row();
                        }
                    }
                });
        });
    }

    fn offline(&mut self, ui: &mut egui::Ui) {
        let t = table(self.lang);
        widgets::card(ui, t.no_device, |ui| {
            ui.label(RichText::new(t.no_device_hint).color(theme::MUTED));
            ui.add_space(10.0);
            if let Some(err) = &self.error {
                ui.label(RichText::new(err).size(12.0).color(theme::ERROR));
            }
            ui.add_space(12.0);
            if ui
                .add(
                    egui::Button::new(RichText::new(t.retry).strong())
                        .min_size(Vec2::new(170.0, 34.0))
                        .corner_radius(8)
                        .fill(theme::ACCENT),
                )
                .clicked()
            {
                self.connect();
            }
        });
    }
}

fn load_texture(ctx: &egui::Context, name: &str, bytes: &[u8]) -> egui::TextureHandle {
    let image = image::load_from_memory(bytes)
        .map(|image| image.to_rgba8())
        .unwrap_or_else(|_| image::RgbaImage::new(1, 1));
    let size = [image.width() as usize, image.height() as usize];
    let pixels = egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw());
    ctx.load_texture(name, pixels, egui::TextureOptions::LINEAR)
}

fn slot_name(slot: usize, lang: Lang) -> String {
    let t = table(lang);
    let base = match slot {
        0 => t.slot_left,
        1 => t.slot_right,
        2 => t.slot_middle,
        3 => t.slot_dpi,
        4 => t.slot_mode,
        6 => t.slot_forward,
        7 => t.slot_backward,
        16 => t.slot_wheel_down,
        17 => t.slot_wheel_up,
        _ => t.slot_extra,
    };
    if matches!(slot, 0 | 1 | 2 | 3 | 4 | 6 | 7 | 16 | 17) {
        base.to_string()
    } else {
        format!("{base} {}", slot + 1)
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        theme::apply(ctx);
        self.poll_update(ctx);
        if self.update_busy {
            ctx.request_repaint_after(Duration::from_millis(400));
        }
        egui::TopBottomPanel::top("header")
            .exact_height(72.0)
            .frame(
                egui::Frame::new()
                    .fill(theme::PANEL)
                    .inner_margin(egui::Margin::symmetric(18, 14)),
            )
            .show(ctx, |ui| self.header(ui));
        egui::TopBottomPanel::bottom("footer")
            .exact_height(64.0)
            .frame(
                egui::Frame::new()
                    .fill(theme::PANEL)
                    .inner_margin(egui::Margin::symmetric(18, 14)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some(err) = &self.error {
                        ui.label(RichText::new(err).size(12.0).color(theme::ERROR));
                    } else if let Some(status) = &self.status {
                        ui.label(RichText::new(status).size(12.0).color(theme::MUTED));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let t = table(self.lang);
                        let enabled = self.dev.is_some() && self.tab != Tab::About;
                        let button = egui::Button::new(
                            RichText::new(t.apply)
                                .strong()
                                .size(14.0)
                                .color(theme::ON_ACCENT),
                        )
                        .min_size(Vec2::new(180.0, 38.0))
                        .corner_radius(9)
                        .fill(if enabled { theme::ACCENT } else { theme::CARD });
                        if ui.add_enabled(enabled, button).clicked() {
                            self.apply_current();
                        }
                    });
                });
            });
        egui::SidePanel::left("tabs")
            .resizable(false)
            .exact_width(204.0)
            .frame(
                egui::Frame::new()
                    .fill(theme::PANEL)
                    .inner_margin(egui::Margin::symmetric(14, 10)),
            )
            .show(ctx, |ui| self.sidebar(ui));
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(theme::BG)
                    .inner_margin(egui::Margin::same(18)),
            )
            .show(ctx, |ui| {
                if self.dev.is_none() {
                    self.offline(ui);
                    return;
                }
                egui::ScrollArea::vertical().show(ui, |ui| match self.tab {
                    Tab::Dpi => self.dpi_tab(ui),
                    Tab::Polling => self.polling_tab(ui),
                    Tab::Power => self.power_tab(ui),
                    Tab::Buttons => self.buttons_tab(ui),
                    Tab::About => self.about_tab(ui),
                });
            });
        if self.battery.is_none() && self.dev.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(800));
        }
    }
}
