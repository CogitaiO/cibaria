//! Экран рабочей папки: вкладки расчётов, сохранение и общая модель.

use std::path::Path;
use std::time::Instant;

use bread_core::{store, Model};
use eframe::egui::{self, Align, Color32, Layout, RichText, Ui};
use workspace_core::{Calculation, DocumentEntry, DocumentKind, Workspace as Folder};

use crate::amino::AminoState;
use crate::bread::BreadState;
use crate::icons::{self, Icon};
use crate::motion;
use crate::recipes::UserRecipes;
use crate::theme::{self, Mode, ACCENT_TEXT, DANGER, TEXT_DIM, TEXT_FAINT, WARNING};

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

    fn mode(&self) -> Mode {
        match self {
            Self::Amino(_) => Mode::Amino,
            Self::Bread(_) => Mode::Bread,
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

struct TabClose {
    index: usize,
    error: Option<String>,
    opened_at: Instant,
}

pub struct WorkspaceState {
    pub folder: Folder,
    pub documents: Vec<Document>,
    pub active: usize,
    pub model: Model,
    pub model_revision: u64,
    error: Option<String>,
    save_error: Option<String>,
    back_pending: bool,
    close_pending: bool,
    exit_opened_at: Instant,
    tab_close: Option<TabClose>,
    open_modal: bool,
    open_modal_at: Instant,
    rename_pending: bool,
    rename_opened_at: Instant,
    rename_name: String,
    rename_focus: bool,
    rename_error: Option<String>,
}

impl WorkspaceState {
    pub fn open(path: &Path) -> Result<Self, String> {
        let folder = Folder::open(path)?;
        let model = store::load_or_create(&folder.model_path()?)?;
        let mut documents = Vec::new();
        for entry in folder.manifest.documents.clone() {
            let document = folder
                .read_document(&entry)
                .map_err(|error| format!("не удалось открыть «{}»: {error}", entry.title))?;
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
            error: None,
            save_error: None,
            back_pending: false,
            close_pending: false,
            exit_opened_at: Instant::now(),
            tab_close: None,
            open_modal: false,
            open_modal_at: Instant::now(),
            rename_pending: false,
            rename_opened_at: Instant::now(),
            rename_name: String::new(),
            rename_focus: false,
            rename_error: None,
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
        self.folder
            .write_document(&self.documents[index].entry, &calculation)?;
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
        Ok(())
    }

    fn save_active(&mut self, ctx: &egui::Context) {
        match self.save_document(self.active) {
            Ok(()) => {
                crate::toast::success(ctx, "Сохранено");
                self.error = None;
            }
            Err(error) => self.report_error(ctx, error),
        }
    }

    fn report_error(&mut self, ctx: &egui::Context, error: impl Into<String>) {
        let error = error.into();
        crate::toast::error(ctx, error.clone());
        self.error = Some(error);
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
            || self
                .folder
                .manifest
                .documents
                .iter()
                .any(|entry| entry.title == title)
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
    }

    fn sync_shared_model(&mut self) {
        let update = match self
            .documents
            .get(self.active)
            .map(|document| &document.state)
        {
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
        if let Err(error) = self.refresh_closed_bread_documents() {
            self.error = Some(error);
        }
    }

    /// Закрытая вкладка BreadCalc остаётся в папке. Если общая модель
    /// изменилась, дополняем её файл новыми параметрами и группами, чтобы
    /// расчёт можно было открыть снова без потери старых значений.
    fn refresh_closed_bread_documents(&mut self) -> Result<(), String> {
        use std::collections::HashSet;
        let open: HashSet<String> = self
            .documents
            .iter()
            .map(|document| document.entry.id.clone())
            .collect();
        let param_ids: HashSet<String> = self
            .model
            .params
            .iter()
            .map(|param| param.id.clone())
            .collect();
        let group_ids: HashSet<String> = self.model.groups().into_iter().collect();
        let entries = self.folder.manifest.documents.clone();
        for entry in entries {
            if entry.kind != DocumentKind::Bread || open.contains(&entry.id) {
                continue;
            }
            let Calculation::Bread(mut document) = self.folder.read_document(&entry)? else {
                continue;
            };
            let mut changed = false;
            for param in &self.model.params {
                if !document.parameters.contains_key(&param.id) {
                    document.parameters.insert(param.id.clone(), param.value);
                    changed = true;
                }
            }
            let before = document.parameters.len();
            document.parameters.retain(|id, _| param_ids.contains(id));
            changed |= document.parameters.len() != before;
            for group in self.model.groups() {
                if !document.groups.contains_key(&group) {
                    document.groups.insert(group, false);
                    changed = true;
                }
            }
            let before = document.groups.len();
            document.groups.retain(|group, _| group_ids.contains(group));
            changed |= document.groups.len() != before;
            if changed {
                self.folder
                    .write_document(&entry, &Calculation::Bread(document))?;
            }
        }
        Ok(())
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
            self.exit_opened_at = Instant::now();
            WorkspaceAction::None
        } else {
            WorkspaceAction::Back
        }
    }

    fn request_close_tab(&mut self, index: usize, ctx: &egui::Context) {
        if index >= self.documents.len() {
            return;
        }
        if self.documents[index].state.is_dirty() {
            self.tab_close = Some(TabClose {
                index,
                error: None,
                opened_at: Instant::now(),
            });
        } else {
            self.remove_open(index);
            crate::toast::info(ctx, "Вкладка закрыта, расчёт остался в папке");
            ctx.request_repaint();
        }
    }

    /// Убирает документ из открытых вкладок. Манифест и файл не трогаются:
    /// расчёт остаётся в папке и доступен через «Все расчёты».
    fn remove_open(&mut self, index: usize) {
        if index >= self.documents.len() {
            return;
        }
        self.documents.remove(index);
        if self.documents.is_empty() {
            self.active = 0;
        } else if index < self.active {
            self.active -= 1;
        } else if index == self.active {
            self.active = self.active.min(self.documents.len() - 1);
        }
    }

    fn reopen_document(&mut self, entry: &DocumentEntry) -> Result<(), String> {
        if let Some(index) = self
            .documents
            .iter()
            .position(|document| document.entry.id == entry.id)
        {
            self.active = index;
            return Ok(());
        }
        let document = self
            .folder
            .read_document(entry)
            .map_err(|error| format!("не удалось открыть «{}»: {error}", entry.title))?;
        let state = match document {
            Calculation::Amino(document) => {
                let mut state = AminoState::new();
                state.apply_document(&document)?;
                DocumentState::Amino(Box::new(state))
            }
            Calculation::Bread(document) => {
                let mut state = BreadState::with_model(self.model.clone());
                state.apply_workspace_document(document)?;
                state.set_model_revision(self.model_revision);
                DocumentState::Bread(Box::new(state))
            }
        };
        self.documents.push(Document {
            entry: entry.clone(),
            state,
        });
        self.active = self.documents.len() - 1;
        Ok(())
    }

    fn closed_entries(&self) -> Vec<DocumentEntry> {
        self.folder
            .manifest
            .documents
            .iter()
            .filter(|entry| {
                !self
                    .documents
                    .iter()
                    .any(|document| document.entry.id == entry.id)
            })
            .cloned()
            .collect()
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
            self.exit_opened_at = Instant::now();
        }

        let modal_open = self.back_pending
            || self.close_pending
            || self.tab_close.is_some()
            || self.open_modal
            || self.rename_pending;
        let (save, save_report, enter) = ctx.input(|input| {
            (
                input.modifiers.command && input.key_pressed(egui::Key::S),
                input.modifiers.command && input.modifiers.shift && input.key_pressed(egui::Key::S),
                input.key_pressed(egui::Key::Enter),
            )
        });
        // Пока открыт диалог, глобальные Ctrl+S/Enter не трогают расчёт
        // за его спиной.
        if save_report && !modal_open {
            match self
                .documents
                .get_mut(self.active)
                .map(|document| &mut document.state)
            {
                Some(DocumentState::Amino(state)) => state.save_report(ctx),
                Some(DocumentState::Bread(state)) => state.save_txt(ctx),
                None => {}
            }
        } else if save && !modal_open {
            if !self.documents.is_empty() {
                self.save_active(ctx);
            }
        } else if enter && !modal_open {
            match self
                .documents
                .get_mut(self.active)
                .map(|document| &mut document.state)
            {
                Some(DocumentState::Amino(state)) => state.recalc(),
                Some(DocumentState::Bread(state)) => state.recalc_from_ui(),
                None => {}
            }
        }

        let mut back = false;
        let mut activate = None;
        let mut new_kind = None;
        let mut save_clicked = false;
        let mut close_tab_request = None;
        let mut reopen: Option<DocumentEntry> = None;

        egui::Panel::top("workspace-top")
            .exact_size(108.0)
            .frame(theme::chrome_frame())
            .show(ui, |ui| {
                ui.add_space(1.0);
                ui.horizontal(|ui| {
                    if ui
                        .add(theme::action("Папки").icon(Icon::Folder))
                        .on_hover_text("Вернуться к списку рабочих папок")
                        .clicked()
                    {
                        back = true;
                    }
                    ui.add(
                        egui::Label::new(
                            RichText::new(&self.folder.manifest.name)
                                .font(theme::ui(15.0, 600))
                                .color(ACCENT_TEXT),
                        )
                        .truncate(),
                    )
                    .on_hover_text(self.folder.root.display().to_string());
                    if ui
                        .add(
                            icons::IconButton::new(Icon::Pencil, "Переименовать рабочую папку")
                                .bare()
                                .size(14.0),
                        )
                        .clicked()
                    {
                        self.rename_name = self.folder.manifest.name.clone();
                        self.rename_error = None;
                        self.rename_focus = true;
                        self.rename_opened_at = Instant::now();
                        self.rename_pending = true;
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        theme::theme_menu(ui);
                        let entries: Vec<(DocumentEntry, Option<usize>)> = self
                            .folder
                            .manifest
                            .documents
                            .iter()
                            .map(|entry| {
                                let open = self
                                    .documents
                                    .iter()
                                    .position(|document| document.entry.id == entry.id);
                                (entry.clone(), open)
                            })
                            .collect();
                        ui.menu_button("Все расчёты", |ui| {
                            ui.set_min_width(250.0);
                            if entries.is_empty() {
                                theme::faint(ui, "В папке пока нет расчётов");
                            }
                            for (entry, open) in &entries {
                                let label = if open.is_some() {
                                    entry.title.clone()
                                } else {
                                    format!("{} · закрыт", entry.title)
                                };
                                let selected = open.is_some_and(|index| index == self.active);
                                if ui.selectable_label(selected, label).clicked() {
                                    if let Some(index) = open {
                                        activate = Some(*index);
                                    } else {
                                        reopen = Some(entry.clone());
                                    }
                                    ui.close();
                                }
                            }
                        })
                        .response
                        .on_hover_text("Открытые и закрытые расчёты папки");
                        if ui
                            .add(
                                theme::action("Сохранить")
                                    .icon(Icon::Save)
                                    .enabled(!self.documents.is_empty()),
                            )
                            .on_hover_text("Сохранить активный расчёт (Ctrl+S)")
                            .clicked()
                        {
                            save_clicked = true;
                        }
                    });
                });
                ui.add_space(2.0);

                let mut selected_rect = None;
                egui::ScrollArea::horizontal()
                    .id_salt("workspace-tabs-scroll")
                    .scroll_bar_visibility(
                        egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
                    )
                    .auto_shrink([false, false])
                    .max_height(58.0)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            for (index, document) in self.documents.iter().enumerate() {
                                let tab = theme::tab(
                                    ui,
                                    theme::TabInfo {
                                        mode: document.state.mode(),
                                        title: &document.state.title(),
                                        subtitle: document.state.kind().label(),
                                        dirty: document.state.is_dirty(),
                                        selected: index == self.active,
                                        width: 200.0,
                                    },
                                );
                                if index == self.active {
                                    selected_rect = Some((tab.rect, document.state.mode()));
                                }
                                if tab.close_visible && tab.close.clicked() {
                                    close_tab_request = Some(index);
                                } else if tab.response.clicked_by(egui::PointerButton::Middle) {
                                    close_tab_request = Some(index);
                                } else if tab.response.clicked() {
                                    activate = Some(index);
                                }
                            }
                            let plus = ui.add(
                                crate::icons::IconButton::new(Icon::Plus, "Новый расчёт")
                                    .size(18.0),
                            );
                            egui::Popup::menu(&plus).show(|ui| {
                                ui.set_min_width(180.0);
                                if ui.button("КРАС и БЦ").clicked() {
                                    new_kind = Some(DocumentKind::Amino);
                                    ui.close();
                                }
                                if ui.button("BreadCalc").clicked() {
                                    new_kind = Some(DocumentKind::Bread);
                                    ui.close();
                                }
                            });
                        });
                    });
                if let Some((rect, mode)) = selected_rect {
                    let animation = motion::duration(motion::TABS);
                    let x = ctx.animate_value_with_time(
                        ui.scope_id().with("tab-indicator-x"),
                        rect.left(),
                        animation,
                    );
                    let width = ctx.animate_value_with_time(
                        ui.scope_id().with("tab-indicator-w"),
                        rect.width(),
                        animation,
                    );
                    if width > 0.5 {
                        ui.painter().rect_filled(
                            egui::Rect::from_min_size(
                                egui::pos2(x, rect.bottom() - 2.0),
                                egui::vec2(width, 2.0),
                            ),
                            1.0,
                            theme::mode_accent(mode),
                        );
                    }
                }
            });

        if let Some(error) = self.error.clone() {
            self.error_ui(ui, ctx, &error);
        }

        egui::Panel::bottom("workspace-bottom")
            .exact_size(36.0)
            .frame(theme::chrome_frame())
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    let hint = match self.documents.get(self.active).map(|d| d.state.kind()) {
                        Some(DocumentKind::Amino) => {
                            "Ctrl+S: сохранить · Ctrl+Shift+S: отчёт · Enter: пересчёт · Tab: переходы"
                        }
                        Some(DocumentKind::Bread) => {
                            "Ctrl+S: сохранить · Ctrl+Shift+S: отчёт · Enter: пересчёт · Tab: переходы"
                        }
                        None => "Создайте первый расчёт в этой папке",
                    };
                    ui.label(RichText::new(hint).font(theme::ui(11.5, 400)).color(TEXT_FAINT));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if self.any_dirty() {
                            ui.label(
                                RichText::new("● Есть несохранённые изменения")
                                    .font(theme::ui(11.5, 500))
                                    .color(WARNING),
                            );
                        }
                    });
                });
            });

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
                    self.empty_workspace(ui, &mut new_kind);
                }
            });

        if back {
            if let WorkspaceAction::Back = self.request_back() {
                return WorkspaceAction::Back;
            }
        }
        if let Some(index) = activate {
            self.active = index;
        }
        if let Some(index) = close_tab_request {
            self.request_close_tab(index, ctx);
        }
        if save_clicked {
            self.save_active(ctx);
        }
        if let Some(kind) = new_kind.take() {
            self.new_document(kind);
            crate::toast::success(ctx, "Расчёт создан");
            ctx.request_repaint();
        }
        if let Some(entry) = reopen {
            match self.reopen_document(&entry) {
                Ok(()) => {
                    crate::toast::success(ctx, "Расчёт открыт");
                    ctx.request_repaint();
                }
                Err(error) => self.report_error(ctx, error),
            }
        }
        let model_revision = self.model_revision;
        self.sync_shared_model();
        if self.model_revision != model_revision {
            ctx.request_repaint();
        }

        if self.tab_close.is_some() {
            self.tab_close_ui(ctx);
        }
        if self.back_pending || self.close_pending {
            if let Some(action) = self.exit_modal_ui(ctx) {
                return action;
            }
        }
        if self.open_modal {
            self.open_modal_ui(ctx);
        }
        if self.rename_pending {
            self.rename_ui(ctx);
        }
        WorkspaceAction::None
    }

    fn error_ui(&mut self, ui: &mut Ui, ctx: &egui::Context, error: &str) {
        egui::Panel::top("workspace-error")
            .exact_size(42.0)
            .frame(
                egui::Frame::NONE
                    .fill(theme::DANGER_BG.resolve())
                    .inner_margin(egui::Margin::symmetric(16, 6)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
                    crate::icons::paint(ui.painter(), rect, Icon::Alert, DANGER.resolve());
                    ui.add(
                        egui::Label::new(
                            RichText::new(error)
                                .font(theme::ui(12.0, 400))
                                .color(DANGER),
                        )
                        .truncate(),
                    )
                    .on_hover_text(error);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(
                                crate::icons::IconButton::new(Icon::Close, "Скрыть ошибку")
                                    .size(14.0)
                                    .bare(),
                            )
                            .clicked()
                        {
                            self.error = None;
                            ctx.request_repaint();
                        }
                    });
                });
            });
    }

    fn tab_close_ui(&mut self, ctx: &egui::Context) {
        let Some(pending) = self.tab_close.as_ref() else {
            return;
        };
        if pending.index >= self.documents.len() {
            self.tab_close = None;
            return;
        }
        let title = self.documents[pending.index].state.title();
        let error = pending.error.clone();
        let opened_at = pending.opened_at;
        let progress = theme::overlay_progress(opened_at);
        if progress < 1.0 {
            ctx.request_repaint();
        }
        let mut save = false;
        let mut discard = false;
        let mut cancel = false;
        let modal = egui::Modal::new(egui::Id::unique("close-tab-modal"))
            .frame(theme::modal_frame())
            .backdrop_color(Color32::from_black_alpha(150))
            .show(ctx, |ui| {
                ui.set_width(460.0);
                ui.set_opacity(progress);
                ui.add_space((1.0 - progress) * 8.0);
                ui.label(RichText::new("Закрыть вкладку?").font(theme::display(24.0)));
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!("«{title}»"))
                        .font(theme::ui(14.0, 600))
                        .color(ACCENT_TEXT),
                );
                ui.label(
                    RichText::new(
                        "Файл и запись в папке останутся. Расчёт можно открыть снова через «Все расчёты».",
                    )
                    .font(theme::ui(12.0, 400))
                    .color(TEXT_FAINT),
                );
                if let Some(error) = &error {
                    ui.add_space(8.0);
                    theme::error_banner(ui, error);
                }
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    if ui.add(theme::primary("Сохранить и закрыть")).clicked() {
                        save = true;
                    }
                    if ui
                        .add(theme::danger_outline("Закрыть без сохранения"))
                        .clicked()
                    {
                        discard = true;
                    }
                    if ui.add(theme::action("Отмена")).clicked() {
                        cancel = true;
                    }
                });
            });
        if modal.should_close() {
            cancel = true;
        }
        if save {
            match self.save_document(pending_index(&self.tab_close)) {
                Ok(()) => {
                    self.remove_open(pending_index(&self.tab_close));
                    self.tab_close = None;
                    crate::toast::success(ctx, "Сохранено");
                    crate::toast::info(ctx, "Вкладка закрыта, расчёт остался в папке");
                    ctx.request_repaint();
                }
                Err(error) => {
                    crate::toast::error(ctx, error.clone());
                    if let Some(pending) = &mut self.tab_close {
                        pending.error = Some(error);
                    }
                    ctx.request_repaint();
                }
            }
        }
        if discard {
            let index = pending_index(&self.tab_close);
            if let Some(document) = self.documents.get_mut(index) {
                document.state.mark_clean();
            }
            self.remove_open(index);
            self.tab_close = None;
            crate::toast::info(ctx, "Вкладка закрыта, расчёт остался в папке");
            ctx.request_repaint();
        }
        if cancel {
            self.tab_close = None;
            ctx.request_repaint();
        }
    }

    fn exit_modal_ui(&mut self, ctx: &egui::Context) -> Option<WorkspaceAction> {
        let progress = theme::overlay_progress(self.exit_opened_at);
        if progress < 1.0 {
            ctx.request_repaint();
        }
        let closing = self.close_pending;
        let mut save_and_leave = false;
        let mut discard_and_leave = false;
        let mut cancel = false;
        let modal = egui::Modal::new(egui::Id::unique("unsaved-modal"))
            .frame(theme::modal_frame())
            .backdrop_color(Color32::from_black_alpha(150))
            .show(ctx, |ui| {
                ui.set_width(470.0);
                ui.set_opacity(progress);
                ui.add_space((1.0 - progress) * 8.0);
                ui.label(RichText::new("Несохранённые расчёты").font(theme::display(24.0)));
                ui.add_space(8.0);
                ui.label(
                    RichText::new("В папке есть несохранённые изменения.")
                        .font(theme::ui(13.0, 400))
                        .color(TEXT_DIM),
                );
                if let Some(error) = &self.save_error {
                    ui.add_space(8.0);
                    theme::error_banner(ui, error);
                    ui.add_space(2.0);
                    theme::faint(
                        ui,
                        "Исправьте подсвеченные поля или выйдите без сохранения.",
                    );
                }
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    if ui.add(theme::primary("Сохранить и выйти")).clicked() {
                        save_and_leave = true;
                    }
                    if ui
                        .add(theme::danger_outline("Выйти без сохранения"))
                        .clicked()
                    {
                        discard_and_leave = true;
                    }
                    if ui.add(theme::action("Отмена")).clicked() {
                        cancel = true;
                    }
                });
            });
        if modal.should_close() {
            cancel = true;
        }
        if save_and_leave {
            match self.save_all() {
                Ok(()) => {
                    self.save_error = None;
                    self.back_pending = false;
                    self.close_pending = false;
                    crate::toast::success(ctx, "Сохранено");
                    if closing {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    } else {
                        return Some(WorkspaceAction::Back);
                    }
                }
                Err(error) => {
                    crate::toast::error(ctx, error.clone());
                    self.save_error = Some(error);
                }
            }
        }
        if discard_and_leave {
            for document in &mut self.documents {
                document.state.mark_clean();
            }
            self.save_error = None;
            self.back_pending = false;
            self.close_pending = false;
            if closing {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else {
                return Some(WorkspaceAction::Back);
            }
        }
        if cancel {
            self.back_pending = false;
            self.close_pending = false;
            self.save_error = None;
        }
        None
    }

    fn rename_folder(&mut self, name: &str) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("Название рабочей папки не может быть пустым".into());
        }
        if name == self.folder.manifest.name {
            return Ok(());
        }
        let previous = std::mem::replace(&mut self.folder.manifest.name, name.to_string());
        self.folder.manifest.updated_at = now_secs();
        if let Err(error) = self.folder.save_manifest() {
            self.folder.manifest.name = previous;
            return Err(error);
        }
        Ok(())
    }

    fn apply_rename(&mut self, ctx: &egui::Context) {
        let name = self.rename_name.clone();
        let changed = name.trim() != self.folder.manifest.name;
        match self.rename_folder(&name) {
            Ok(()) => {
                if changed {
                    let mut recent = crate::recent::RecentWorkspaces::load();
                    recent.touch(
                        &self.folder.root,
                        &self.folder.manifest.name,
                        self.documents.len(),
                    );
                    crate::toast::success(ctx, "Рабочая папка переименована");
                }
                self.rename_pending = false;
                self.rename_focus = false;
                self.rename_error = None;
                ctx.request_repaint();
            }
            Err(error) => self.rename_error = Some(error),
        }
    }

    fn rename_ui(&mut self, ctx: &egui::Context) {
        let progress = theme::overlay_progress(self.rename_opened_at);
        if progress < 1.0 {
            ctx.request_repaint();
        }
        let mut save = false;
        let mut cancel = false;
        let modal = egui::Modal::new(egui::Id::unique("rename-folder-modal"))
            .frame(theme::modal_frame())
            .backdrop_color(Color32::from_black_alpha(150))
            .show(ctx, |ui| {
                ui.set_width(470.0);
                ui.set_opacity(progress);
                ui.add_space((1.0 - progress) * 8.0);
                ui.label(RichText::new("Название рабочей папки").font(theme::display(24.0)));
                ui.add_space(6.0);
                theme::faint(
                    ui,
                    "Меняется название в манифесте. Каталог на диске остаётся прежним.",
                );
                ui.add_space(10.0);
                let response = ui.add(
                    egui::TextEdit::singleline(&mut self.rename_name)
                        .id(egui::Id::unique("rename-folder-input"))
                        .hint_text("Например, Лаборатория 16")
                        .desired_width(f32::INFINITY),
                );
                if self.rename_focus {
                    response.request_focus();
                    self.rename_focus = false;
                }
                if response.has_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                    save = true;
                }
                if let Some(error) = &self.rename_error {
                    ui.add_space(8.0);
                    theme::error_banner(ui, error);
                }
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    if ui.add(theme::primary("Сохранить")).clicked() {
                        save = true;
                    }
                    if ui.add(theme::action("Отмена")).clicked() {
                        cancel = true;
                    }
                });
            });
        if modal.should_close() {
            cancel = true;
        }
        if save {
            self.apply_rename(ctx);
        }
        if cancel {
            self.rename_pending = false;
            self.rename_focus = false;
            self.rename_error = None;
        }
    }

    fn open_modal_ui(&mut self, ctx: &egui::Context) {
        let entries = self.closed_entries();
        if entries.is_empty() {
            self.open_modal = false;
            return;
        }
        let progress = theme::overlay_progress(self.open_modal_at);
        if progress < 1.0 {
            ctx.request_repaint();
        }
        let mut chosen = None;
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::unique("open-calculation-modal"))
            .frame(theme::modal_frame())
            .backdrop_color(Color32::from_black_alpha(150))
            .show(ctx, |ui| {
                ui.set_width(470.0);
                ui.set_opacity(progress);
                ui.add_space((1.0 - progress) * 8.0);
                ui.label(RichText::new("Открыть расчёт").font(theme::display(24.0)));
                ui.add_space(6.0);
                theme::faint(ui, "Закрытые вкладки этой папки. Файлы не удалены.");
                ui.add_space(10.0);
                for entry in &entries {
                    let mode = match entry.kind {
                        DocumentKind::Amino => Mode::Amino,
                        DocumentKind::Bread => Mode::Bread,
                    };
                    let card = theme::mode_card(ui, ui.available_width(), mode, &entry.title);
                    if card.clicked() {
                        chosen = Some(entry.clone());
                    }
                    ui.add_space(6.0);
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.add(theme::action("Закрыть")).clicked() {
                        close = true;
                    }
                });
            });
        if modal.should_close() {
            close = true;
        }
        if let Some(entry) = chosen {
            match self.reopen_document(&entry) {
                Ok(()) => {
                    self.open_modal = false;
                    crate::toast::success(ctx, "Расчёт открыт");
                    ctx.request_repaint();
                }
                Err(error) => self.report_error(ctx, error),
            }
        }
        if close {
            self.open_modal = false;
        }
    }

    fn empty_workspace(&mut self, ui: &mut Ui, new_kind: &mut Option<DocumentKind>) {
        theme::paint_atmosphere(ui.painter(), ui.max_rect());
        let closed = self.closed_entries();
        let has_closed = !closed.is_empty();
        let mut open_requested = false;
        ui.vertical_centered(|ui| {
            ui.add_space(64.0);
            theme::card(ui, |ui| {
                ui.set_width(560.0);
                ui.vertical_centered(|ui| {
                    ui.add_space(8.0);
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(58.0, 58.0), egui::Sense::hover());
                    icons::paint(
                        ui.painter(),
                        egui::Rect::from_center_size(rect.center(), egui::vec2(44.0, 44.0)),
                        Icon::Folder,
                        ACCENT_TEXT.resolve(),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(if has_closed {
                            "Все вкладки закрыты"
                        } else {
                            "В папке пока нет расчётов"
                        })
                        .font(theme::display(24.0)),
                    );
                    theme::faint(
                        ui,
                        if has_closed {
                            "Расчёты остались в папке. Откройте нужный или создайте новый."
                        } else {
                            "Добавьте расчёт КРАС/БЦ или BreadCalc. Документы сохраняются отдельно."
                        },
                    );
                    ui.add_space(16.0);
                    if has_closed {
                        if ui
                            .add(theme::primary("Открыть расчёт…").icon(Icon::Folder))
                            .clicked()
                        {
                            open_requested = true;
                        }
                        ui.add_space(10.0);
                        let card_width = (ui.available_width() - 8.0) * 0.5;
                        ui.horizontal(|ui| {
                            let amino = theme::mode_card(
                                ui,
                                card_width,
                                Mode::Amino,
                                "новый расчёт КРАС и БЦ",
                            );
                            if amino.clicked() {
                                *new_kind = Some(DocumentKind::Amino);
                            }
                            ui.add_space(8.0);
                            let bread = theme::mode_card(
                                ui,
                                card_width,
                                Mode::Bread,
                                "новая рецептура BreadCalc",
                            );
                            if bread.clicked() {
                                *new_kind = Some(DocumentKind::Bread);
                            }
                        });
                    } else {
                        let card_width = (ui.available_width() - 8.0) * 0.5;
                        ui.horizontal(|ui| {
                            let amino = theme::mode_card(
                                ui,
                                card_width,
                                Mode::Amino,
                                "аминокислотный скор и БЦ",
                            );
                            if amino.clicked() {
                                *new_kind = Some(DocumentKind::Amino);
                            }
                            ui.add_space(8.0);
                            let bread = theme::mode_card(
                                ui,
                                card_width,
                                Mode::Bread,
                                "выход изделия и потери",
                            );
                            if bread.clicked() {
                                *new_kind = Some(DocumentKind::Bread);
                            }
                        });
                    }
                    ui.add_space(10.0);
                });
            });
            ui.add_space(32.0);
        });
        if open_requested {
            self.open_modal = true;
            self.open_modal_at = Instant::now();
            ui.ctx().request_repaint();
        }
    }
}

