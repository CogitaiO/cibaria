//! Стартовый экран: выбор и создание рабочей папки.

use std::path::{Path, PathBuf};

use eframe::egui::scroll_area::ScrollBarVisibility;
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, FontId, Layout, RichText, Sense, Stroke, StrokeKind,
    Ui,
};
use workspace_core::{dir_is_empty, has_manifest, Workspace};

use crate::files::FileTask;
use crate::recent::{RecentWorkspace, RecentWorkspaces};
use crate::theme::{self, ACCENT_TEXT, CARD, CARD_BORDER, DANGER, HOVER, TEXT_FAINT};

const CONTENT_MAX_WIDTH: f32 = 1000.0;
const SIDE_MARGIN: f32 = 40.0;
const RECENT_ROW_HEIGHT: f32 = 86.0;
const RECENT_GAP: f32 = 8.0;

pub enum HubAction {
    None,
    Open(PathBuf),
}

#[derive(Clone, Copy)]
enum PickMode {
    Create,
    Open,
}

pub struct Hub {
    recents: RecentWorkspaces,
    pick: Option<FileTask<PathBuf>>,
    pick_mode: PickMode,
    pending_init: Option<PathBuf>,
    pending_open: Option<PathBuf>,
    error: Option<String>,
}

impl Hub {
    pub fn new() -> Self {
        Self {
            recents: RecentWorkspaces::load(),
            pick: None,
            pick_mode: PickMode::Create,
            pending_init: None,
            pending_open: None,
            error: None,
        }
    }

    pub fn set_error(&mut self, error: impl Into<String>) {
        self.error = Some(error.into());
    }

    pub fn clear_error(&mut self) {
        self.error = None;
    }

    pub fn remember(&mut self, path: &Path, name: &str, documents: usize) {
        self.recents.touch(path, name, documents);
    }

