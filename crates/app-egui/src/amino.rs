//! Экран «КРАС и БЦ» (Работа 16) — перенос с gpui на egui.

use std::time::{Duration, Instant};

use amino_core::{
    calculate, format_report, presets, report::default_report_name, CalcResult, Input, Preset,
    ALL_AC,
};
use eframe::egui::{self, Color32, FontId, Grid, RichText, Stroke, TextEdit, Ui};

use crate::theme::{
    self, ACCENT, ACCENT_TEXT, CARD, CARD_BORDER, DANGER, PRIMARY_BG,
    PRIMARY_TEXT, RADIUS, RADIUS_LG, RADIUS_SM, TEXT, TEXT_DIM, TEXT_FAINT,
    WARNING,
};

const DANGER_BG: Color32 = Color32::from_rgb(0x2b, 0x17, 0x1b);
const WARN_BG: Color32 = Color32::from_rgb(0x2a, 0x22, 0x14);

/// Ошибки полей: None — поле корректно.
#[derive(Default)]
struct FieldErrors {
    mb: Option<&'static str>,
    amounts: [Option<&'static str>; 8],
}

pub struct AminoState {
    name: String,
    mb: String,
    amounts: [String; 8],
    errors: FieldErrors,
    result: Option<CalcResult>,
    banner: Option<String>,
    active_preset: Option<usize>,
    presets: Vec<Preset>,
    history: Vec<CalcResult>,
    status: Option<String>,
    status_at: Option<Instant>,
    save_rx: Option<std::sync::mpsc::Receiver<Option<std::path::PathBuf>>>,
}

impl AminoState {
    pub fn new() -> Self {
        let mut this = Self {
            name: String::new(),
            mb: String::new(),
            amounts: Default::default(),
            errors: FieldErrors::default(),
            result: None,
            banner: None,
            active_preset: None,
            presets: presets(),
            history: Vec::new(),
            status: None,
            status_at: None,
            save_rx: None,
        };
        this.load_preset(0);
        this
    }

    // ── данные ────────────────────────────────────────────────────────────

    fn fill(&mut self, input: &Input) {
        self.name = input.name.clone();
        self.mb = theme::fmt_num(input.protein_per_100g);
        for (i, v) in input.amounts_mg_per_100g.iter().enumerate() {
            self.amounts[i] = theme::fmt_num(*v);
        }
    }

    pub fn load_preset(&mut self, idx: usize) {
        let input = self.presets[idx].input.clone();
        self.active_preset = Some(idx);
        self.fill(&input);
        self.recalc();
    }

    fn load_result(&mut self, r: &CalcResult) {
        self.active_preset = None;
        self.fill(&r.input);
        self.recalc();
    }

    fn reset(&mut self) {
        self.name.clear();
        self.mb.clear();
        for a in &mut self.amounts {
            a.clear();
        }
        self.active_preset = None;
        self.errors = FieldErrors::default();
        self.result = None;
        self.banner = None;
        self.status = None;
    }

    /// Разбирает поля; при ошибке выставляет `errors` и возвращает None.
    fn build_input(&mut self) -> Option<Input> {
        self.errors = FieldErrors::default();
        self.banner = None;

        let Some(mb) = theme::parse_num(&self.mb) else {
            self.errors.mb = Some(if self.mb.trim().is_empty() {
                "введите значение"
            } else {
                "не число"
            });
            return None;
        };
        if mb <= 0.0 {
            self.errors.mb = Some("должно быть больше 0");
            return None;
        }

        let mut amounts = [0.0f64; 8];
        let mut ok = true;
        for (i, raw) in self.amounts.iter().enumerate() {
            match theme::parse_num(raw) {
                Some(v) if v >= 0.0 => amounts[i] = v,
                Some(_) => {
                    self.errors.amounts[i] = Some("не может быть отрицательным");
                    ok = false;
                }
                None => {
                    self.errors.amounts[i] = Some(if raw.trim().is_empty() {
                        "введите значение"
                    } else {
                        "не число"
                    });
                    ok = false;
                }
            }
        }
        if !ok {
            return None;
        }

        Some(Input {
            name: self.name.trim().to_string(),
            protein_per_100g: mb,
            amounts_mg_per_100g: amounts,
        })
    }

