//! Лабораторные расчёты: интерфейс на egui/eframe.
//!
//! Оболочка: вкладки работ, нижняя строка состояния, экраны модулей.

mod amino;
mod bread;
mod files;
mod theme;

use eframe::egui::{self, Align, Layout, RichText, Ui};

use theme::{ACCENT_TEXT, TEXT_FAINT};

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

impl Mode {
    fn hints(self) -> &'static str {
        match self {
            Mode::Amino => {
                "Enter — пересчёт · Ctrl+S — сохранить отчёт · Ctrl+V — вставить · Tab — переходы"
            }
            Mode::Bread => {
                "Enter — пересчёт · Ctrl+S — сохранить TXT · Ctrl+O — открыть рецептуру · Tab — переходы"
            }
        }
    }
}

struct App {
    mode: Mode,
    amino: amino::AminoState,
    bread: bread::BreadState,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::install(&cc.egui_ctx);
        Self {
            mode: Mode::Amino,
            amino: amino::AminoState::new(),
            bread: bread::BreadState::new(),
        }
    }
}

fn tab(ui: &mut Ui, title: &str, subtitle: &str, selected: bool) -> bool {
    theme::choice(ui, 200.0, title, subtitle, selected).clicked()
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        ui.painter().rect_filled(ui.max_rect(), 0.0, theme::CANVAS);
        let ctx = ui.ctx().clone();

        let (enter, save, open) = ctx.input(|input| {
            (
                input.key_pressed(egui::Key::Enter),
                input.modifiers.command && input.key_pressed(egui::Key::S),
                input.modifiers.command && input.key_pressed(egui::Key::O),
            )
        });
        match self.mode {
            Mode::Amino => {
                if save {
                    self.amino.save_report(&ctx);
                }
                if enter {
                    self.amino.recalc();
                }
            }
            Mode::Bread => {
                if save {
                    self.bread.save_txt(&ctx);
                }
                if open {
                    self.bread.open_recipe(&ctx);
                }
                if enter {
                    self.bread.recalc_from_ui();
                }
            }
        }

        egui::Panel::top("top-bar")
            .exact_size(56.0)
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
                    ui.add_space(14.0);
                    if tab(
                        ui,
                        "КРАС и БЦ",
                        "Работа 16 · белок сырья",
                        self.mode == Mode::Amino,
                    ) {
                        self.mode = Mode::Amino;
                    }
                    if tab(
                        ui,
                        "BreadCalc",
                        "выход хлеба · (4)–(15)",
                        self.mode == Mode::Bread,
                    ) {
                        self.mode = Mode::Bread;
                    }
                });
            });

        egui::Panel::bottom("bottom-bar")
            .exact_size(36.0)
            .frame(theme::chrome_frame())
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(RichText::new(self.mode.hints()).size(11.5).color(TEXT_FAINT));
                    let status = match self.mode {
                        Mode::Amino => self.amino.status(),
                        Mode::Bread => self.bread.status(),
                    };
                    if let Some(status) = status {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(RichText::new(status).size(11.5).color(ACCENT_TEXT));
                        });
                    }
                });
            });

        match self.mode {
            Mode::Amino => self.amino.ui(ui, &ctx),
            Mode::Bread => self.bread.ui(ui, &ctx),
        }
    }
}
