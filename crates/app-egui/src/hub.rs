//! Стартовый экран: выбор и создание рабочей папки.

use std::path::{Path, PathBuf};
use std::time::Instant;

use eframe::egui::scroll_area::ScrollBarVisibility;
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Layout, RichText, Sense, Shadow, Stroke, StrokeKind, Ui,
};
use workspace_core::{dir_is_empty, has_manifest, Workspace};

use crate::files::FileTask;
use crate::icons::{self, Icon, IconButton};
use crate::recent::{RecentWorkspace, RecentWorkspaces};
use crate::theme::{
    self, ACCENT, ACCENT_TEXT, CARD, CARD_BORDER, CARD_SHADOW, DANGER, HOVER, TEXT_DIM, TEXT_FAINT,
};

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
    init_opened_at: Instant,
    pending_open: Option<PathBuf>,
    error: Option<String>,
    search_open: bool,
    filter: String,
}

impl Hub {
    pub fn new() -> Self {
        Self {
            recents: RecentWorkspaces::load(),
            pick: None,
            pick_mode: PickMode::Create,
            pending_init: None,
            init_opened_at: Instant::now(),
            pending_open: None,
            error: None,
            search_open: false,
            filter: String::new(),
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
                // Атмосфера живёт под ScrollArea: при прокрутке свет и мотив
                // остаются на месте, а не едут вместе с карточками.
                theme::paint_atmosphere(ui.painter(), ui.max_rect());
                egui::ScrollArea::vertical()
                    .id_salt("hub-scroll")
                    .scroll_bar_visibility(ScrollBarVisibility::VisibleWhenNeeded)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let inner_width = (ui.available_width() - SIDE_MARGIN * 2.0).max(0.0);
                        let content_width = inner_width.min(CONTENT_MAX_WIDTH);
                        ui.add_space(66.0);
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
                .font(theme::display(40.0))
                .color(ACCENT_TEXT),
        );
        ui.add_space(2.0);
        ui.label(
            RichText::new("Расчёты состава и выхода")
                .font(theme::ui(13.0, 500))
                .color(TEXT_FAINT),
        );
        ui.add_space(12.0);
        ui.horizontal_wrapped(|ui| {
            for mode in theme::Mode::ALL {
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(15.0, 15.0), egui::Sense::hover());
                icons::paint(
                    ui.painter(),
                    egui::Rect::from_center_size(rect.center(), egui::vec2(14.0, 14.0)),
                    Icon::from_mode(mode),
                    theme::mode_accent(mode),
                );
                ui.label(
                    RichText::new(mode.label())
                        .font(theme::ui(11.5, 500))
                        .color(theme::mode_text(mode)),
                );
                ui.add_space(6.0);
            }
        });
        theme::faint(
            ui,
            "Анализ сырья открывается внутри рабочей папки, как и другие расчёты.",
        );
        ui.add_space(20.0);
        ui.label(
            RichText::new("Создайте папку или откройте недавнюю.")
                .font(theme::ui(14.0, 400))
                .color(TEXT_DIM),
        );
        ui.add_space(14.0);
        let picking = self.pick.is_some();
        let create_busy = picking && matches!(self.pick_mode, PickMode::Create);
        let open_busy = picking && matches!(self.pick_mode, PickMode::Open);
        if ui
            .add(
                theme::primary(if create_busy {
                    "Выбор папки…"
                } else {
                    "Создать рабочую папку"
                })
                .icon(Icon::Plus)
                .busy(create_busy)
                .enabled(!picking)
                .wide(),
            )
            .clicked()
        {
            self.start_pick(ctx, PickMode::Create);
        }
        ui.add_space(8.0);
        if ui
            .add(
                theme::outline(if open_busy {
                    "Выбор папки…"
                } else {
                    "Открыть папку…"
                })
                .icon(Icon::Folder)
                .busy(open_busy)
                .enabled(!picking)
                .wide(),
            )
            .clicked()
        {
            self.start_pick(ctx, PickMode::Open);
        }
        if let Some(error) = &self.error {
            ui.add_space(12.0);
            theme::error_banner(ui, error);
        }
    }

    fn recent_list(&mut self, ui: &mut Ui, action: &mut HubAction) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Недавние папки").font(theme::display(26.0)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                theme::theme_menu(ui);
                if !self.recents.entries.is_empty() {
                    let toggled = ui
                        .add(
                            IconButton::new(Icon::Search, "Поиск по имени или пути")
                                .selected(self.search_open),
                        )
                        .clicked();
                    if toggled {
                        self.search_open = !self.search_open;
                        if !self.search_open {
                            self.filter.clear();
                        }
                    }
                }
            });
        });
        ui.add_space(8.0);

        if self.recents.entries.is_empty() {
            empty_recents(ui);
            return;
        }

        if self.search_open {
            ui.horizontal(|ui| {
                let response = ui.add(
                    egui::TextEdit::singleline(&mut self.filter)
                        .hint_text("Найти папку по имени или пути…")
                        .desired_width(f32::INFINITY),
                );
                if response.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    self.search_open = false;
                    self.filter.clear();
                }
            });
            ui.add_space(8.0);
        }

        let query = self.filter.trim().to_lowercase();
        let entries: Vec<RecentWorkspace> = self
            .recents
            .entries
            .iter()
            .filter(|entry| {
                query.is_empty()
                    || entry.name.to_lowercase().contains(&query)
                    || entry.path.to_lowercase().contains(&query)
            })
            .cloned()
            .collect();
        if entries.is_empty() {
            theme::card(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.vertical_centered(|ui| {
                    ui.add_space(14.0);
                    theme::faint(ui, "Ничего не найдено. Измените запрос.");
                    ui.add_space(14.0);
                });
            });
            return;
        }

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
            self.init_opened_at = Instant::now();
        }
    }

    fn init_dialog(&mut self, ctx: &egui::Context, action: &mut HubAction) {
        let Some(path) = self.pending_init.clone() else {
            return;
        };
        let progress = theme::overlay_progress(self.init_opened_at);
        if progress < 1.0 {
            ctx.request_repaint();
        }
        let mut init = false;
        let mut cancel = false;
        let modal = egui::Modal::new(egui::Id::unique("hub-init-modal"))
            .frame(theme::modal_frame())
            .backdrop_color(theme::backdrop())
            .show(ctx, |ui| {
                ui.set_width(440.0);
                ui.set_opacity(progress);
                ui.add_space((1.0 - progress) * 8.0);
                ui.label(RichText::new("Новая рабочая папка").font(theme::display(24.0)));
                ui.add_space(10.0);
                if let Some(name) = path.file_name().and_then(|name| name.to_str()) {
                    ui.label(
                        RichText::new(name)
                            .font(theme::ui(15.0, 600))
                            .color(ACCENT_TEXT),
                    );
                }
                ui.add(
                    egui::Label::new(
                        RichText::new(path.display().to_string())
                            .font(theme::mono(11.5, 400))
                            .color(TEXT_FAINT),
                    )
                    .truncate(),
                )
                .on_hover_text(path.display().to_string());
                ui.add_space(8.0);
                if !dir_is_empty(&path).unwrap_or(false) {
                    ui.label(
                        RichText::new("В папке уже есть файлы — они останутся на месте.")
                            .font(theme::ui(12.0, 400))
                            .color(TEXT_FAINT),
                    );
                }
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    if ui
                        .add(theme::primary("Создать папку").icon(Icon::Plus))
                        .clicked()
                    {
                        init = true;
                    }
                    if ui.add(theme::action("Отмена")).clicked() {
                        cancel = true;
                    }
                });
            });
        if modal.should_close() {
            cancel = true;
        }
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
    theme::card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.vertical_centered(|ui| {
            ui.add_space(14.0);
            let (rect, _) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::hover());
            icons::paint(
                ui.painter(),
                egui::Rect::from_center_size(rect.center(), vec2(52.0, 52.0)),
                Icon::Folder,
                ACCENT_TEXT.resolve(),
            );
            ui.add_space(10.0);
            ui.label(RichText::new("Пока нет рабочих папок").font(theme::ui(16.0, 600)));
            ui.add_space(2.0);
            theme::faint(ui, "Создайте первую — она появится здесь.");
            ui.add_space(14.0);
        });
    });
}