    pub fn recalc(&mut self) {
        let Some(input) = self.build_input() else {
            self.result = None;
            self.banner = Some("Проверьте подсвеченные поля".into());
            return;
        };
        match calculate(&input) {
            Ok(r) => {
                // В историю — только если это не повтор последнего расчёта.
                let fresh = self.history.first().map(|h| h.input.clone()) != Some(input.clone());
                self.result = Some(r.clone());
                if fresh {
                    self.history.insert(0, r);
                    self.history.truncate(12);
                }
            }
            Err(e) => {
                self.result = None;
                self.banner = Some(e.to_string());
            }
        }
    }

    fn flash(&mut self, msg: impl Into<String>) {
        self.status = Some(msg.into());
        self.status_at = Some(Instant::now());
    }

    pub fn status(&self) -> Option<&str> {
        self.status.as_deref()
    }

    fn copy_report(&mut self, ctx: &egui::Context) {
        let Some(r) = &self.result else {
            self.banner = Some("Сначала появится результат расчёта".into());
            return;
        };
        ctx.copy_text(format_report(r));
        self.flash("Отчёт скопирован в буфер обмена");
    }

    pub fn save_report(&mut self) {
        let Some(r) = self.result.clone() else {
            self.banner = Some("Сначала появится результат расчёта".into());
            return;
        };
        let report = format_report(&r);
        let name = default_report_name(&theme::timestamp());
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let path = rfd::FileDialog::new()
                .set_file_name(name)
                .add_filter("Текст", &["txt"])
                .save_file();
            if let Some(path) = &path {
                let _ = std::fs::write(path, report);
            }
            let _ = tx.send(path);
        });
        self.save_rx = Some(rx);
    }

    fn poll_save(&mut self) {
        let Some(rx) = &self.save_rx else { return };
        match rx.try_recv() {
            Ok(Some(path)) => {
                self.flash(format!("Отчёт сохранён: {}", path.display()));
                self.save_rx = None;
            }
            Ok(None) => {
                self.flash("Сохранение отменено");
                self.save_rx = None;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(_) => self.save_rx = None,
        }
    }

    // ── отрисовка ─────────────────────────────────────────────────────────

    pub fn ui(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        self.poll_save();
        if let Some(at) = self.status_at {
            if at.elapsed() > Duration::from_secs(5) {
                self.status = None;
                self.status_at = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(500));
            }
        }

        egui::Panel::left("amino-sidebar")
            .exact_size(280.0)
            .resizable(false)
            .frame(theme::panel_frame())
            .show(ui, |ui| self.sidebar(ui));

        egui::Frame::NONE
            .fill(theme::CANVAS)
            .inner_margin(20)
            .show(ui, |ui| {
                self.header(ui);
                let wide = ui.available_width() >= 1040.0;
                if wide {
                    ui.horizontal_top(|ui| {
                        ui.set_width(ui.available_width());
                        ui.allocate_ui_with_layout(
                            egui::vec2(420.0, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| self.form_card(ui),
                        );
                        ui.add_space(16.0);
                        self.results(ui);
                    });
                } else {
                    self.form_card(ui);
                    ui.add_space(12.0);
                    self.results(ui);
                }
            });
    }

    fn sidebar(&mut self, ui: &mut Ui) {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("КРАС").size(26.0).strong().color(ACCENT_TEXT));
            ui.label(RichText::new("· БЦ").size(26.0).strong().color(TEXT));
        });
        theme::faint(
            ui,
            "Работа 16 · аминокислотный скор и биологическая ценность белка сырья",
        );
        ui.add_space(16.0);

        theme::section_title(ui, "ПРЕСЕТЫ");
        ui.add_space(4.0);
        let mut load_preset: Option<usize> = None;
        for (i, p) in self.presets.iter().enumerate() {
            let selected = self.active_preset == Some(i);
            let mut text = RichText::new(p.name).size(14.0);
            if selected {
                text = text.color(ACCENT_TEXT);
            }
            if ui
                .add_sized(
                    [ui.available_width(), 24.0],
                    egui::Button::new(text)
                        .frame(selected)
                        .fill(if selected { theme::DOCK } else { Color32::TRANSPARENT })
                        .stroke(if selected {
                            Stroke::new(1.0, theme::ACCENT)
                        } else {
                            Stroke::NONE
                        }),
                )
                .clicked()
            {
                load_preset = Some(i);
            }
            theme::faint(ui, p.note);
            ui.add_space(4.0);
        }
        if let Some(i) = load_preset {
            self.load_preset(i);
        }

        ui.add_space(12.0);
        theme::section_title(ui, "ИСТОРИЯ РАСЧЁТОВ");
        ui.add_space(4.0);
        if self.history.is_empty() {
            theme::faint(ui, "последние расчёты появятся здесь");
        }
        let mut restore: Option<usize> = None;
        for (i, h) in self.history.iter().take(8).enumerate() {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let title = if h.input.name.is_empty() {
                    "Без названия"
                } else {
                    h.input.name.as_str()
                };
                if ui
                    .add(egui::Button::new(RichText::new(title).size(13.0)).frame(false))
                    .on_hover_text("Восстановить ввод")
                    .clicked()
                {
                    restore = Some(i);
                }
            });
            theme::faint(
                ui,
                format!(
                    "КРАС {} · БЦ {} · {}",
                    theme::fmt1(h.kras),
                    theme::fmt1(h.bc),
                    h.limiting.name_ru()
                ),
            );
            ui.add_space(2.0);
        }
        if let Some(i) = restore {
            let r = self.history[i].clone();
            self.load_result(&r);
        }
    }

    fn header(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("Расчёт КРАС и БЦ")
                        .size(24.0)
                        .strong()
                        .color(TEXT),
                );
                theme::faint(
                    ui,
                    "Методика ФАО/ВОЗ · таблица идеального белка · n = 8 незаменимых аминокислот",
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if outline_button(ui, "Сохранить .txt").clicked() {
                    self.save_report();
                }
                if ghost_button(ui, "Копировать").clicked() {
                    self.copy_report(ui.ctx());
                }
                if primary_button(ui, "Рассчитать").clicked() {
                    self.recalc();
                }
                if ghost_button(ui, "Сбросить").clicked() {
                    self.reset();
                }
            });
        });
        ui.add_space(12.0);
    }

    fn form_card(&mut self, ui: &mut Ui) {
        theme::card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            theme::section_title(ui, "ИСХОДНЫЕ ДАННЫЕ");
            ui.add_space(8.0);

            if ui
                .add(
                    TextEdit::singleline(&mut self.name)
                        .hint_text("например, Горох")
                        .desired_width(f32::INFINITY),
                )
                .changed()
            {
                self.active_preset = None;
                self.recalc();
            }
            theme::faint(ui, "Сырьё");

            ui.add_space(6.0);
            let mb_resp = ui.add(
                TextEdit::singleline(&mut self.mb)
                    .hint_text("20,5")
                    .desired_width(f32::INFINITY)
                    .font(egui::TextStyle::Monospace),
            );
            if mb_resp.changed() {
                self.active_preset = None;
                self.recalc();
            }
            self.field_caption(ui, "Белок m_b, г/100 г", self.errors.mb);

            ui.add_space(10.0);
            Grid::new("amino-amounts")
                .num_columns(2)
                .spacing([14.0, 8.0])
                .show(ui, |ui| {
                    for (i, acid) in ALL_AC.iter().enumerate() {
                        ui.vertical(|ui| {
                            let resp = ui.add(
                                TextEdit::singleline(&mut self.amounts[i])
                                    .hint_text("0")
                                    .desired_width(160.0)
                                    .font(egui::TextStyle::Monospace),
                            );
                            if resp.changed() {
                                self.active_preset = None;
                                self.recalc();
                            }
                            self.field_caption(ui, acid.name_ru(), self.errors.amounts[i]);
                        });
                        if i % 2 == 1 {
                            ui.end_row();
                        }
                    }
                });

            if let Some(b) = &self.banner {
                ui.add_space(10.0);
                egui::Frame::NONE
                    .fill(DANGER_BG)
                    .corner_radius(RADIUS_SM)
                    .inner_margin(10)
                    .show(ui, |ui| {
                        ui.label(RichText::new(b).size(13.0).color(DANGER));
                    });
            }
        });
    }

    fn field_caption(&self, ui: &mut Ui, label: &str, error: Option<&'static str>) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(RichText::new(label).size(11.5).color(TEXT_FAINT));
            if let Some(e) = error {
                ui.label(RichText::new(e).size(11.5).color(DANGER));
            }
        });
    }

    fn results(&mut self, ui: &mut Ui) {
        ui.vertical(|ui| {
            let Some(r) = self.result.clone() else {
                theme::card_frame().show(ui, |ui| {
                    ui.set_min_height(120.0);
                    ui.centered_and_justified(|ui| {
                        ui.label(
                            RichText::new("Заполните исходные данные — результат появится здесь")
                                .size(15.0)
                                .color(TEXT_DIM),
                        );
                    });
                });
                return;
            };

            ui.horizontal(|ui| {
                stat_card(ui, "КРАС", &theme::fmt1(r.kras), "%", "средний избыток скоров");
                stat_card(ui, "БЦ", &theme::fmt1(r.bc), "%", "биологическая ценность");
            });
            ui.add_space(10.0);

            egui::Frame::NONE
                .fill(WARN_BG)
                .corner_radius(RADIUS)
                .inner_margin(12)
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new("ЛИМИТИРУЮЩАЯ")
                                .size(11.0)
                                .strong()
                                .color(WARNING),
                        );
                        ui.label(format!(
                            "{} — AC {} %",
                            r.limiting.name_ru(),
                            theme::fmt1(r.ac_min)
                        ));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(RichText::new(r.verdict()).size(12.5).color(TEXT_DIM));
                        });
                    });
                });
            ui.add_space(10.0);

            theme::card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("ПОШАГОВАЯ ТАБЛИЦА СКОРОВ").size(11.0).color(TEXT_FAINT));
                ui.add_space(8.0);
                Grid::new("amino-table")
                    .num_columns(5)
                    .spacing([12.0, 6.0])
                    .striped(false)
                    .show(ui, |ui| {
                        for h in [
                            ("АМИНОКИСЛОТА", 190.0),
                            ("A_NI, МГ/100 Г", 90.0),
                            ("A_KI", 55.0),
                            ("AC, %", 50.0),
                            ("ШКАЛА 0–200 %", 120.0),
                        ] {
                            ui.allocate_ui_with_layout(
                                egui::vec2(h.1, 16.0),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.label(RichText::new(h.0).size(10.5).color(TEXT_FAINT).strong());
                                },
                            );
                        }
                        ui.end_row();

                        for e in r.entries.iter() {
                            let color = if e.limiting { WARNING } else { TEXT };
                            ui.allocate_ui_with_layout(
                                egui::vec2(190.0, 22.0),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new(format!(
                                            "{}{}",
                                            e.acid.name_ru(),
                                            if e.limiting { " *" } else { "" }
                                        ))
                                        .size(13.0)
                                        .color(color),
                                    );
                                },
                            );
                            ui.allocate_ui_with_layout(
                                egui::vec2(90.0, 22.0),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new(format!("{:.0}", e.a_ni))
                                            .size(12.5)
                                            .monospace()
                                            .color(TEXT_FAINT),
                                    );
                                },
                            );
                            ui.allocate_ui_with_layout(
                                egui::vec2(55.0, 22.0),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new(theme::fmt1(e.a_ki))
                                            .size(12.5)
                                            .monospace()
                                            .color(TEXT_DIM),
                                    );
                                },
                            );
                            ui.allocate_ui_with_layout(
                                egui::vec2(50.0, 22.0),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new(theme::fmt1(e.ac))
                                            .size(12.5)
                                            .monospace()
                                            .color(color),
                                    );
                                },
                            );
                            ui.allocate_ui_with_layout(
                                egui::vec2(120.0, 12.0),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    let (rect, _) = ui.allocate_exact_size(
                                        egui::vec2(110.0, 6.0),
                                        egui::Sense::hover(),
                                    );
                                    ui.painter().rect_filled(rect, 3.0, theme::SEPARATOR);
                                    let frac = (e.ac / 200.0).clamp(0.0, 1.0) as f32;
                                    let fill = if e.ac < 100.0 { WARNING } else { ACCENT };
                                    let filled = egui::Rect::from_min_size(
                                        rect.min,
                                        egui::vec2(110.0 * frac, 6.0),
                                    );
                                    ui.painter().rect_filled(filled, 3.0, fill);
                                },
                            );
                            ui.end_row();
                        }
                    });
                ui.add_space(6.0);
                theme::faint(
                    ui,
                    "* лимитирующая аминокислота — минимальный скор; подсвечена янтарным",
                );
            });
        });
    }
}

