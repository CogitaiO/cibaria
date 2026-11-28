//! Экран рабочей папки: вкладки расчётов, сохранение и общая модель.

use std::path::Path;
use std::time::{Duration, Instant};

use bread_core::{store, Model};
use eframe::egui::{self, Align, Align2, Layout, RichText, Ui};
use workspace_core::{Calculation, DocumentEntry, DocumentKind, Workspace as Folder};

use crate::amino::AminoState;
use crate::bread::BreadState;
use crate::recipes::UserRecipes;
use crate::theme::{self, ACCENT_TEXT, TEXT_FAINT};

pub enum WorkspaceAction {
    None,
    Back,
}

pub enum DocumentState {
    Amino(Box<AminoState>),
    Bread(Box<BreadState>),
}

impl DocumentState {
    fn title(&self) -> String {
        match self {
            Self::Amino(state) => state.title(),
            Self::Bread(state) => state.title(),
        }
    }

    fn kind(&self) -> DocumentKind {
        match self {
            Self::Amino(_) => DocumentKind::Amino,
            Self::Bread(_) => DocumentKind::Bread,
        }
    }

    fn is_dirty(&self) -> bool {
        match self {
            Self::Amino(state) => state.is_dirty(),
            Self::Bread(state) => state.is_dirty(),
        }
    }

    fn mark_clean(&mut self) {
        match self {
            Self::Amino(state) => state.mark_clean(),
            Self::Bread(state) => state.mark_clean(),
        }
    }

    fn status(&self) -> Option<&str> {
        match self {
            Self::Amino(state) => state.status(),
            Self::Bread(state) => state.status(),
        }
    }

    fn calculation(&mut self) -> Result<Calculation, String> {
        match self {
            Self::Amino(state) => Ok(Calculation::Amino(state.document()?)),
            Self::Bread(state) => Ok(Calculation::Bread(state.document_for_workspace()?)),
        }
    }
}

pub struct Document {
    pub entry: DocumentEntry,
    pub state: DocumentState,
}

pub struct WorkspaceState {
    pub folder: Folder,
    pub documents: Vec<Document>,
    pub active: usize,
    pub model: Model,
    pub model_revision: u64,
    status: Option<String>,
    status_at: Option<Instant>,
    error: Option<String>,
    save_error: Option<String>,
    back_pending: bool,
    close_pending: bool,
}

impl WorkspaceState {
    pub fn open(path: &Path) -> Result<Self, String> {
        let folder = Folder::open(path)?;
        let model = store::load_or_create(&folder.model_path()?)?;
        let mut documents = Vec::new();
        for entry in folder.manifest.documents.clone() {
            let document = folder.read_document(&entry).map_err(|error| {
                format!("не удалось открыть «{}»: {error}", entry.title)
            })?;
            let state = match document {
                Calculation::Amino(document) => {
                    let mut state = AminoState::new();
                    state.apply_document(&document)?;
                    DocumentState::Amino(Box::new(state))
                }
                Calculation::Bread(document) => {
                    let mut state = BreadState::with_model(model.clone());
                    state.apply_workspace_document(document)?;
                    DocumentState::Bread(Box::new(state))
                }
            };
            documents.push(Document { entry, state });
        }
        let active = 0;
        Ok(Self {
            folder,
            documents,
            active,
            model,
            model_revision: 0,
            status: None,
            status_at: None,
            error: None,
            save_error: None,
            back_pending: false,
            close_pending: false,
        })
    }

    pub fn save_all(&mut self) -> Result<(), String> {
        for index in 0..self.documents.len() {
            if self.documents[index].state.is_dirty() {
                let title = self.documents[index].state.title();
                self.save_document(index)
                    .map_err(|error| format!("«{title}»: {error}"))?;
            }
        }
        Ok(())
    }

    pub fn active_title(&self) -> Option<String> {
        self.documents
            .get(self.active)
            .map(|document| document.state.title())
    }

