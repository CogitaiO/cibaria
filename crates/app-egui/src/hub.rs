//! Стартовый экран: выбор и создание рабочей папки.

use std::path::{Path, PathBuf};

use eframe::egui::scroll_area::ScrollBarVisibility;
use eframe::egui::{self, Align, Align2, Layout, RichText, Ui};
use workspace_core::{dir_is_empty, has_manifest, Workspace};

use crate::files::FileTask;
use crate::recent::RecentWorkspaces;
use crate::theme::{self, ACCENT_TEXT, DANGER, TEXT_FAINT};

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
            .fill(theme::CANVAS)
            .inner_margin(40)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("hub-scroll")
                    .scroll_bar_visibility(ScrollBarVisibility::VisibleWhenNeeded)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let width = ui.available_width().min(1080.0);
                        ui.horizontal(|ui| {
                            let left = ((ui.available_width() - width) * 0.5).max(0.0);
                            ui.add_space(left);
                            ui.vertical(|ui| {
                                ui.set_width(width);
                                self.header(ui);
                                ui.add_space(22.0);
                                self.actions(ui, ctx);
                                ui.add_space(12.0);
                                if let Some(error) = &self.error {
                                    error_banner(ui, error);
                                }
                                ui.add_space(26.0);
                                self.recent_list(ui, &mut action);
                                ui.add_space(24.0);
                                theme::faint(
                                    ui,
                                    "Рабочая папка — обычный каталог с манифестом и отдельными файлами расчётов. Её можно скопировать, заархивировать или держать в облаке.",
                                );
                            });
                        });
                    });
            });

        if self.pending_init.is_some() {
            self.init_dialog(ctx, &mut action);
        }
        action
    }

    fn header(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Cibaria").size(30.0).strong().color(ACCENT_TEXT));
            ui.add_space(10.0);
            ui.label(RichText::new("рабочие папки").size(12.0).color(TEXT_FAINT));
        });
        ui.add_space(8.0);
        ui.label(RichText::new("Расчёты, которые не смешиваются").size(26.0).strong());
        theme::faint(
            ui,
            "Создайте папку для одной работы. Внутри можно открыть несколько независимых расчётов: состав, выход, потери.",
        );
    }

    fn actions(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        ui.horizontal(|ui| {
            if ui.add(theme::primary("Создать рабочую папку")).clicked() {
                self.start_pick(ctx, PickMode::Create);
            }
            if ui.add(theme::outline("Открыть папку…")).clicked() {
                self.start_pick(ctx, PickMode::Open);
            }
            if self.pick.is_some() {
                theme::faint(ui, "Выбор папки…");
            }
        });
    }

    fn recent_list(&mut self, ui: &mut Ui, action: &mut HubAction) {
        ui.horizontal(|ui| {
            theme::section_title(ui, "Недавние папки");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                theme::faint(ui, "последние открытые");
            });
        });
        ui.add_space(8.0);
        if self.recents.entries.is_empty() {
            theme::card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("Пока нет ни одной папки").size(16.0));
                theme::faint(ui, "Начните с кнопки «Создать рабочую папку».");
            });
            return;
        }

        let mut remove = None;
        let mut open = None;
        let entries = self.recents.entries.clone();
        let card_width = ((ui.available_width() - 12.0) * 0.5).clamp(280.0, 520.0);
        ui.horizontal_wrapped(|ui| {
            for entry in entries {
                let path = PathBuf::from(&entry.path);
                let missing = !has_manifest(&path);
                theme::card_frame().show(ui, |ui| {
                    ui.set_width(card_width);
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(&entry.name)
                                    .size(16.0)
                                    .strong()
                                    .color(if missing { TEXT_FAINT } else { ACCENT_TEXT }),
                            );
                            let path_label = ui.add(
                                egui::Label::new(
                                    RichText::new(&entry.path).size(11.0).color(TEXT_FAINT),
                                )
                                .truncate(),
                            );
                            path_label.on_hover_text(&entry.path);
                            let note = if missing {
                                "папка не найдена".to_string()
                            } else {
                                format!("{} {}", entry.documents, documents_word(entry.documents))
                            };
                            ui.label(
                                RichText::new(note)
                                    .size(11.5)
                                    .color(if missing { DANGER } else { TEXT_FAINT }),
                            );
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add(theme::action("Убрать"))
                                .on_hover_text("Убрать из недавних, не удаляя папку")
                                .clicked()
                            {
                                remove = Some(path.clone());
                            }
                            if !missing && ui.add(theme::outline("Открыть")).clicked() {
                                open = Some(path.clone());
                            }
                        });
                    });
                });
                ui.add_space(12.0);
            }
        });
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
                            "В папке «{}» нет cibaria-workspace.json",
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
            return;
        }
        match dir_is_empty(&path) {
            Ok(true) => {
                self.error = None;
                self.pending_init = Some(path);
            }
            Ok(false) => {
                self.error = None;
                self.pending_init = Some(path);
            }
            Err(error) => self.error = Some(error),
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
                    ui.label(RichText::new("В папке уже есть файлы. Они не будут удалены.").color(TEXT_FAINT));
                }
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if ui.add(theme::primary("Инициализировать")).clicked() {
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

fn error_banner(ui: &mut Ui, error: &str) {
    egui::Frame::NONE
        .fill(theme::DANGER_BG)
        .corner_radius(theme::RADIUS_SM)
        .inner_margin(10)
        .show(ui, |ui| {
            ui.label(RichText::new(error).size(12.5).color(DANGER));
        });
}
