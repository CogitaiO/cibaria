//! Cibaria: лабораторные расчёты на egui/eframe.
//!
//! Оболочка: стартовый экран, рабочая папка, вкладки расчётов и общие
//! компоненты. Состояние расчётов живёт в документах открытой папки.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod about;
mod amino;
mod bread;
mod canvas;
mod files;
mod hub;
mod icons;
mod math;
mod motion;
mod recent;
mod recipes;
mod settings;
mod theme;
mod toast;
mod workspace;

use eframe::egui::{self, vec2, Ui};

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
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([WINDOW_WIDTH, WINDOW_HEIGHT])
        .with_min_inner_size([900.0, 620.0])
        .with_decorations(true)
        .with_title("Cibaria");
    // PNG закоммичен; если его нет или он повреждён — приложение стартует
    // с нативной иконкой, без паники.
    match eframe::icon_data::from_png_bytes(include_bytes!("../../../assets/icon-256.png")) {
        Ok(icon) => viewport = viewport.with_icon(icon),
        Err(error) => eprintln!("Cibaria: не удалось загрузить иконку окна: {error}"),
    }
    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "cibaria",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}

struct App {
    hub: hub::Hub,
    workspace: Option<workspace::WorkspaceState>,
    recipes: recipes::UserRecipes,
    sized: u8,
    last_title: String,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let settings = settings::load();
        theme::set_initial_theme(settings.theme());
        motion::set_enabled(!settings.reduce_motion);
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
            hub: hub::Hub::new(),
            workspace: None,
            recipes: recipes::UserRecipes::load(),
            sized: 0,
            last_title: "Cibaria".to_string(),
        }
    }

    fn set_title(&mut self, ctx: &egui::Context, title: &str) {
        if self.last_title != title {
            self.last_title = title.to_string();
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.to_string()));
        }
    }

    fn open_workspace(&mut self, path: std::path::PathBuf) {
        match workspace::WorkspaceState::open(&path) {
            Ok(workspace) => {
                self.hub.clear_error();
                self.hub.remember(
                    &workspace.folder.root,
                    &workspace.folder.manifest.name,
                    workspace.documents.len(),
                );
                self.workspace = Some(workspace);
            }
            Err(error) => self.hub.set_error(error),
        }
    }

    fn resize_on_fractional_scale(&mut self, ui: &Ui) {
        if self.sized >= 3 {
            return;
        }
        let ctx = ui.ctx().clone();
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
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        ui.painter().rect_filled(ui.max_rect(), 0.0, theme::CANVAS);
        let ctx = ui.ctx().clone();
        self.resize_on_fractional_scale(ui);

        let mut open_path = None;
        if self.workspace.is_some() {
            let action =
                self.workspace
                    .as_mut()
                    .expect("workspace checked")
                    .ui(ui, &ctx, &mut self.recipes);
            if let workspace::WorkspaceAction::Back = action {
                if let Some(workspace) = &self.workspace {
                    self.hub.remember(
                        &workspace.folder.root,
                        &workspace.folder.manifest.name,
                        workspace.documents.len(),
                    );
                }
                self.workspace = None;
                ctx.request_repaint();
            }
        } else {
            if let hub::HubAction::Open(path) = self.hub.ui(ui, &ctx) {
                open_path = Some(path);
            }
        }
        if let Some(path) = open_path {
            self.open_workspace(path);
            ctx.request_repaint();
        }

        let title = match &self.workspace {
            Some(workspace) => match workspace.active_title() {
                Some(document) => {
                    format!("Cibaria · {} · {document}", workspace.folder.manifest.name)
                }
                None => format!("Cibaria · {}", workspace.folder.manifest.name),
            },
            None => "Cibaria".to_string(),
        };
        self.set_title(&ctx, &title);
        toast::ui(&ctx, if self.workspace.is_some() { 46.0 } else { 12.0 });
        about::ui(&ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if let Some(workspace) = &mut self.workspace {
            if let Err(error) = workspace.save_all() {
                eprintln!("Cibaria: не удалось сохранить рабочую папку при выходе: {error}");
            }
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