fn pending_index(pending: &Option<TabClose>) -> usize {
    pending.as_ref().map_or(0, |pending| pending.index)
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
        let root =
            std::env::temp_dir().join(format!("cibaria-workspace-ui-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        root
    }

    #[test]
    fn rename_folder_updates_manifest_and_reopens() {
        let root = temp_dir("rename");
        Folder::init(&root, "Старое имя", true).unwrap();
        let mut workspace = WorkspaceState::open(&root).unwrap();
        workspace.rename_folder("  Новое имя  ").unwrap();
        assert_eq!(workspace.folder.manifest.name, "Новое имя");

        let reopened = WorkspaceState::open(&root).unwrap();
        assert_eq!(reopened.folder.manifest.name, "Новое имя");
        assert_eq!(reopened.folder.root, root);

        assert!(workspace.rename_folder("   ").is_err());
        assert_eq!(workspace.folder.manifest.name, "Новое имя");
        let _ = std::fs::remove_dir_all(root);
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
    fn closing_tab_keeps_file_and_reopen_returns_document() {
        let root = temp_dir("close-tab");
        Folder::init(&root, "Вкладки", true).unwrap();
        let mut workspace = WorkspaceState::open(&root).unwrap();
        workspace.new_document(DocumentKind::Amino);
        let entry = workspace.documents[0].entry.clone();
        let file = workspace.folder.root.join(&entry.file);
        assert!(file.exists(), "файл расчёта создан");

        workspace.remove_open(0);
        assert!(workspace.documents.is_empty());
        assert!(file.exists(), "закрытие вкладки не удаляет файл");
        assert!(
            workspace
                .folder
                .manifest
                .documents
                .iter()
                .any(|item| item.id == entry.id),
            "запись в манифесте остаётся"
        );

        workspace.reopen_document(&entry).unwrap();
        assert_eq!(workspace.documents.len(), 1);
        assert_eq!(workspace.documents[0].entry.id, entry.id);
        assert_eq!(workspace.active, 0);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn closing_last_tab_empties_workspace() {
        let root = temp_dir("close-last");
        Folder::init(&root, "Последняя", true).unwrap();
        let mut workspace = WorkspaceState::open(&root).unwrap();
        workspace.new_document(DocumentKind::Amino);
        workspace.new_document(DocumentKind::Bread);
        workspace.active = 1;
        workspace.remove_open(1);
        assert_eq!(workspace.documents.len(), 1);
        assert_eq!(workspace.active, 0);
        workspace.remove_open(0);
        assert!(workspace.documents.is_empty());
        assert_eq!(workspace.active, 0);
        assert_eq!(workspace.closed_entries().len(), 2);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn closing_tab_before_active_keeps_active_document() {
        let root = temp_dir("active-index");
        Folder::init(&root, "Индексы", true).unwrap();
        let mut workspace = WorkspaceState::open(&root).unwrap();
        workspace.new_document(DocumentKind::Amino);
        workspace.new_document(DocumentKind::Amino);
        workspace.new_document(DocumentKind::Amino);
        workspace.active = 2;
        let active_id = workspace.documents[2].entry.id.clone();
        workspace.remove_open(0);
        assert_eq!(workspace.documents.len(), 2);
        assert_eq!(workspace.active, 1);
        assert_eq!(workspace.documents[workspace.active].entry.id, active_id);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn closed_bread_document_survives_model_change_and_reopens() {
        let root = temp_dir("closed-model");
        Folder::init(&root, "Закрытая модель", true).unwrap();
        let mut workspace = WorkspaceState::open(&root).unwrap();
        workspace.new_document(DocumentKind::Bread);
        workspace.new_document(DocumentKind::Bread);
        let closed = workspace.documents[1].entry.clone();
        workspace.remove_open(1);
        assert_eq!(workspace.documents.len(), 1);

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

        workspace.reopen_document(&closed).unwrap();
        let DocumentState::Bread(state) = &workspace.documents[1].state else {
            panic!("ожидался BreadCalc");
        };
        assert!(state.model().find_param("Kz").is_some());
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