/// Одна недавняя папка. Вся строка открывает папку; «×» появляется при
/// наведении, фокусе или наведении на саму кнопку и убирает её только из списка.
fn recent_row(ui: &mut Ui, entry: &RecentWorkspace, width: f32) -> RecentAction {
    let path = PathBuf::from(&entry.path);
    let missing = !has_manifest(&path);
    let (rect, row) = ui.allocate_exact_size(vec2(width, RECENT_ROW_HEIGHT), Sense::click());
    let remove_rect =
        egui::Rect::from_center_size(pos2(rect.right() - 28.0, rect.center().y), vec2(28.0, 28.0));
    let remove_id = row.id.with("remove");
    let show_remove =
        row.hovered() || row.has_focus() || ui.memory(|memory| memory.has_focus(remove_id));
    let remove = if show_remove {
        ui.interact(remove_rect, remove_id, Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("Убрать из недавних")
    } else {
        row.clone()
    };

    let hovered = row.hovered() || remove.hovered() || row.has_focus() || remove.has_focus();
    let hover_t = ui.ctx().animate_bool_with_time(
        row.id.with("hover"),
        hovered,
        crate::motion::duration(crate::motion::HOVER),
    );
    let painter = ui.painter();
    painter.add(
        Shadow {
            offset: [0, 2],
            blur: 8,
            spread: 0,
            color: CARD_SHADOW.resolve(),
        }
        .as_shape(rect, theme::RADIUS_LG),
    );
    painter.rect(
        rect,
        theme::RADIUS_LG,
        theme::lerp_color(CARD.resolve(), HOVER.resolve(), hover_t),
        Stroke::new(
            1.0,
            if row.has_focus() || row.hovered() {
                ACCENT.resolve()
            } else {
                CARD_BORDER.resolve()
            },
        ),
        StrokeKind::Inside,
    );
    theme::paint_card_depth(painter, rect);

    let pad = 15.0;
    let icon_rect = egui::Rect::from_center_size(
        pos2(rect.left() + pad + 11.0, rect.center().y),
        vec2(20.0, 20.0),
    );
    icons::paint(
        painter,
        icon_rect,
        Icon::Folder,
        if missing {
            TEXT_FAINT.resolve()
        } else {
            ACCENT_TEXT.resolve()
        },
    );
    let text_left = rect.left() + pad + 34.0;
    let text_width = (rect.right() - text_left - 46.0).max(80.0);
    let name_color = if missing { TEXT_FAINT } else { ACCENT_TEXT };
    let name_rect =
        egui::Rect::from_min_size(pos2(text_left, rect.top() + 13.0), vec2(text_width, 21.0));
    let name_elided = theme::paint_line(
        painter,
        name_rect,
        &entry.name,
        theme::ui(15.5, 500),
        name_color,
        Align2::LEFT_CENTER,
    );
    let path_rect =
        egui::Rect::from_min_size(pos2(text_left, rect.top() + 36.0), vec2(text_width, 15.0));
    let path_elided = theme::paint_line(
        painter,
        path_rect,
        &entry.path,
        theme::mono(11.0, 400),
        TEXT_FAINT,
        Align2::LEFT_CENTER,
    );
    let note = if missing {
        "папка не найдена".to_string()
    } else {
        format!("{} {}", entry.documents, documents_word(entry.documents))
    };
    let note_rect =
        egui::Rect::from_min_size(pos2(text_left, rect.top() + 53.0), vec2(text_width, 15.0));
    let note_elided = theme::paint_line(
        painter,
        note_rect,
        &note,
        theme::ui(11.5, 400),
        if missing { DANGER } else { TEXT_FAINT },
        Align2::LEFT_CENTER,
    );

    if hovered {
        let active = remove.hovered() || remove.has_focus();
        if active {
            painter.rect(
                remove_rect,
                theme::RADIUS_SM,
                theme::DANGER_BG,
                Stroke::new(1.0, theme::DANGER.resolve()),
                StrokeKind::Inside,
            );
        }
        icons::paint(
            painter,
            egui::Rect::from_center_size(remove_rect.center(), vec2(16.0, 16.0)),
            Icon::Close,
            if active {
                DANGER.resolve()
            } else {
                TEXT_FAINT.resolve()
            },
        );
    } else {
        icons::paint(
            painter,
            egui::Rect::from_center_size(
                pos2(rect.right() - 28.0, rect.center().y),
                vec2(16.0, 16.0),
            ),
            Icon::ChevronRight,
            ACCENT_TEXT.resolve(),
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
    if show_remove && remove.clicked() {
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