    fn save_document(&mut self, index: usize) -> Result<(), String> {
        let calculation = self
            .documents
            .get_mut(index)
            .ok_or_else(|| "Расчёт не найден".to_string())?
            .state
            .calculation()?;
        let title = calculation.title().to_string();
        let id = self.documents[index].entry.id.clone();
        self.folder.write_document(&self.documents[index].entry, &calculation)?;
        self.documents[index].entry.title = title.clone();
        self.documents[index].entry.updated_at = now_secs();
        if let Some(entry) = self
            .folder
            .manifest
            .documents
            .iter_mut()
            .find(|entry| entry.id == id)
        {
            entry.title = title;
            entry.updated_at = now_secs();
        }
        self.folder.manifest.updated_at = now_secs();
        self.folder.save_manifest()?;
        self.documents[index].state.mark_clean();
        self.set_status(format!("Сохранено: {}", self.documents[index].entry.title));
        Ok(())
    }

    fn save_active(&mut self) {
        if let Err(error) = self.save_document(self.active) {
            self.error = Some(error);
        }
    }

    fn new_document(&mut self, kind: DocumentKind) {
        let entry = DocumentEntry::new(kind, kind.label());
        let mut state = match kind {
            DocumentKind::Amino => DocumentState::Amino(Box::new(AminoState::new())),
            DocumentKind::Bread => {
                let mut state = BreadState::with_model(self.model.clone());
                state.set_model_revision(self.model_revision);
                DocumentState::Bread(Box::new(state))
            }
        };
        let base = state.title();
        let mut title = base.clone();
        let mut suffix = 2;
        while self
            .documents
            .iter()
            .any(|document| document.state.title() == title)
        {
            title = format!("{base} ({suffix})");
            suffix += 1;
        }
        match &mut state {
            DocumentState::Amino(state) => state.set_title(title),
            DocumentState::Bread(state) => state.set_title(title),
        }
        let calculation = match state.calculation() {
            Ok(calculation) => calculation,
            Err(error) => {
                self.error = Some(error);
                return;
            }
        };
        let mut entry = entry;
        entry.title = calculation.title().to_string();
        if let Err(error) = self.folder.write_document(&entry, &calculation) {
            self.error = Some(error);
            return;
        }
        if let Err(error) = self.folder.add_document(entry.clone()) {
            self.error = Some(error);
            return;
        }
        state.mark_clean();
        self.documents.push(Document { entry, state });
        self.active = self.documents.len() - 1;
        self.set_status("Расчёт создан");
    }

    fn sync_shared_model(&mut self) {
        let update = match self.documents.get(self.active).map(|document| &document.state) {
            Some(DocumentState::Bread(state)) if state.model_revision() != self.model_revision => {
                Some((state.model_revision(), state.model().clone()))
            }
            _ => None,
        };
        let Some((revision, model)) = update else {
            return;
        };
        self.model = model.clone();
        self.model_revision = revision;
        if let Ok(path) = self.folder.model_path() {
            if let Err(error) = store::save(&path, &model) {
                self.error = Some(format!("Не удалось сохранить модель: {error}"));
                return;
            }
        }

        let mut manifest_changed = false;
        for index in 0..self.documents.len() {
            let (id, calculation) = {
                let document = &mut self.documents[index];
                let id = document.entry.id.clone();
                let DocumentState::Bread(state) = &mut document.state else {
                    continue;
                };
                if index != self.active {
                    state.install_model(&model, revision);
                }
                match state.document_for_workspace() {
                    Ok(document) => (id, Calculation::Bread(document)),
                    Err(error) => {
                        self.error = Some(error);
                        continue;
                    }
                }
            };
            let entry = self.documents[index].entry.clone();
            if let Err(error) = self.folder.write_document(&entry, &calculation) {
                self.error = Some(error);
                continue;
            }
            let title = calculation.title().to_string();
            if let Some(entry) = self
                .folder
                .manifest
                .documents
                .iter_mut()
                .find(|entry| entry.id == id)
            {
                entry.title = title;
                entry.updated_at = now_secs();
                manifest_changed = true;
            }
            self.documents[index].entry.title = calculation.title().to_string();
            self.documents[index].state.mark_clean();
        }
        if manifest_changed {
            self.folder.manifest.updated_at = now_secs();
            if let Err(error) = self.folder.save_manifest() {
                self.error = Some(error);
            }
        }
    }

