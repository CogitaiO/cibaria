//! Cibaria: расчёты состава и выхода на egui/eframe.
//!
//! Оболочка: вкладки режимов, нижняя строка состояния, экраны модулей.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod amino;
mod bread;
mod files;
mod recipes;
mod theme;

use eframe::egui::{self, vec2, Align, Layout, RichText, Ui};

use theme::{ACCENT_TEXT, TEXT_FAINT};

const WINDOW_WIDTH: f32 = 1280.0;
const WINDOW_HEIGHT: f32 = 820.0;
/// Высота заголовка Adwaita; нужна, чтобы проверить, влезает ли окно в монитор.
const TITLE_BAR_HEIGHT: f32 = 35.0;

/// На Wayland с дробным масштабом winit может создать окно меньше
/// запрошенного (например, 960×600 при 125 %). Второй кадр уже знает размер
/// монитора — тогда просим проектный размер, если он помещается.
fn initial_resize_target(
    pixels_per_point: f32,
    screen: egui::Vec2,
    monitor: Option<egui::Vec2>,
) -> Option<egui::Vec2> {
    let target = vec2(WINDOW_WIDTH, WINDOW_HEIGHT);
    let outer = vec2(target.x, target.y + TITLE_BAR_HEIGHT);
    let monitor_fits = monitor.is_some_and(|m| m.x >= outer.x + 40.0 && m.y >= outer.y + 40.0);
    let window_too_small = screen.x + 1.0 < target.x || screen.y + 1.0 < target.y;
    (pixels_per_point > 1.0 && window_too_small && monitor_fits).then_some(target)
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([WINDOW_WIDTH, WINDOW_HEIGHT])
            .with_min_inner_size([900.0, 620.0])
            .with_decorations(true)
            .with_title("Cibaria"),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "cibaria",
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
                "Enter: пересчёт · Ctrl+S: сохранить отчёт · Ctrl+V: вставить · Tab: переходы"
            }
            Mode::Bread => {
                "Enter: пересчёт · Ctrl+S: сохранить TXT · Ctrl+O: открыть рецептуру · Tab: переходы"
            }
        }
    }
}

struct App {
    mode: Mode,
    amino: amino::AminoState,
    bread: bread::BreadState,
    recipes: recipes::UserRecipes,
    /// На fractional-scale Wayland winit иногда создаёт окно меньше
    /// запрошенного; возвращаем ему проектный размер после первого кадра.
    sized: u8,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::install(&cc.egui_ctx);
        if std::env::var_os("AMINO_DEBUG_VIEWPORT").is_some() {
            eprintln!(
                "viewport ppp={} zoom={} screen={:?} monitor={:?} inner={:?}",
                cc.egui_ctx.pixels_per_point(),
                cc.egui_ctx.zoom_factor(),
                cc.egui_ctx.input(|i| i.raw.screen_rect),
                cc.egui_ctx.input(|i| i.viewport().monitor_size),
                cc.egui_ctx.input(|i| i.viewport().inner_rect),
            );
        }
        Self {
            mode: Mode::Amino,
            amino: amino::AminoState::new(),
            bread: bread::BreadState::new(),
            recipes: recipes::UserRecipes::load(),
            sized: 0,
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
        if self.sized < 3 {
            self.sized += 1;
            let ppp = ctx.pixels_per_point();
            if let Some(screen) = ctx.input(|i| i.raw.screen_rect) {
                if std::env::var_os("AMINO_DEBUG_VIEWPORT").is_some() {
                    eprintln!(
                        "frame {} ppp={ppp} screen={screen:?} monitor={:?}",
                        self.sized,
                        ctx.input(|i| i.viewport().monitor_size)
                    );
                }
                if self.sized >= 2 {
                    let monitor = ctx.input(|i| i.viewport().monitor_size);
                    if let Some(target) = initial_resize_target(ppp, screen.size(), monitor) {
                        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(target));
                    }
                }
            }
            ctx.request_repaint();
        }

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
                        RichText::new("Cibaria")
                            .size(15.0)
                            .strong()
                            .color(ACCENT_TEXT),
                    );
                    ui.label(
                        RichText::new("состав и выход")
                            .size(11.0)
                            .color(TEXT_FAINT),
                    );
                    ui.add_space(14.0);
                    if tab(
                        ui,
                        "КРАС и БЦ",
                        "аминокислотный состав",
                        self.mode == Mode::Amino,
                    ) {
                        self.mode = Mode::Amino;
                    }
                    if tab(
                        ui,
                        "BreadCalc",
                        "выход и потери",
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
                    ui.label(
                        RichText::new(self.mode.hints())
                            .size(11.5)
                            .color(TEXT_FAINT),
                    );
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
            Mode::Amino => self.amino.ui(ui, &ctx, &mut self.recipes),
            Mode::Bread => self.bread.ui(ui, &ctx, &mut self.recipes),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_resize_at_100_percent() {
        assert_eq!(
            initial_resize_target(1.0, vec2(1280.0, 820.0), Some(vec2(1536.0, 960.0))),
            None
        );
    }

    #[test]
    fn resize_at_fractional_scale_when_monitor_fits() {
        assert_eq!(
            initial_resize_target(1.25, vec2(960.0, 600.0), Some(vec2(1536.0, 960.0))),
            Some(vec2(1280.0, 820.0))
        );
    }

    #[test]
    fn no_resize_when_window_already_wide() {
        assert_eq!(
            initial_resize_target(1.25, vec2(1280.0, 820.0), Some(vec2(1536.0, 960.0))),
            None
        );
    }

    #[test]
    fn no_resize_when_monitor_too_small() {
        assert_eq!(
            initial_resize_target(1.25, vec2(960.0, 600.0), Some(vec2(1024.0, 640.0))),
            None
        );
    }
}