// ── элементы ───────────────────────────────────────────────────────────────

fn primary_button(ui: &mut Ui, text: &str) -> egui::Response {
    let button = egui::Button::new(
        RichText::new(text)
            .size(13.0)
            .strong()
            .color(PRIMARY_TEXT),
    )
    .fill(PRIMARY_BG)
    .corner_radius(RADIUS)
    .min_size(egui::vec2(0.0, 34.0));
    ui.add(button).on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn ghost_button(ui: &mut Ui, text: &str) -> egui::Response {
    let button = egui::Button::new(RichText::new(text).size(13.0).color(TEXT_DIM))
        .frame(false)
        .corner_radius(RADIUS)
        .min_size(egui::vec2(0.0, 34.0));
    ui.add(button).on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn outline_button(ui: &mut Ui, text: &str) -> egui::Response {
    let button = egui::Button::new(RichText::new(text).size(13.0).strong().color(ACCENT_TEXT))
        .frame(true)
        .fill(theme::CARD)
        .stroke(Stroke::new(1.0, ACCENT))
        .corner_radius(RADIUS)
        .min_size(egui::vec2(0.0, 34.0));
    ui.add(button).on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn stat_card(ui: &mut Ui, label: &str, value: &str, unit: &str, hint: &str) {
    egui::Frame::NONE
        .fill(CARD)
        .stroke(Stroke::new(1.0, CARD_BORDER))
        .corner_radius(RADIUS_LG)
        .inner_margin(18)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width().min(360.0));
            ui.horizontal(|ui| {
                ui.label(RichText::new(label).size(11.0).strong().color(TEXT_FAINT));
                ui.label(RichText::new(unit).size(11.0).color(TEXT_FAINT));
            });
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(value)
                        .font(FontId::monospace(38.0))
                        .strong()
                        .color(ACCENT_TEXT),
                );
                ui.vertical(|ui| {
                    ui.add_space(10.0);
                    ui.label(RichText::new(hint).size(11.0).color(TEXT_FAINT));
                });
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state_with_pea() -> AminoState {
        let mut s = AminoState::new();
        s.load_preset(0);
        s
    }

    #[test]
    fn pea_preset_matches_golden() {
        let s = state_with_pea();
        let r = s.result.expect("горох считается");
        assert!((r.kras - 50.9).abs() <= 0.1);
        assert!((r.bc - 49.1).abs() <= 0.1);
    }

    #[test]
    fn invalid_value_clears_result() {
        let mut s = state_with_pea();
        s.mb = "abc".into();
        s.recalc();
        assert!(s.result.is_none(), "устаревший результат не должен оставаться");
        assert!(s.banner.is_some());
    }

    #[test]
    fn comma_decimal_is_accepted() {
        let mut s = state_with_pea();
        s.mb = "20,5".into();
        s.recalc();
        assert!(s.result.is_some());
    }

    #[test]
    fn negative_amount_is_rejected() {
        let mut s = state_with_pea();
        s.amounts[3] = "-1".into();
        s.recalc();
        assert!(s.result.is_none());
        assert!(s.errors.amounts[3].is_some());
    }

    #[test]
    fn history_dedupes_repeats() {
        let mut s = state_with_pea();
        let n = s.history.len();
        s.recalc();
        assert_eq!(s.history.len(), n);
    }
}