    fn set_status(&mut self, text: impl Into<String>) {
        self.status = Some(text.into());
        self.status_at = Some(Instant::now());
    }

    fn any_dirty(&self) -> bool {
        self.documents
            .iter()
            .any(|document| document.state.is_dirty())
    }

    fn request_back(&mut self) -> WorkspaceAction {
        if self.any_dirty() {
            self.back_pending = true;
            self.save_error = None;
            WorkspaceAction::None
        } else {
            WorkspaceAction::Back
        }
    }

    pub fn ui(
        &mut self,
        ui: &mut Ui,
        ctx: &egui::Context,
        recipes: &mut UserRecipes,
    ) -> WorkspaceAction {
        if ctx.input(|input| input.viewport().close_requested()) && self.any_dirty() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.close_pending = true;
            self.save_error = None;
        }

        if let Some(at) = self.status_at {
            if at.elapsed() > Duration::from_secs(5) {
                self.status = None;
                self.status_at = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(500));
            }
        }

        let (save, save_report, enter) = ctx.input(|input| {
            (
                input.modifiers.command && input.key_pressed(egui::Key::S),
                input.modifiers.command
                    && input.modifiers.shift
                    && input.key_pressed(egui::Key::S),
                input.key_pressed(egui::Key::Enter),
            )
        });
        if save_report {
            match self.documents.get_mut(self.active).map(|document| &mut document.state) {
                Some(DocumentState::Amino(state)) => state.save_report(ctx),
                Some(DocumentState::Bread(state)) => state.save_txt(ctx),
                None => {}
            }
        } else if save {
            self.save_active();
        } else if enter {
            match self.documents.get_mut(self.active).map(|document| &mut document.state) {
                Some(DocumentState::Amino(state)) => state.recalc(),
                Some(DocumentState::Bread(state)) => state.recalc_from_ui(),
                None => {}
            }
        }

        let mut back = false;
        let mut activate = None;
        let mut new_kind = None;
        let mut save_clicked = false;

        egui::Panel::top("workspace-top")
            .exact_size(96.0)
            .frame(theme::chrome_frame())
            .show(ui, |ui| {
                ui.add_space(3.0);
                ui.horizontal(|ui| {
                    if ui.add(theme::action("← Папки")).clicked() {
                        back = true;
                    }
                    ui.add(
                        egui::Label::new(
                            RichText::new(&self.folder.manifest.name)
                                .size(15.0)
                                .strong()
                                .color(ACCENT_TEXT),
                        )
                        .truncate(),
                    )
                    .on_hover_text(self.folder.root.display().to_string());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.menu_button("+", |ui| {
                            if ui.button("КРАС и БЦ").clicked() {
                                new_kind = Some(DocumentKind::Amino);
                                ui.close();
                            }
                            if ui.button("BreadCalc").clicked() {
                                new_kind = Some(DocumentKind::Bread);
                                ui.close();
                            }
                        });
                        if ui.add(theme::action("Сохранить")).clicked() {
                            save_clicked = true;
                        }
                        ui.menu_button("▾", |ui| {
                            for (index, document) in self.documents.iter().enumerate() {
                                let selected = index == self.active;
                                if ui
                                    .selectable_label(selected, document.state.title())
                                    .clicked()
                                {
                                    activate = Some(index);
                                    ui.close();
                                }
                            }
                        })
                        .response
                        .on_hover_text("Все расчёты папки");
                        theme::theme_menu(ui);
                    });
                });
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    if self.documents.is_empty() {
                        theme::faint(ui, "В папке пока нет расчётов");
                    }
                    for (index, document) in self.documents.iter().enumerate() {
                        let dirty = document.state.is_dirty();
                        let title = if dirty {
                            format!("• {}", document.state.title())
                        } else {
                            document.state.title()
                        };
                        let kind = document.state.kind().label();
                        if theme::choice(ui, 190.0, &title, kind, index == self.active)
                            .clicked()
                        {
                            activate = Some(index);
                        }
                    }
                });
            });

        egui::Panel::bottom("workspace-bottom")
            .exact_size(36.0)
            .frame(theme::chrome_frame())
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    let hint = match self.documents.get(self.active).map(|d| d.state.kind()) {
                        Some(DocumentKind::Amino) => {
                            "Ctrl+S: сохранить расчёт · Ctrl+Shift+S: отчёт · Enter: пересчёт · Tab: переходы"
                        }
                        Some(DocumentKind::Bread) => {
                            "Ctrl+S: сохранить расчёт · Ctrl+Shift+S: отчёт · Enter: пересчёт · Tab: переходы"
                        }
                        None => "Создайте первый расчёт в этой папке",
                    };
                    ui.label(RichText::new(hint).size(11.5).color(TEXT_FAINT));
                    let status = self
                        .status
                        .clone()
                        .or_else(|| self.documents.get(self.active).and_then(|d| d.state.status().map(str::to_string)));
                    if let Some(status) = status {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(RichText::new(status).size(11.5).color(ACCENT_TEXT));
                        });
                    }
                });
            });

        if back {
            if let WorkspaceAction::Back = self.request_back() {
                return WorkspaceAction::Back;
            }
        }
        if let Some(index) = activate {
            self.active = index;
        }
        if save_clicked {
            self.save_active();
            ctx.request_repaint();
        }
        if let Some(kind) = new_kind.take() {
            self.new_document(kind);
            ctx.request_repaint();
        }

        egui::Frame::NONE
            .fill(theme::CANVAS.resolve())
            .inner_margin(0)
            .show(ui, |ui| {
                if self.documents.get(self.active).is_some() {
                    match &mut self.documents[self.active].state {
                        DocumentState::Amino(state) => state.ui(ui, ctx, recipes),
                        DocumentState::Bread(state) => state.ui(ui, ctx, recipes),
                    }
                } else {
                    empty_workspace(ui, &mut new_kind);
                }
            });

        if let Some(kind) = new_kind.take() {
            self.new_document(kind);
            ctx.request_repaint();
        }
        let model_revision = self.model_revision;
        self.sync_shared_model();
        if self.model_revision != model_revision {
            ctx.request_repaint();
        }

        if self.back_pending || self.close_pending {
            let mut save_and_leave = false;
            let mut discard_and_leave = false;
            let mut cancel = false;
            let closing = self.close_pending;
            egui::Window::new("Несохранённые расчёты")
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.set_max_width(460.0);
                    ui.label("В папке есть несохранённые изменения.");
                    if let Some(error) = &self.save_error {
                        ui.add_space(8.0);
                        theme::error_banner(ui, error);
                        ui.add_space(2.0);
                        theme::faint(
                            ui,
                            "Исправьте подсвеченные поля или выйдите без сохранения.",
                        );
                    }
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if ui.add(theme::primary("Сохранить и выйти")).clicked() {
                            save_and_leave = true;
                        }
                        if ui.add(theme::danger_outline("Выйти без сохранения")).clicked() {
                            discard_and_leave = true;
                        }
                        if ui.add(theme::action("Отмена")).clicked() {
                            cancel = true;
                        }
                    });
                });
            if save_and_leave {
                match self.save_all() {
                    Ok(()) => {
                        self.save_error = None;
                        self.back_pending = false;
                        self.close_pending = false;
                        if closing {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        } else {
                            return WorkspaceAction::Back;
                        }
                    }
                    Err(error) => self.save_error = Some(error),
                }
            }
            if discard_and_leave {
                // Несохранённые правки отбрасываются: помечаем документы
                // чистыми, чтобы окно не перехватило закрытие повторно.
                for document in &mut self.documents {
                    document.state.mark_clean();
                }
                self.save_error = None;
                self.back_pending = false;
                self.close_pending = false;
                if closing {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                } else {
                    return WorkspaceAction::Back;
                }
            }
            if cancel {
                self.back_pending = false;
                self.close_pending = false;
                self.save_error = None;
            }
        }

        if let Some(error) = self.error.take() {
            self.set_status(error);
        }
        WorkspaceAction::None
    }
}