    pub fn ui(&mut self, ui: &mut Ui, ctx: &egui::Context) -> HubAction {
        self.poll_pick(ctx);
        let mut action = self
            .pending_open
            .take()
            .map(HubAction::Open)
            .unwrap_or(HubAction::None);

        egui::Frame::NONE
            .fill(theme::CANVAS.resolve())
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("hub-scroll")
                    .scroll_bar_visibility(ScrollBarVisibility::VisibleWhenNeeded)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let inner_width = (ui.available_width() - SIDE_MARGIN * 2.0).max(0.0);
                        let content_width = inner_width.min(CONTENT_MAX_WIDTH);
                        ui.add_space(72.0);
                        ui.horizontal(|ui| {
                            ui.add_space(
                                SIDE_MARGIN + (inner_width - content_width).max(0.0) * 0.5,
                            );
                            ui.vertical(|ui| {
                                ui.set_width(content_width);
                                self.content(ui, ctx, &mut action);
                            });
                        });
                        ui.add_space(32.0);
                    });
            });

        if self.pending_init.is_some() {
            self.init_dialog(ctx, &mut action);
        }
        action
    }

    fn content(&mut self, ui: &mut Ui, ctx: &egui::Context, action: &mut HubAction) {
        let width = ui.available_width();
        if width >= 760.0 {
            let left_width = (width * 0.36).clamp(300.0, 380.0);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(left_width);
                    self.intro(ui, ctx);
                });
                ui.add_space(38.0);
                ui.vertical(|ui| {
                    let right_width = ui.available_width();
                    ui.set_width(right_width);
                    self.recent_list(ui, action);
                });
            });
        } else {
            self.intro(ui, ctx);
            ui.add_space(28.0);
            self.recent_list(ui, action);
        }
    }

    fn intro(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        ui.add_space(2.0);
        ui.label(
            RichText::new("Cibaria")
                .size(34.0)
                .strong()
                .color(ACCENT_TEXT),
        );
        ui.add_space(1.0);
        ui.label(
            RichText::new("Расчёты состава и выхода")
                .size(13.0)
                .color(TEXT_FAINT),
        );
        ui.add_space(28.0);
        ui.label(
            RichText::new("Создайте папку или откройте недавнюю.")
                .size(14.0)
                .color(theme::TEXT_DIM),
        );
        ui.add_space(14.0);
        if ui
            .add(theme::primary("Создать рабочую папку").wide())
            .clicked()
        {
            self.start_pick(ctx, PickMode::Create);
        }
        ui.add_space(8.0);
        if ui.add(theme::outline("Открыть папку…").wide()).clicked() {
            self.start_pick(ctx, PickMode::Open);
        }
        if self.pick.is_some() {
            ui.add_space(8.0);
            theme::faint(ui, "Выбор папки…");
        }
        if let Some(error) = &self.error {
            ui.add_space(12.0);
            theme::error_banner(ui, error);
        }
    }

    fn recent_list(&mut self, ui: &mut Ui, action: &mut HubAction) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Недавние папки").size(18.0).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                theme::theme_menu(ui);
            });
        });
        ui.add_space(8.0);

        if self.recents.entries.is_empty() {
            empty_recents(ui);
            return;
        }

        let entries = self.recents.entries.clone();
        let width = ui.available_width();
        let mut remove = None;
        let mut open = None;
        for entry in &entries {
            match recent_row(ui, entry, width) {
                RecentAction::Open(path) => open = Some(path),
                RecentAction::Remove(path) => remove = Some(path),
                RecentAction::None => {}
            }
            ui.add_space(RECENT_GAP);
        }
        if let Some(path) = open {
            *action = self.open_action(path);
        }
        if let Some(path) = remove {
            self.recents.remove(&path);
        }
    }

    fn start_pick(&mut self, ctx: &egui::Context, mode: PickMode) {
        if self.pick.is_some() {
            return;
        }
        let title = match mode {
            PickMode::Create => "Новая папка",
            PickMode::Open => "Открыть папку",
        };
        let task = FileTask::spawn(ctx, move || {
            let folder = rfd::FileDialog::new().set_title(title).pick_folder();
            Ok(folder)
        });
        match task {
            Ok(task) => {
                self.pick = Some(task);
                self.pick_mode = mode;
            }
            Err(error) => self.error = Some(error),
        }
    }

    fn poll_pick(&mut self, _ctx: &egui::Context) {
        let Some(result) = FileTask::take_finished(&mut self.pick) else {
            return;
        };
        match result {
            Ok(Some(path)) => match self.pick_mode {
                PickMode::Create => self.prepare_create(path),
                PickMode::Open => {
                    if has_manifest(&path) {
                        self.error = None;
                        self.pending_open = Some(path);
                    } else {
                        self.error = Some(format!(
                            "В папке «{}» нет данных Cibaria. Создайте там новую рабочую папку.",
                            path.display()
                        ));
                    }
                }
            },
            Ok(None) => {}
            Err(error) => self.error = Some(error),
        }
    }

    fn prepare_create(&mut self, path: PathBuf) {
        if has_manifest(&path) {
            self.error = None;
            self.pending_open = Some(path);
        } else {
            self.error = None;
            self.pending_init = Some(path);
        }
    }

    fn init_dialog(&mut self, ctx: &egui::Context, action: &mut HubAction) {
        let Some(path) = self.pending_init.clone() else {
            return;
        };
        let mut init = false;
        let mut cancel = false;
        egui::Window::new("Новая рабочая папка")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label("Папка:");
                ui.label(RichText::new(path.display().to_string()).strong());
                ui.add_space(8.0);
                if !dir_is_empty(&path).unwrap_or(false) {
                    ui.label(
                        RichText::new("В папке уже есть файлы — они останутся на месте.")
                            .color(TEXT_FAINT),
                    );
                }
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if ui.add(theme::primary("Создать папку")).clicked() {
                        init = true;
                    }
                    if ui.add(theme::action("Отмена")).clicked() {
                        cancel = true;
                    }
                });
            });
        if init {
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("Рабочая папка");
            match Workspace::init(&path, name, true) {
                Ok(_) => {
                    self.pending_init = None;
                    *action = self.open_action(path);
                }
                Err(error) => {
                    self.pending_init = None;
                    self.error = Some(error);
                }
            }
        }
        if cancel {
            self.pending_init = None;
        }
    }

    fn open_action(&self, path: PathBuf) -> HubAction {
        HubAction::Open(path)
    }
}

enum RecentAction {
    None,
    Open(PathBuf),
    Remove(PathBuf),
}

fn empty_recents(ui: &mut Ui) {
    theme::card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.vertical_centered(|ui| {
            ui.add_space(12.0);
            let (rect, _) = ui.allocate_exact_size(vec2(78.0, 56.0), Sense::hover());
            paint_folder(ui.painter(), rect);
            ui.add_space(10.0);
            ui.label(RichText::new("Пока нет рабочих папок").size(16.0).strong());
            ui.add_space(2.0);
            theme::faint(ui, "Создайте первую — она появится здесь.");
            ui.add_space(12.0);
        });
    });
}

fn paint_folder(painter: &egui::Painter, rect: egui::Rect) {
    let line = Color32::from_rgba_unmultiplied(0xBE, 0xC8, 0xFC, 150);
    let fill = Color32::from_rgba_unmultiplied(0x8A, 0x9A, 0xE8, 28);
    let tab =
        egui::Rect::from_min_size(pos2(rect.left() + 5.0, rect.top() + 7.0), vec2(28.0, 18.0));
    let body = egui::Rect::from_min_size(
        pos2(rect.left() + 5.0, rect.top() + 17.0),
        vec2(rect.width() - 10.0, rect.height() - 19.0),
    );
    painter.rect(tab, 4.0, fill, Stroke::new(1.5, line), StrokeKind::Inside);
    painter.rect(
        body,
        7.0,
        theme::CARD,
        Stroke::new(1.5, line),
        StrokeKind::Inside,
    );
    let center = body.center();
    painter.line_segment(
        [
            pos2(center.x - 9.0, center.y),
            pos2(center.x + 9.0, center.y),
        ],
        Stroke::new(1.5, line),
    );
    painter.line_segment(
        [
            pos2(center.x, center.y - 9.0),
            pos2(center.x, center.y + 9.0),
        ],
        Stroke::new(1.5, line),
    );
}

