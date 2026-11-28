//! Лабораторные расчёты: новый интерфейс на egui/eframe.
//!
//! Оболочка: верхняя панель режимов, нижняя строка состояния, экран работы.
//! Этап 1 — КРАС и БЦ; BreadCalc подключается на этапе 2.

mod amino;
mod theme;

use eframe::egui::{self, RichText};

use theme::{ACCENT_TEXT, CARD, CARD_BORDER, RADIUS_SM, TEXT, TEXT_FAINT};

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 820.0])
            .with_min_inner_size([900.0, 620.0])
            .with_decorations(true)
            .with_title("Лабораторные расчёты"),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "amino-calc",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum Mode {
    Amino,
    Bread,
}

struct App {
    mode: Mode,
    amino: amino::AminoState,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::install(&cc.egui_ctx);
        Self {
            mode: Mode::Amino,
            amino: amino::AminoState::new(),
        }
    }
}

fn tab(ui: &mut egui::Ui, title: &str, subtitle: &str, selected: bool) -> egui::Response {
    let response = ui
        .vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            let name = if selected {
                RichText::new(title).size(14.0).strong().color(TEXT)
            } else {
                RichText::new(title).size(14.0).color(TEXT_FAINT)
            };
            ui.label(name);
            ui.label(RichText::new(subtitle).size(11.0).color(TEXT_FAINT));
        })
        .response;
    let response = response.interact(egui::Sense::click());
    if response.hovered() {
        response.ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let rect = response.rect.expand2(egui::vec2(10.0, 6.0));
    let painter = ui.painter();
    if selected {
        painter.rect(
            rect,
            RADIUS_SM,
            CARD,
            egui::Stroke::new(1.0, CARD_BORDER),
            egui::StrokeKind::Inside,
        );
    } else if response.hovered() {
        painter.rect_filled(rect, RADIUS_SM, theme::HOVER);
    }
    if selected {
        ui.painter().rect_filled(
            egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), 2.0)),
            0.0,
            theme::ACCENT,
        );
    }
    response
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        // Глобальные сочетания клавиш текущего экрана.
        if self.mode == Mode::Amino {
            let (enter, save) = ctx.input(|i| {
                (
                    i.key_pressed(egui::Key::Enter),
                    i.modifiers.command && i.key_pressed(egui::Key::S),
                )
            });
            if save {
                self.amino.save_report();
            }
            if enter {
                self.amino.recalc();
            }
        }

        egui::Panel::top("top-bar")
            .exact_size(52.0)
            .frame(theme::chrome_frame())
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(
                        RichText::new("Лабораторные расчёты")
                            .size(13.0)
                            .strong()
                            .color(ACCENT_TEXT),
                    );
                    ui.label(RichText::new("коллекция работ").size(11.0).color(TEXT_FAINT));
                    ui.add_space(16.0);
                    if tab(ui, "КРАС и БЦ", "Работа 16 · белок сырья", self.mode == Mode::Amino)
                        .clicked()
                    {
                        self.mode = Mode::Amino;
                    }
                    if tab(ui, "BreadCalc", "выход хлеба · (4)–(15)", self.mode == Mode::Bread)
                        .clicked()
                    {
                        self.mode = Mode::Bread;
                    }
                });
            });

        egui::Panel::bottom("bottom-bar")
            .exact_size(36.0)
            .frame(theme::chrome_frame())
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(
                        RichText::new(
                            "Enter — пересчёт · Ctrl+S — сохранить отчёт · Ctrl+V — вставить · Tab — переходы",
                        )
                        .size(11.5)
                        .color(TEXT_FAINT),
                    );
                    if self.mode == Mode::Amino {
                        if let Some(status) = self.amino.status() {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new(status).size(11.5).color(ACCENT_TEXT),
                                    );
                                },
                            );
                        }
                    }
                });
            });

        match self.mode {
            Mode::Amino => self.amino.ui(ui, &ctx),
            Mode::Bread => {
                ui.vertical_centered(|ui| {
                    ui.add_space(120.0);
                    ui.label(
                        RichText::new("BreadCalc")
                            .size(28.0)
                            .strong()
                            .color(TEXT),
                    );
                    ui.label(
                        RichText::new("Перенос режима — этап 2 дорожной карты")
                            .size(14.0)
                            .color(TEXT_FAINT),
                    );
                    ui.label(
                        RichText::new(
                            "Ядро расчёта уже готово: 24 теста и побайтовое совпадение отчётов с Go-версией",
                        )
                        .size(12.0)
                        .color(TEXT_FAINT),
                    );
                });
            }
        }
    }
}