fn empty_workspace(ui: &mut Ui, new_kind: &mut Option<DocumentKind>) {
    ui.vertical_centered(|ui| {
        ui.add_space(80.0);
        theme::card_frame().show(ui, |ui| {
            ui.set_width(520.0);
            ui.label(RichText::new("В папке пока нет расчётов").size(20.0).strong());
            theme::faint(
                ui,
                "Добавьте расчёт КРАС/БЦ или BreadCalc. Все документы папки сохраняются отдельно.",
            );
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                if ui.add(theme::primary("КРАС и БЦ")).clicked() {
                    *new_kind = Some(DocumentKind::Amino);
                }
                if ui.add(theme::outline("BreadCalc")).clicked() {
                    *new_kind = Some(DocumentKind::Bread);
                }
            });
        });
    });
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;
    use bread_core::default_model;
    use std::path::PathBuf;

    fn temp_dir(tag: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "cibaria-workspace-ui-{tag}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        root
    }

    #[test]
    fn documents_survive_reopen() {
        let root = temp_dir("reopen");
        Folder::init(&root, "Тест", true).unwrap();
        let mut workspace = WorkspaceState::open(&root).unwrap();
        workspace.new_document(DocumentKind::Amino);
        workspace.new_document(DocumentKind::Bread);
        assert_eq!(workspace.documents.len(), 2);
        assert!(workspace.documents.iter().all(|doc| !doc.state.is_dirty()));

        let reopened = WorkspaceState::open(&root).unwrap();
        assert_eq!(reopened.documents.len(), 2);
        assert_eq!(reopened.documents[0].state.kind(), DocumentKind::Amino);
        assert_eq!(reopened.documents[1].state.kind(), DocumentKind::Bread);
        assert_eq!(
            reopened.folder.manifest.documents.len(),
            reopened.documents.len()
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn shared_model_propagates_and_survives_reopen() {
        let root = temp_dir("shared-model");
        Folder::init(&root, "Модель", true).unwrap();
        let mut workspace = WorkspaceState::open(&root).unwrap();
        workspace.new_document(DocumentKind::Bread);
        workspace.new_document(DocumentKind::Bread);
        assert_ne!(
            workspace.documents[0].state.title(),
            workspace.documents[1].state.title()
        );
        workspace.active = 0;

        let model = default_model().with_param(
            bread_core::Param {
                id: "Kz".into(),
                title: "Запас".into(),
                unit: String::new(),
                note: "тест".into(),
                value: 1.25,
            },
            "",
        );
        let DocumentState::Bread(active) = &mut workspace.documents[0].state else {
            panic!("ожидался BreadCalc");
        };
        active.apply_model(model);
        workspace.sync_shared_model();
        assert!(workspace.model.find_param("Kz").is_some());

        let reopened = WorkspaceState::open(&root).unwrap();
        assert!(reopened.model.find_param("Kz").is_some());
        for document in &reopened.documents {
            let DocumentState::Bread(state) = &document.state else {
                continue;
            };
            assert!(state.model().find_param("Kz").is_some());
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn save_all_reports_invalid_document() {
        let root = temp_dir("invalid-save");
        Folder::init(&root, "Ошибка", true).unwrap();
        let mut workspace = WorkspaceState::open(&root).unwrap();
        workspace.new_document(DocumentKind::Amino);
        let DocumentState::Amino(state) = &mut workspace.documents[0].state else {
            panic!("ожидался КРАС/БЦ");
        };
        state.set_title("");
        assert!(workspace.documents[0].state.is_dirty());
        let error = workspace.save_all().unwrap_err();
        assert!(error.contains("Укажите название"), "{error}");
        assert!(workspace.documents[0].state.is_dirty());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn model_install_updates_parameters_and_revision() {
        let mut state = BreadState::with_model(default_model());
        assert_eq!(state.model_revision(), 0);
        let model = default_model().with_param(
            bread_core::Param {
                id: "Kz".into(),
                title: "Запас".into(),
                unit: String::new(),
                note: "тест".into(),
                value: 1.25,
            },
            "",
        );
        state.install_model(&model, 7);
        assert_eq!(state.model_revision(), 7);
        assert!(state.model().find_param("Kz").is_some());
        assert!(state.is_dirty());
    }
}