/// Одна недавняя папка. Вся строка открывает папку; «×» появляется при
/// наведении и убирает её только из списка.
fn recent_row(ui: &mut Ui, entry: &RecentWorkspace, width: f32) -> RecentAction {
    let path = PathBuf::from(&entry.path);
    let missing = !has_manifest(&path);
    let (rect, row) = ui.allocate_exact_size(vec2(width, RECENT_ROW_HEIGHT), Sense::click());
    let remove_rect =
        egui::Rect::from_center_size(pos2(rect.right() - 27.0, rect.center().y), vec2(26.0, 26.0));
    let remove = ui
        .interact(remove_rect, row.id.with("remove"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("Убрать из недавних");

    let hovered = row.hovered() || remove.hovered();
    let painter = ui.painter();
    painter.rect(
        rect,
        theme::RADIUS_LG,
        if hovered { HOVER } else { CARD },
        Stroke::new(1.0, if hovered { theme::ACCENT } else { CARD_BORDER }),
        StrokeKind::Inside,
    );

    let pad = 16.0;
    let text_width = (rect.width() - pad * 2.0 - 42.0).max(80.0);
    let name_color = if missing { TEXT_FAINT } else { ACCENT_TEXT };
    let name_rect = egui::Rect::from_min_size(
        pos2(rect.left() + pad, rect.top() + 14.0),
        vec2(text_width, 21.0),
    );
    let name_elided = theme::paint_line(
        painter,
        name_rect,
        &entry.name,
        FontId::proportional(15.5),
        name_color,
        Align2::LEFT_CENTER,
    );
    let path_rect = egui::Rect::from_min_size(
        pos2(rect.left() + pad, rect.top() + 37.0),
        vec2(text_width, 15.0),
    );
    let path_elided = theme::paint_line(
        painter,
        path_rect,
        &entry.path,
        FontId::proportional(11.5),
        TEXT_FAINT,
        Align2::LEFT_CENTER,
    );
    let note = if missing {
        "папка не найдена".to_string()
    } else {
        format!("{} {}", entry.documents, documents_word(entry.documents))
    };
    let note_rect = egui::Rect::from_min_size(
        pos2(rect.left() + pad, rect.top() + 54.0),
        vec2(text_width, 15.0),
    );
    let note_elided = theme::paint_line(
        painter,
        note_rect,
        &note,
        FontId::proportional(11.5),
        if missing { DANGER } else { TEXT_FAINT },
        Align2::LEFT_CENTER,
    );

    if hovered {
        let color = if remove.hovered() { DANGER } else { TEXT_FAINT };
        if remove.hovered() {
            painter.rect(
                remove_rect,
                theme::RADIUS_SM,
                theme::DANGER_BG,
                Stroke::NONE,
                StrokeKind::Inside,
            );
        }
        theme::paint_line(
            painter,
            remove_rect,
            "×",
            FontId::proportional(16.0),
            color,
            Align2::CENTER_CENTER,
        );
    } else {
        let chevron_rect = egui::Rect::from_center_size(
            pos2(rect.right() - 27.0, rect.center().y),
            vec2(26.0, 26.0),
        );
        theme::paint_line(
            painter,
            chevron_rect,
            "›",
            FontId::proportional(22.0),
            ACCENT_TEXT,
            Align2::CENTER_CENTER,
        );
    }

    let row = if missing {
        row
    } else {
        row.on_hover_cursor(egui::CursorIcon::PointingHand)
    };
    let row = if name_elided || path_elided || note_elided {
        row.on_hover_text(format!("{}\n{}", entry.name, entry.path))
    } else {
        row
    };
    if remove.clicked() {
        return RecentAction::Remove(path);
    }
    if !missing && row.clicked() {
        return RecentAction::Open(path);
    }
    RecentAction::None
}

fn documents_word(count: usize) -> &'static str {
    let tail = count % 100;
    if (11..=14).contains(&tail) {
        return "расчётов";
    }
    match count % 10 {
        1 => "расчёт",
        2..=4 => "расчёта",
        _ => "расчётов",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn documents_plural_follows_russian_rules() {
        assert_eq!(documents_word(1), "расчёт");
        assert_eq!(documents_word(2), "расчёта");
        assert_eq!(documents_word(4), "расчёта");
        assert_eq!(documents_word(5), "расчётов");
        assert_eq!(documents_word(11), "расчётов");
        assert_eq!(documents_word(12), "расчётов");
        assert_eq!(documents_word(21), "расчёт");
        assert_eq!(documents_word(22), "расчёта");
        assert_eq!(documents_word(25), "расчётов");
    }
}
