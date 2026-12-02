//! Экран рабочей папки: вкладки расчётов, сохранение и общая модель.

use std::collections::HashMap;
use std::path::Path;
use std::time::Instant;

use bread_core::{store, Model};
use eframe::egui::{self, Align, Layout, RichText, Ui};
use workspace_core::{Calculation, DocumentEntry, DocumentKind, Workspace as Folder};

use crate::amino::AminoState;
use crate::bread::BreadState;
use crate::canvas::{self, Canvas, CanvasMode, CanvasUiState};
use crate::icons::{self, Icon};
use crate::lab::{self, LabAction, LabState};
use crate::recipes::UserRecipes;
use crate::theme::{self, Mode, ACCENT_TEXT, DANGER, TEXT_DIM, TEXT_FAINT, WARNING};

pub enum WorkspaceAction {
    None,
    Back,
}

pub enum DocumentState {
    Amino(Box<AminoState>),
    Bread(Box<BreadState>),
    Lab(Box<LabState>),
}

impl DocumentState {
    fn title(&self) -> String {
        match self {
            Self::Amino(state) => state.title(),
            Self::Bread(state) => state.title(),
            Self::Lab(state) => state.title(),
        }
    }

    fn subtitle(&self) -> String {
        match self {
            Self::Amino(_) => DocumentKind::Amino.label().to_string(),
            Self::Bread(_) => DocumentKind::Bread.label().to_string(),
            Self::Lab(state) => state.work_title().to_string(),
        }
    }

    fn kind(&self) -> DocumentKind {
        match self {
            Self::Amino(_) => DocumentKind::Amino,
            Self::Bread(_) => DocumentKind::Bread,
            Self::Lab(_) => DocumentKind::Lab,
        }
    }

    fn mode(&self) -> Mode {
        match self {
            Self::Amino(_) => Mode::Amino,
            Self::Bread(_) => Mode::Bread,
            Self::Lab(_) => Mode::Lab,
        }
    }

    fn is_dirty(&self) -> bool {
        match self {
            Self::Amino(state) => state.is_dirty(),
            Self::Bread(state) => state.is_dirty(),
            Self::Lab(state) => state.is_dirty(),
        }
    }

    fn key_result(&self) -> Option<String> {
        match self {
            Self::Amino(state) => state.key_result(),
            Self::Bread(state) => state.key_result(),
            Self::Lab(state) => Some(state.key_result()),
        }
    }

    fn mark_clean(&mut self) {
        match self {
            Self::Amino(state) => state.mark_clean(),
            Self::Bread(state) => state.mark_clean(),
            Self::Lab(state) => state.mark_clean(),
        }
    }

    fn set_title(&mut self, title: impl Into<String>) {
        let title = title.into();
        match self {
            Self::Amino(state) => state.set_title(title),
            Self::Bread(state) => state.set_title(title),
            Self::Lab(state) => state.set_title(title),
        }
    }

    fn calculation(&mut self) -> Result<Calculation, String> {
        match self {
            Self::Amino(state) => Ok(Calculation::Amino(state.document()?)),
            Self::Bread(state) => Ok(Calculation::Bread(state.document_for_workspace()?)),
            Self::Lab(state) => Ok(Calculation::Lab(state.document()?)),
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

struct DocumentRename {
    id: String,
    name: String,
    focus: bool,
    opened_at: Instant,
    error: Option<String>,
}

#[derive(Clone, Debug, Default)]
struct ClosedPin {
    key_result: Option<String>,
    work_title: Option<String>,
}

struct LabCreate {
    selected: String,
    error: Option<String>,
    opened_at: Instant,
}

pub struct WorkspaceState {
    pub folder: Folder,
    pub documents: Vec<Document>,
    pub active: usize,
    pub model: Model,
    pub model_revision: u64,
    canvas: Canvas,
    canvas_ui: CanvasUiState,
    closed_results: HashMap<String, ClosedPin>,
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
    document_rename: Option<DocumentRename>,
    lab_create: Option<LabCreate>,
    new_calc_modal: Option<Instant>,
}

impl WorkspaceState {
    pub fn open(path: &Path) -> Result<Self, String> {
        let folder = Folder::open(path)?;
        let model = store::load_or_create(&folder.model_path()?)?;
        let mut documents = Vec::new();
        let mut open_errors = Vec::new();
        for entry in folder.manifest.documents.clone() {
            let document = match folder.read_document(&entry) {
                Ok(document) => document,
                Err(error) => {
                    open_errors.push(format!("«{}»: {error}", entry.title));
                    continue;
                }
            };
            let state = match document {
                Calculation::Amino(document) => {
                    let mut state = AminoState::new();
                    if let Err(error) = state.apply_document(&document) {
                        open_errors.push(format!("«{}»: {error}", entry.title));
                        continue;
                    }
                    DocumentState::Amino(Box::new(state))
                }
                Calculation::Bread(document) => {
                    let mut state = BreadState::with_model(model.clone());
                    if let Err(error) = state.apply_workspace_document(document) {
                        open_errors.push(format!("«{}»: {error}", entry.title));
                        continue;
                    }
                    DocumentState::Bread(Box::new(state))
                }
                Calculation::Lab(document) => match LabState::from_document(&document) {
                    Ok(state) => DocumentState::Lab(Box::new(state)),
                    Err(error) => {
                        open_errors.push(format!("«{}»: {error}", entry.title));
                        continue;
                    }
                },
            };
            documents.push(Document { entry, state });
        }
        let (mut canvas, found) = Canvas::load(&folder.root);
        // Раскладка чистится в памяти; файл не перезаписывается до первого
        // явного изменения полотна (v1 и повреждённый canvas остаются как есть).
        canvas.sync(&folder.manifest.documents);
        let active = 0;
        let workspace = Self {
            folder,
            documents,
            active,
            model,
            model_revision: 0,
            canvas,
            canvas_ui: CanvasUiState::new(!found),
            closed_results: HashMap::new(),
            error: if open_errors.is_empty() {
                None
            } else {
                Some(open_errors.join("\n"))
            },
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
            document_rename: None,
            lab_create: None,
            new_calc_modal: None,
        };
        Ok(workspace)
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

    fn persist_canvas(&mut self) {
        if let Err(error) = self.canvas.save(&self.folder.root) {
            self.error = Some(format!("Не удалось сохранить полотно: {error}"));
        }
    }

    fn sync_canvas(&mut self) {
        if self.canvas.sync(&self.folder.manifest.documents) {
            self.persist_canvas();
        }
    }

    fn set_canvas_mode(&mut self, mode: CanvasMode) {
        if self.canvas.view.mode == mode {
            return;
        }
        self.canvas.view.mode = mode;
        self.persist_canvas();
    }

    fn pin_cards(&self) -> Vec<canvas::PinCard> {
        self.folder
            .manifest
            .documents
            .iter()
            .map(|entry| {
                if let Some(document) = self
                    .documents
                    .iter()
                    .find(|document| document.entry.id == entry.id)
                {
                    canvas::PinCard {
                        id: entry.id.clone(),
                        title: document.state.title(),
                        subtitle: document.state.subtitle(),
                        kind: entry.kind,
                        key_result: document.state.key_result(),
                        dirty: document.state.is_dirty(),
                        open: true,
                    }
                } else {
                    let cached = self.closed_results.get(&entry.id);
                    canvas::PinCard {
                        id: entry.id.clone(),
                        title: entry.title.clone(),
                        subtitle: cached
                            .and_then(|pin| pin.work_title.clone())
                            .unwrap_or_else(|| entry.kind.label().to_string()),
                        kind: entry.kind,
                        key_result: cached.and_then(|pin| pin.key_result.clone()),
                        dirty: false,
                        open: false,
                    }
                }
            })
            .collect()
    }

    fn document_title(&self, id: &str) -> Option<String> {
        if let Some(document) = self
            .documents
            .iter()
            .find(|document| document.entry.id == id)
        {
            return Some(document.state.title());
        }
        self.folder
            .manifest
            .documents
            .iter()
            .find(|entry| entry.id == id)
            .map(|entry| entry.title.clone())
    }

    fn begin_document_rename(&mut self, id: &str) {
        let Some(name) = self.document_title(id) else {
            return;
        };
        self.document_rename = Some(DocumentRename {
            id: id.to_string(),
            name,
            focus: true,
            opened_at: Instant::now(),
            error: None,
        });
    }

    fn title_taken(&self, id: &str, name: &str) -> bool {
        let candidate = name.trim().to_lowercase();
        self.folder
            .manifest
            .documents
            .iter()
            .any(|entry| entry.id != id && entry.title.trim().to_lowercase() == candidate)
            || self.documents.iter().any(|document| {
                document.entry.id != id && document.state.title().trim().to_lowercase() == candidate
            })
    }

    /// Общее переименование для вкладки и пина. Имя хранится в документе,
    /// поэтому `canvas.json` при переименовании не меняется.
    fn rename_document(&mut self, id: &str, name: &str) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("Название расчёта не может быть пустым".into());
        }
        let current = self
            .document_title(id)
            .ok_or_else(|| "Расчёт не найден".to_string())?;
        if current.trim() == name {
            return Ok(());
        }
        if self.title_taken(id, name) {
            return Err(format!("Расчёт с названием «{name}» уже есть в папке"));
        }
        if let Some(index) = self
            .documents
            .iter()
            .position(|document| document.entry.id == id)
        {
            let was_dirty = self.documents[index].state.is_dirty();
            self.documents[index].state.set_title(name);
            if was_dirty {
                return Ok(());
            }
            return self.save_document(index);
        }

        let entry = self
            .folder
            .manifest
            .documents
            .iter()
            .find(|entry| entry.id == id)
            .cloned()
            .ok_or_else(|| "Расчёт не найден".to_string())?;
        let mut calculation = self.folder.read_document(&entry)?;
        match &mut calculation {
            Calculation::Amino(document) => document.name = name.to_string(),
            Calculation::Bread(document) => document.name = name.to_string(),
            Calculation::Lab(document) => document.name = name.to_string(),
        }
        self.folder.write_document(&entry, &calculation)?;
        if let Some(entry) = self
            .folder
            .manifest
            .documents
            .iter_mut()
            .find(|entry| entry.id == id)
        {
            entry.title = name.to_string();
            entry.updated_at = now_secs();
        }
        self.folder.manifest.updated_at = now_secs();
        self.folder.save_manifest()?;
        Ok(())
    }

    fn apply_document_rename(&mut self, ctx: &egui::Context) {
        let Some(pending) = self.document_rename.as_ref() else {
            return;
        };
        let id = pending.id.clone();
        let name = pending.name.clone();
        match self.rename_document(&id, &name) {
            Ok(()) => {
                self.document_rename = None;
                crate::toast::success(ctx, "Расчёт переименован");
                ctx.request_repaint();
            }
            Err(error) => {
                if let Some(pending) = &mut self.document_rename {
                    pending.error = Some(error);
                }
            }
        }
    }

    fn closed_key_result(&self, entry: &DocumentEntry) -> ClosedPin {
        let Ok(calculation) = self.folder.read_document(entry) else {
            return ClosedPin::default();
        };
        match calculation {
            Calculation::Amino(document) => {
                let result = amino_core::calculate(&document.to_input()).ok();
                ClosedPin {
                    key_result: result.as_ref().map(canvas::amino_summary),
                    work_title: None,
                }
            }
            Calculation::Bread(document) => {
                let mut state = BreadState::with_model(self.model.clone());
                let key_result = state
                    .apply_workspace_document(document)
                    .ok()
                    .and_then(|_| state.key_result());
                ClosedPin {
                    key_result,
                    work_title: None,
                }
            }
            Calculation::Lab(document) => match lab::preview(&document) {
                Ok(preview) => ClosedPin {
                    key_result: Some(preview.key_result),
                    work_title: Some(preview.work_title),
                },
                Err(_) => ClosedPin::default(),
            },
        }
    }

    fn open_document_by_id(&mut self, id: &str) -> Result<(), String> {
        if let Some(index) = self
            .documents
            .iter()
            .position(|document| document.entry.id == id)
        {
            self.active = index;
            return Ok(());
        }
        let entry = self
            .folder
            .manifest
            .documents
            .iter()
            .find(|entry| entry.id == id)
            .cloned()
            .ok_or_else(|| "Расчёт не найден".to_string())?;
        self.reopen_document(&entry)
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
            DocumentKind::Lab => {
                self.open_lab_create();
                return;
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
            DocumentState::Lab(state) => state.set_title(title),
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
        self.sync_canvas();
    }

    fn open_lab_create(&mut self) {
        match lab::registry() {
            Ok(registry) => {
                let Some(work) = registry.works().first() else {
                    self.error = Some("В реестре нет ни одной лабораторной работы".to_string());
                    return;
                };
                self.lab_create = Some(LabCreate {
                    selected: work.id.clone(),
                    error: None,
                    opened_at: Instant::now(),
                });
                self.error = None;
            }
            Err(error) => self.error = Some(error),
        }
    }

    fn create_lab_document(&mut self, work_id: &str) -> Result<(), String> {
        let registry = lab::registry()?;
        let work = registry
            .work(work_id)
            .cloned()
            .ok_or_else(|| format!("неизвестная лабораторная работа «{work_id}»"))?;
        let base = work.title.clone();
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

        let mut state = LabState::new(work, title.clone());
        let calculation = Calculation::Lab(state.document()?);
        let mut entry = DocumentEntry::new(DocumentKind::Lab, title);
        entry.title = calculation.title().to_string();
        self.folder.write_document(&entry, &calculation)?;
        self.folder.add_document(entry.clone())?;
        state.mark_clean();
        self.documents.push(Document {
            entry,
            state: DocumentState::Lab(Box::new(state)),
        });
        self.active = self.documents.len() - 1;
        self.sync_canvas();
        Ok(())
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
                if let std::collections::hash_map::Entry::Vacant(entry) =
                    document.groups.entry(group)
                {
                    entry.insert(false);
                    changed = true;
                }
            }
            let before = document.groups.len();
            document.groups.retain(|group, _| group_ids.contains(group));
            changed |= document.groups.len() != before;
            let mut preview = BreadState::with_model(self.model.clone());
            if preview.apply_workspace_document(document.clone()).is_ok() {
                self.closed_results.insert(
                    entry.id.clone(),
                    ClosedPin {
                        key_result: preview.key_result(),
                        work_title: None,
                    },
                );
            }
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
        let entry = self.documents[index].entry.clone();
        self.documents.remove(index);
        if self.documents.is_empty() {
            self.active = 0;
        } else if index < self.active {
            self.active -= 1;
        } else if index == self.active {
            self.active = self.active.min(self.documents.len() - 1);
        }
        let result = self.closed_key_result(&entry);
        self.closed_results.insert(entry.id, result);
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
            Calculation::Lab(document) => {
                DocumentState::Lab(Box::new(LabState::from_document(&document)?))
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

        let mut modal_open = self.back_pending
            || self.close_pending
            || self.tab_close.is_some()
            || self.open_modal
            || self.rename_pending
            || self.document_rename.is_some()
            || self.lab_create.is_some()
            || self.new_calc_modal.is_some()
            || self.canvas_ui.modal_open();
        let (save, save_report, enter, new_calc, close_shortcut) = ctx.input(|input| {
            (
                input.modifiers.command && input.key_pressed(egui::Key::S),
                input.modifiers.command && input.modifiers.shift && input.key_pressed(egui::Key::S),
                input.key_pressed(egui::Key::Enter),
                input.modifiers.command && input.key_pressed(egui::Key::N),
                input.modifiers.command && input.key_pressed(egui::Key::W),
            )
        });
        if new_calc && !modal_open {
            self.new_calc_modal = Some(Instant::now());
            modal_open = true;
        }
        if close_shortcut && !modal_open && !self.documents.is_empty() {
            self.request_close_tab(self.active, ctx);
        }
        if !modal_open && self.canvas.view.mode == CanvasMode::Canvas {
            // Ctrl+0 у egui сбрасывает масштаб интерфейса; на полотне
            // забираем сочетание себе.
            let reset_zoom = ctx.input_mut(|input| {
                input.consume_shortcut(&egui::KeyboardShortcut::new(
                    egui::Modifiers::COMMAND,
                    egui::Key::Num0,
                ))
            });
            if reset_zoom {
                self.canvas.view.zoom = 1.0;
                self.canvas_ui.request_center(true);
                ctx.request_repaint();
            }
            if ctx.input(|input| input.key_pressed(egui::Key::F2)) {
                if let Some(id) = self.canvas_ui.selected_pin().map(str::to_owned) {
                    self.begin_document_rename(&id);
                }
            }
        }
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
                Some(DocumentState::Lab(state)) => state.save_txt(ctx),
                None => {}
            }
        } else if save && !modal_open {
            if !self.documents.is_empty() {
                self.save_active(ctx);
            }
        } else if enter && !modal_open && self.canvas.view.mode == CanvasMode::Tabs {
            match self
                .documents
                .get_mut(self.active)
                .map(|document| &mut document.state)
            {
                Some(DocumentState::Amino(state)) => state.recalc(),
                Some(DocumentState::Bread(state)) => state.recalc_from_ui(),
                Some(DocumentState::Lab(state)) => {
                    state.recalculate();
                    ctx.request_repaint();
                }
                None => {}
            }
        }

        let mut back = false;
        let mut activate = None;
        let mut new_kind = None;
        let mut new_lab = false;
        let mut save_clicked = false;
        let mut close_tab_request = None;
        let mut reopen: Option<DocumentEntry> = None;
        let mut switch_mode = None;
        let mut rename_tab = None;
        let compact = ui.max_rect().width() < 1060.0;
        // Полоса вкладок: если она не помещается по ширине, появляется
        // горизонтальная прокрутка, и панель выше на её высоту. Иначе
        // вкладки стоят ровно на нижней кромке шапки.
        let tab_width = 200.0;
        let tab_gap = 4.0;
        let tabs_overflow = self.documents.len() as f32 * (tab_width + tab_gap) + 28.0
            > ui.available_width() - 32.0;
        let top_height = if tabs_overflow { 115.0 } else { 102.0 };

        egui::Panel::top("workspace-top")
            .exact_size(top_height)
            .frame(theme::chrome_header_frame())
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
                        let entries: Vec<(DocumentEntry, Option<usize>, String)> = self
                            .folder
                            .manifest
                            .documents
                            .iter()
                            .map(|entry| {
                                let open = self
                                    .documents
                                    .iter()
                                    .position(|document| document.entry.id == entry.id);
                                let title = open.map_or_else(
                                    || entry.title.clone(),
                                    |index| self.documents[index].state.title(),
                                );
                                (entry.clone(), open, title)
                            })
                            .collect();
                        ui.menu_button("Все расчёты", |ui| {
                            ui.set_min_width(250.0);
                            if entries.is_empty() {
                                theme::faint(ui, "В папке пока нет расчётов");
                            }
                            for (entry, open, title) in &entries {
                                let label = if open.is_some() {
                                    title.clone()
                                } else {
                                    format!("{title} · закрыт")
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
                        if let Some(mode) = canvas::mode_toggle(ui, self.canvas.view.mode, compact)
                        {
                            switch_mode = Some(mode);
                        }
                    });
                });
                ui.add_space(2.0);
                // Вкладки стоят на нижней кромке шапки: высота полосы равна
                // остатку панели, а при прокрутке из высоты вычитается место
                // под горизонтальный скроллбар.
                let strip_height = ui.available_height().max(48.0);
                let tab_height = if tabs_overflow {
                    (strip_height - 13.0).max(48.0)
                } else {
                    strip_height
                };

                egui::ScrollArea::horizontal()
                    .id_salt("workspace-tabs-scroll")
                    .scroll_bar_visibility(
                        egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
                    )
                    .auto_shrink([false, false])
                    .max_height(strip_height)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = tab_gap;
                            for (index, document) in self.documents.iter().enumerate() {
                                let tab = theme::tab(
                                    ui,
                                    theme::TabInfo {
                                        mode: document.state.mode(),
                                        title: &document.state.title(),
                                        subtitle: document.state.kind().label(),
                                        dirty: document.state.is_dirty(),
                                        selected: index == self.active,
                                        width: tab_width,
                                        height: tab_height,
                                    },
                                );
                                if (tab.close_visible && tab.close.clicked())
                                    || tab.response.clicked_by(egui::PointerButton::Middle)
                                {
                                    close_tab_request = Some(index);
                                } else if tab.response.double_clicked() {
                                    rename_tab = Some(index);
                                    if self.canvas.view.mode == CanvasMode::Canvas {
                                        switch_mode = Some(CanvasMode::Tabs);
                                    }
                                } else if tab.response.clicked() {
                                    activate = Some(index);
                                    if self.canvas.view.mode == CanvasMode::Canvas {
                                        switch_mode = Some(CanvasMode::Tabs);
                                    }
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
                                if ui.button("Анализ сырья").clicked() {
                                    new_lab = true;
                                    ui.close();
                                }
                            });
                        });
                    });
            });

        if let Some(error) = self.error.clone() {
            self.error_ui(ui, ctx, &error);
        }

        egui::Panel::bottom("workspace-bottom")
            .exact_size(36.0)
            .frame(theme::chrome_frame())
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    let hint = if self.canvas.view.mode == CanvasMode::Canvas {
                        "Ctrl+колесо: масштаб · Ctrl+0: 100 % · F2: переименовать · Tab: переходы"
                    } else {
                        match self.documents.get(self.active).map(|d| d.state.kind()) {
                            Some(DocumentKind::Amino) | Some(DocumentKind::Bread) => {
                                "Ctrl+S: сохранить · Ctrl+Shift+S: отчёт · Enter: пересчёт · Tab: переходы"
                            }
                            Some(DocumentKind::Lab) => {
                                "Ctrl+S: сохранить · Ctrl+Shift+S: TXT · Enter: пересчёт · Tab: переходы"
                            }
                            None => "Создайте первый расчёт в этой папке",
                        }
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

        let mut canvas_action = None;
        egui::Frame::NONE
            .fill(theme::CANVAS.resolve())
            .inner_margin(0)
            .show(ui, |ui| {
                if self.canvas.view.mode == CanvasMode::Canvas {
                    canvas_action = Some(self.canvas_ui(ui));
                } else if self.documents.get(self.active).is_some() {
                    match &mut self.documents[self.active].state {
                        DocumentState::Amino(state) => state.ui(ui, ctx, recipes),
                        DocumentState::Bread(state) => state.ui(ui, ctx, recipes),
                        DocumentState::Lab(state) => {
                            if let LabAction::Create(work) = state.ui(ui, ctx) {
                                if let Err(error) = self.create_lab_document(&work) {
                                    self.report_error(ctx, error);
                                } else {
                                    crate::toast::success(ctx, "Лабораторный расчёт создан");
                                    ctx.request_repaint();
                                }
                            }
                        }
                    }
                } else {
                    self.empty_workspace(ui, &mut new_kind, &mut new_lab);
                }
            });

        if back {
            if let WorkspaceAction::Back = self.request_back() {
                return WorkspaceAction::Back;
            }
        }
        if let Some(mode) = switch_mode {
            self.set_canvas_mode(mode);
            ctx.request_repaint();
        }
        if let Some(result) = canvas_action {
            match result.action {
                canvas::CanvasAction::None => {}
                canvas::CanvasAction::Open(id) => match self.open_document_by_id(&id) {
                    Ok(()) => {
                        self.set_canvas_mode(CanvasMode::Tabs);
                        crate::toast::success(ctx, "Расчёт открыт");
                        ctx.request_repaint();
                    }
                    Err(error) => self.report_error(ctx, error),
                },
                canvas::CanvasAction::Rename(id) => self.begin_document_rename(&id),
            }
        }
        if let Some(index) = rename_tab {
            if let Some(id) = self
                .documents
                .get(index)
                .map(|document| document.entry.id.clone())
            {
                self.begin_document_rename(&id);
            }
        }
        if let Some(index) = activate {
            self.active = index;
            if self.canvas.view.mode == CanvasMode::Canvas {
                self.set_canvas_mode(CanvasMode::Tabs);
            }
        }
        if let Some(index) = close_tab_request {
            self.request_close_tab(index, ctx);
        }
        if save_clicked {
            self.save_active(ctx);
        }
        if let Some(kind) = new_kind.take() {
            self.new_document(kind);
            self.set_canvas_mode(CanvasMode::Tabs);
            crate::toast::success(ctx, "Расчёт создан");
            ctx.request_repaint();
        }
        if new_lab {
            self.open_lab_create();
            ctx.request_repaint();
        }
        if let Some(entry) = reopen {
            match self.reopen_document(&entry) {
                Ok(()) => {
                    self.set_canvas_mode(CanvasMode::Tabs);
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
        if self.document_rename.is_some() {
            self.document_rename_ui(ctx);
        }
        if self.lab_create.is_some() {
            self.lab_create_ui(ctx);
        }
        if self.new_calc_modal.is_some() {
            self.new_calc_ui(ctx);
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
            .backdrop_color(theme::backdrop())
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
            .backdrop_color(theme::backdrop())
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
            .backdrop_color(theme::backdrop())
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

    fn document_rename_ui(&mut self, ctx: &egui::Context) {
        let Some(pending) = self.document_rename.as_ref() else {
            return;
        };
        let progress = theme::overlay_progress(pending.opened_at);
        if progress < 1.0 {
            ctx.request_repaint();
        }
        let mut name = pending.name.clone();
        let mut focus = pending.focus;
        let error = pending.error.clone();
        let mut save = false;
        let mut cancel = false;
        let modal = egui::Modal::new(egui::Id::unique("rename-calculation-modal"))
            .frame(theme::modal_frame())
            .backdrop_color(theme::backdrop())
            .show(ctx, |ui| {
                ui.set_width(470.0);
                ui.set_opacity(progress);
                ui.add_space((1.0 - progress) * 8.0);
                ui.label(RichText::new("Переименовать расчёт").font(theme::display(24.0)));
                ui.add_space(6.0);
                theme::faint(
                    ui,
                    "Имя хранится в документе и сразу обновляет вкладку и пин.",
                );
                ui.add_space(10.0);
                let response = ui.add(
                    egui::TextEdit::singleline(&mut name)
                        .id(egui::Id::unique("rename-calculation-input"))
                        .hint_text("Например, Горох")
                        .desired_width(f32::INFINITY),
                );
                if focus {
                    response.request_focus();
                    focus = false;
                }
                if response.has_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                    save = true;
                }
                if let Some(error) = &error {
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
        if let Some(pending) = &mut self.document_rename {
            pending.name = name;
            pending.focus = focus;
        }
        if save {
            self.apply_document_rename(ctx);
        }
        if cancel {
            self.document_rename = None;
        }
    }

    fn canvas_ui(&mut self, ui: &mut Ui) -> canvas::CanvasResult {
        let cards = self.pin_cards();
        let result = canvas::ui(ui, &mut self.canvas, &mut self.canvas_ui, &cards);
        if result.changed {
            self.persist_canvas();
        }
        result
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
            .backdrop_color(theme::backdrop())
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
                        DocumentKind::Lab => Mode::Lab,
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

    fn new_calc_ui(&mut self, ctx: &egui::Context) {
        let Some(opened_at) = self.new_calc_modal.take() else {
            return;
        };
        let progress = theme::overlay_progress(opened_at);
        if progress < 1.0 {
            ctx.request_repaint();
        }
        let mut chosen = None;
        let mut cancel = false;
        let modal = egui::Modal::new(egui::Id::unique("new-calc-modal"))
            .frame(theme::modal_frame())
            .backdrop_color(theme::backdrop())
            .show(ctx, |ui| {
                ui.set_width(470.0);
                ui.set_opacity(progress);
                ui.add_space((1.0 - progress) * 8.0);
                ui.label(RichText::new("Новый расчёт").font(theme::display(24.0)));
                theme::faint(ui, "Выберите режим. Файл появится только после создания.");
                ui.add_space(10.0);
                for (mode, subtitle) in [
                    (Mode::Amino, "аминокислотный скор и БЦ"),
                    (Mode::Bread, "рецептура, выход и потери"),
                    (Mode::Lab, "лабораторный анализ сырья"),
                ] {
                    if theme::mode_card(ui, ui.available_width(), mode, subtitle).clicked() {
                        chosen = Some(mode);
                    }
                    ui.add_space(6.0);
                }
                ui.add_space(4.0);
                if ui.add(theme::action("Отмена")).clicked() {
                    cancel = true;
                }
            });
        if modal.should_close() {
            cancel = true;
        }
        if let Some(mode) = chosen {
            match mode {
                Mode::Amino => {
                    self.new_document(DocumentKind::Amino);
                    crate::toast::success(ctx, "Расчёт создан");
                    ctx.request_repaint();
                }
                Mode::Bread => {
                    self.new_document(DocumentKind::Bread);
                    crate::toast::success(ctx, "Расчёт создан");
                    ctx.request_repaint();
                }
                Mode::Lab => self.open_lab_create(),
            }
        } else if !cancel {
            self.new_calc_modal = Some(opened_at);
        }
    }

    fn lab_create_ui(&mut self, ctx: &egui::Context) {
        let Some(mut state) = self.lab_create.take() else {
            return;
        };
        let progress = theme::overlay_progress(state.opened_at);
        if progress < 1.0 {
            ctx.request_repaint();
        }
        let mut create = false;
        let mut cancel = false;
        let registry = lab::registry();
        let modal = egui::Modal::new(egui::Id::unique("lab-create-modal"))
            .frame(theme::modal_frame())
            .backdrop_color(theme::backdrop())
            .show(ctx, |ui| {
                ui.set_width(560.0);
                ui.set_opacity(progress);
                ui.add_space((1.0 - progress) * 8.0);
                ui.label(RichText::new("Новый лабораторный расчёт").font(theme::display(24.0)));
                theme::faint(
                    ui,
                    "Слева — работа, справа — выбранная методика. Файл создаётся только кнопкой.",
                );
                ui.add_space(10.0);
                match &registry {
                    Ok(registry) => {
                        ui.horizontal_top(|ui| {
                            ui.vertical(|ui| {
                                ui.set_width(250.0);
                                for work in registry.works() {
                                    let selected = state.selected == work.id;
                                    if theme::mode_choice(
                                        ui,
                                        ui.available_width(),
                                        Mode::Lab,
                                        &work.title,
                                        &format!("Работа {}", work.code),
                                        selected,
                                    )
                                    .clicked()
                                    {
                                        state.selected = work.id.clone();
                                    }
                                    ui.add_space(4.0);
                                }
                            });
                            ui.add_space(14.0);
                            ui.vertical(|ui| {
                                ui.set_width(ui.available_width());
                                if let Some(work) = registry.work(&state.selected) {
                                    ui.label(
                                        RichText::new(&work.title)
                                            .font(theme::ui(16.0, 600))
                                            .color(ACCENT_TEXT.resolve()),
                                    );
                                    theme::faint(ui, format!("Работа {}", work.code));
                                    ui.add_space(6.0);
                                    for reference in &work.reference {
                                        ui.label(
                                            RichText::new(format!(
                                                "{}: {}",
                                                reference.title, reference.body
                                            ))
                                            .font(theme::ui(11.5, 400))
                                            .color(TEXT_DIM.resolve()),
                                        );
                                    }
                                }
                                ui.add_space(12.0);
                                if ui
                                    .add(theme::primary("Создать расчёт").icon(Icon::Plus))
                                    .clicked()
                                {
                                    create = true;
                                }
                            });
                        });
                    }
                    Err(error) => theme::error_banner(ui, error),
                }
                if let Some(error) = &state.error {
                    ui.add_space(8.0);
                    theme::error_banner(ui, error);
                }
                ui.add_space(10.0);
                if ui.add(theme::action("Отмена")).clicked() {
                    cancel = true;
                }
            });
        if modal.should_close() {
            cancel = true;
        }
        if create {
            match self.create_lab_document(&state.selected) {
                Ok(()) => {
                    crate::toast::success(ctx, "Лабораторный расчёт создан");
                    self.lab_create = None;
                    ctx.request_repaint();
                }
                Err(error) => {
                    state.error = Some(error);
                    self.lab_create = Some(state);
                }
            }
        } else if !cancel {
            self.lab_create = Some(state);
        }
    }

    fn empty_workspace(
        &mut self,
        ui: &mut Ui,
        new_kind: &mut Option<DocumentKind>,
        new_lab: &mut bool,
    ) {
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
                            "Добавьте расчёт КРАС/БЦ, BreadCalc или анализ сырья. Документы сохраняются отдельно."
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
                    ui.add_space(8.0);
                    let lab = theme::mode_card(
                        ui,
                        ui.available_width(),
                        Mode::Lab,
                        "анализ сырья: влага, экстракт, кислотность, цвет",
                    );
                    if lab.clicked() {
                        *new_lab = true;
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
    fn lab_document_opens_closes_and_reopens() {
        let root = temp_dir("lab-open");
        Folder::init(&root, "Лаборатория", true).unwrap();
        let mut folder = Folder::open(&root).unwrap();
        let entry = DocumentEntry::new(DocumentKind::Lab, "Образец 1");
        let mut input = lab_core::WorkInput::new();
        input
            .set_common("malt_type", lab_core::Value::Choice("fermented".into()))
            .set_common("d_wort", lab_core::Value::Number(1.01968))
            .set_block("w2.2", "method", lab_core::Value::Choice("cold".into()))
            .set_block("w2.3", "V", lab_core::Value::Number(1.0))
            .set_block("w2.4", "V1", lab_core::Value::Number(1.0))
            .set_block("w2.4", "V2", lab_core::Value::Number(10.0));
        input.series_row(
            "w2.1",
            "weighings",
            lab_core::SeriesRow::from_pairs([
                ("m_empty", 20.0),
                ("m_before", 25.0),
                ("m_after", 24.5),
            ]),
        );
        let document = workspace_core::LabDocument::from_work_input("w2", "Образец 1", &input);
        folder
            .write_document(&entry, &Calculation::Lab(document))
            .unwrap();
        folder.add_document(entry.clone()).unwrap();
        assert!(!root.join("canvas.json").exists());

        let mut workspace = WorkspaceState::open(&root).unwrap();
        assert_eq!(workspace.documents.len(), 1);
        assert_eq!(workspace.documents[0].state.kind(), DocumentKind::Lab);
        assert_eq!(workspace.documents[0].state.title(), "Образец 1");
        assert!(workspace.documents[0]
            .state
            .key_result()
            .unwrap()
            .contains("59,1"));
        assert!(workspace.closed_entries().is_empty());
        assert_eq!(workspace.folder.manifest.version, 2);
        let pins = workspace.pin_cards();
        assert_eq!(pins.len(), 1);
        assert_eq!(pins[0].subtitle, "Солод ржаной сухой");
        assert!(!root.join("canvas.json").exists());

        workspace.remove_open(0);
        assert!(workspace.documents.is_empty());
        assert_eq!(workspace.closed_entries().len(), 1);
        let closed = workspace.closed_results.get(&entry.id).unwrap();
        assert!(closed.key_result.as_deref().unwrap_or("").contains("59,1"));
        assert_eq!(closed.work_title.as_deref(), Some("Солод ржаной сухой"));

        workspace.reopen_document(&entry).unwrap();
        assert_eq!(workspace.documents.len(), 1);
        assert_eq!(workspace.documents[0].state.title(), "Образец 1");
        workspace
            .rename_document(&entry.id, "Новый образец")
            .unwrap();
        let renamed = workspace.folder.read_document(&entry).unwrap();
        assert_eq!(renamed.title(), "Новый образец");
        let stored = workspace
            .folder
            .manifest
            .documents
            .iter()
            .find(|entry| entry.id == workspace.documents[0].entry.id)
            .unwrap();
        assert_eq!(stored.title, "Новый образец");

        workspace.new_document(DocumentKind::Lab);
        assert!(workspace.lab_create.is_some());
        assert_eq!(workspace.folder.manifest.documents.len(), 1);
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
    fn lab_creation_is_explicit_and_supports_many_samples() {
        let root = temp_dir("lab-create");
        Folder::init(&root, "Лаборатория", true).unwrap();
        let mut workspace = WorkspaceState::open(&root).unwrap();
        assert_eq!(workspace.folder.manifest.version, 1);
        assert_eq!(workspace.folder.manifest.documents.len(), 0);
        assert!(!root.join("canvas.json").exists());

        workspace.new_document(DocumentKind::Lab);
        assert!(workspace.lab_create.is_some());
        assert!(workspace.documents.is_empty());
        assert_eq!(workspace.folder.manifest.documents.len(), 0);
        workspace.lab_create = None;

        workspace.create_lab_document("w2").unwrap();
        assert_eq!(workspace.documents.len(), 1);
        assert_eq!(workspace.documents[0].state.kind(), DocumentKind::Lab);
        assert_eq!(workspace.documents[0].state.title(), "Солод ржаной сухой");
        assert_eq!(
            workspace.documents[0].state.key_result().as_deref(),
            Some("—")
        );
        assert_eq!(workspace.folder.manifest.version, 2);
        let first = workspace.folder.manifest.documents[0].clone();
        assert_eq!(first.kind, DocumentKind::Lab);
        assert!(workspace.folder.document_path(&first).unwrap().exists());
        assert!(root.join("canvas.json").exists());

        workspace.create_lab_document("w2").unwrap();
        assert_eq!(workspace.documents.len(), 2);
        assert_eq!(
            workspace.documents[1].state.title(),
            "Солод ржаной сухой (2)"
        );
        assert_eq!(workspace.folder.manifest.documents.len(), 2);
        assert_eq!(workspace.pin_cards().len(), 2);
        assert!(workspace
            .pin_cards()
            .iter()
            .all(|pin| pin.subtitle == "Солод ржаной сухой"));
        workspace.save_document(0).unwrap();
        workspace.save_document(1).unwrap();
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn invalid_lab_document_does_not_block_other_documents() {
        let root = temp_dir("lab-invalid");
        Folder::init(&root, "Лаборатория", true).unwrap();
        let mut folder = Folder::open(&root).unwrap();
        let valid_entry = DocumentEntry::new(DocumentKind::Amino, "Горох");
        let valid = workspace_core::AminoDocument::from_input(&amino_core::Input {
            name: "Горох".into(),
            protein_per_100g: 20.5,
            amounts_mg_per_100g: [1010.0, 1090.0, 1650.0, 1550.0, 455.0, 840.0, 260.0, 1700.0],
        });
        folder
            .write_document(&valid_entry, &Calculation::Amino(valid))
            .unwrap();
        folder.add_document(valid_entry).unwrap();

        let bad_entry = DocumentEntry::new(DocumentKind::Lab, "Плохой образец");
        let bad_path = folder.document_path(&bad_entry).unwrap();
        std::fs::create_dir_all(bad_path.parent().unwrap()).unwrap();
        let raw = r#"{"version":1,"work":"w9","name":"Плохой образец","common":{},"blocks":{}}"#;
        std::fs::write(&bad_path, raw).unwrap();
        folder.add_document(bad_entry.clone()).unwrap();

        let mut workspace = WorkspaceState::open(&root).unwrap();
        assert_eq!(workspace.documents.len(), 1);
        assert_eq!(workspace.documents[0].state.kind(), DocumentKind::Amino);
        let error = workspace.error.clone().unwrap_or_default();
        assert!(error.contains("Плохой образец"), "{error}");
        assert!(error.contains("неизвестная лабораторная работа"), "{error}");
        assert_eq!(workspace.folder.manifest.documents.len(), 2);
        assert!(workspace
            .closed_entries()
            .iter()
            .any(|entry| entry.id == bad_entry.id));
        let reopen = workspace.open_document_by_id(&bad_entry.id).unwrap_err();
        assert!(reopen.contains("Плохой образец"), "{reopen}");
        assert_eq!(std::fs::read_to_string(&bad_path).unwrap(), raw);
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

    #[test]
    fn new_document_gets_pin_on_canvas() {
        let root = temp_dir("canvas-new-pin");
        Folder::init(&root, "Полотно", true).unwrap();
        let mut workspace = WorkspaceState::open(&root).unwrap();
        assert!(workspace.canvas.pins.is_empty());

        workspace.new_document(DocumentKind::Amino);
        workspace.new_document(DocumentKind::Bread);
        assert_eq!(workspace.canvas.pins.len(), 2);
        let amino_id = workspace.documents[0].entry.id.clone();
        assert!(workspace
            .canvas
            .pins
            .iter()
            .any(|pin| pin.document_id == amino_id));
        assert!(root.join(canvas::CANVAS_FILE).exists());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn rename_open_clean_calculation_saves_immediately() {
        let root = temp_dir("rename-open-clean");
        Folder::init(&root, "Имена", true).unwrap();
        let mut workspace = WorkspaceState::open(&root).unwrap();
        workspace.new_document(DocumentKind::Amino);
        let id = workspace.documents[0].entry.id.clone();
        assert!(!workspace.documents[0].state.is_dirty());

        workspace
            .rename_document(&id, "Горох лабораторный")
            .unwrap();
        assert_eq!(workspace.documents[0].state.title(), "Горох лабораторный");
        assert!(!workspace.documents[0].state.is_dirty());

        let entry = workspace.documents[0].entry.clone();
        let Calculation::Amino(document) = workspace.folder.read_document(&entry).unwrap() else {
            panic!("ожидался КРАС/БЦ");
        };
        assert_eq!(document.name, "Горох лабораторный");
        assert_eq!(entry.title, "Горох лабораторный");
        assert_eq!(
            workspace
                .folder
                .manifest
                .documents
                .iter()
                .find(|entry| entry.id == id)
                .unwrap()
                .title,
            "Горох лабораторный"
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn rename_open_dirty_calculation_waits_for_save() {
        let root = temp_dir("rename-open-dirty");
        Folder::init(&root, "Черновик", true).unwrap();
        let mut workspace = WorkspaceState::open(&root).unwrap();
        workspace.new_document(DocumentKind::Amino);
        let id = workspace.documents[0].entry.id.clone();
        let DocumentState::Amino(state) = &mut workspace.documents[0].state else {
            panic!("ожидался КРАС/БЦ");
        };
        state.set_title("Черновик");
        assert!(workspace.documents[0].state.is_dirty());

        workspace.rename_document(&id, "Горох черновой").unwrap();
        assert_eq!(workspace.documents[0].state.title(), "Горох черновой");
        assert!(workspace.documents[0].state.is_dirty());

        let entry = workspace.documents[0].entry.clone();
        let Calculation::Amino(document) = workspace.folder.read_document(&entry).unwrap() else {
            panic!("ожидался КРАС/БЦ");
        };
        assert_eq!(document.name, "Горох", "файл ждёт Ctrl+S");

        workspace.save_document(0).unwrap();
        assert!(!workspace.documents[0].state.is_dirty());
        let entry = workspace.documents[0].entry.clone();
        let Calculation::Amino(document) = workspace.folder.read_document(&entry).unwrap() else {
            panic!("ожидался КРАС/БЦ");
        };
        assert_eq!(document.name, "Горох черновой");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn rename_closed_calculation_updates_file_and_manifest() {
        let root = temp_dir("rename-closed");
        Folder::init(&root, "Закрытые", true).unwrap();
        let mut workspace = WorkspaceState::open(&root).unwrap();
        workspace.new_document(DocumentKind::Bread);
        let id = workspace.documents[0].entry.id.clone();
        let entry = workspace.documents[0].entry.clone();
        workspace.remove_open(0);
        assert!(workspace.documents.is_empty());
        let cards = workspace.pin_cards();
        assert_eq!(cards.len(), 1);
        assert!(!cards[0].open);
        assert!(cards[0].key_result.is_some(), "результат закрытого расчёта");

        workspace
            .rename_document(&id, "Закрытая рецептура")
            .unwrap();
        let Calculation::Bread(document) = workspace.folder.read_document(&entry).unwrap() else {
            panic!("ожидался BreadCalc");
        };
        assert_eq!(document.name, "Закрытая рецептура");
        assert_eq!(
            workspace
                .folder
                .manifest
                .documents
                .iter()
                .find(|entry| entry.id == id)
                .unwrap()
                .title,
            "Закрытая рецептура"
        );

        let reopened = WorkspaceState::open(&root).unwrap();
        assert!(reopened
            .documents
            .iter()
            .any(|document| document.state.title() == "Закрытая рецептура"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn rename_rejects_empty_and_duplicate_names() {
        let root = temp_dir("rename-invalid");
        Folder::init(&root, "Ошибки имён", true).unwrap();
        let mut workspace = WorkspaceState::open(&root).unwrap();
        workspace.new_document(DocumentKind::Amino);
        workspace.new_document(DocumentKind::Bread);
        let first = workspace.documents[0].state.title();
        let second_id = workspace.documents[1].entry.id.clone();
        let second_title = workspace.documents[1].state.title();

        let error = workspace.rename_document(&second_id, "   ").unwrap_err();
        assert!(error.contains("пустым"), "{error}");
        let error = workspace.rename_document(&second_id, &first).unwrap_err();
        assert!(error.contains("уже есть"), "{error}");
        let error = workspace
            .rename_document(&second_id, &first.to_uppercase())
            .unwrap_err();
        assert!(error.contains("уже есть"), "{error}");
        assert_eq!(workspace.documents[1].state.title(), second_title);
        assert!(
            workspace.rename_document(&second_id, &second_title).is_ok(),
            "переименование в собственное имя — no-op"
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn ctrl_w_closes_clean_active_tab() {
        let root = temp_dir("ctrl-w");
        Folder::init(&root, "Закрытие", true).unwrap();
        let mut workspace = WorkspaceState::open(&root).unwrap();
        workspace.new_document(DocumentKind::Amino);
        assert_eq!(workspace.documents.len(), 1);
        let mut recipes = UserRecipes::default();
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let modifiers = egui::Modifiers {
            ctrl: true,
            command: true,
            ..Default::default()
        };
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(1280.0, 820.0),
            )),
            events: vec![
                egui::Event::ModifiersChanged(modifiers),
                egui::Event::Key {
                    key: egui::Key::W,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers,
                },
            ],
            ..Default::default()
        };
        let output = ctx.run_ui(input, |ui| {
            let ctx = ui.ctx().clone();
            let _ = workspace.ui(ui, &ctx, &mut recipes);
        });
        output.drop_without_applying_deltas();
        assert!(workspace.documents.is_empty());
        assert_eq!(workspace.folder.manifest.documents.len(), 1);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn lab_create_modal_escape_does_not_create_file() {
        let root = temp_dir("lab-create-modal");
        Folder::init(&root, "Лаборатория", true).unwrap();
        let mut workspace = WorkspaceState::open(&root).unwrap();
        workspace.open_lab_create();
        assert!(workspace.lab_create.is_some());
        let mut recipes = UserRecipes::default();
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let screen = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1280.0, 820.0));
        let input = egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        };
        let output = ctx.run_ui(input, |ui| {
            let ctx = ui.ctx().clone();
            let _ = workspace.ui(ui, &ctx, &mut recipes);
        });
        output.drop_without_applying_deltas();
        assert!(workspace.lab_create.is_some());
        assert!(workspace.documents.is_empty());
        assert_eq!(workspace.folder.manifest.documents.len(), 0);

        let modifiers = egui::Modifiers::default();
        let input = egui::RawInput {
            screen_rect: Some(screen),
            events: vec![
                egui::Event::ModifiersChanged(modifiers),
                egui::Event::Key {
                    key: egui::Key::Escape,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers,
                },
            ],
            ..Default::default()
        };
        let output = ctx.run_ui(input, |ui| {
            let ctx = ui.ctx().clone();
            let _ = workspace.ui(ui, &ctx, &mut recipes);
        });
        output.drop_without_applying_deltas();
        assert!(workspace.lab_create.is_none());
        assert!(workspace.documents.is_empty());
        assert_eq!(workspace.folder.manifest.documents.len(), 0);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn ctrl_n_opens_new_calculation_modal() {
        let root = temp_dir("ctrl-n");
        Folder::init(&root, "Новый расчёт", true).unwrap();
        let mut workspace = WorkspaceState::open(&root).unwrap();
        let mut recipes = UserRecipes::default();
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let modifiers = egui::Modifiers {
            ctrl: true,
            command: true,
            ..Default::default()
        };
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(1280.0, 820.0),
            )),
            events: vec![
                egui::Event::ModifiersChanged(modifiers),
                egui::Event::Key {
                    key: egui::Key::N,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers,
                },
            ],
            ..Default::default()
        };
        let output = ctx.run_ui(input, |ui| {
            let ctx = ui.ctx().clone();
            let _ = workspace.ui(ui, &ctx, &mut recipes);
        });
        output.drop_without_applying_deltas();
        assert!(workspace.new_calc_modal.is_some());
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(1280.0, 820.0),
            )),
            ..Default::default()
        };
        let output = ctx.run_ui(input, |ui| {
            let ctx = ui.ctx().clone();
            let _ = workspace.ui(ui, &ctx, &mut recipes);
        });
        output.drop_without_applying_deltas();
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn lab_ui_smoke_wide_and_narrow() {
        let root = temp_dir("lab-ui");
        Folder::init(&root, "Лаборатория", true).unwrap();
        let mut workspace = WorkspaceState::open(&root).unwrap();
        workspace.create_lab_document("w2").unwrap();
        let mut recipes = UserRecipes::default();
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        for size in [egui::vec2(1280.0, 820.0), egui::vec2(900.0, 620.0)] {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), size)),
                ..Default::default()
            };
            let output = ctx.run_ui(input, |ui| {
                let ctx = ui.ctx().clone();
                let _ = workspace.ui(ui, &ctx, &mut recipes);
            });
            output.drop_without_applying_deltas();
        }
        assert_eq!(workspace.documents.len(), 1);
        assert_eq!(workspace.documents[0].state.kind(), DocumentKind::Lab);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn canvas_ui_smoke_runs_and_persists() {
        let root = temp_dir("canvas-ui");
        Folder::init(&root, "Полотно", true).unwrap();
        let mut workspace = WorkspaceState::open(&root).unwrap();
        workspace.new_document(DocumentKind::Amino);
        workspace.new_document(DocumentKind::Bread);
        workspace.canvas.view.mode = CanvasMode::Canvas;

        let mut recipes = UserRecipes::default();
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(1280.0, 820.0),
            )),
            ..Default::default()
        };
        let output = ctx.run_ui(input, |ui| {
            let ctx = ui.ctx().clone();
            let _ = workspace.ui(ui, &ctx, &mut recipes);
        });
        output.drop_without_applying_deltas();

        assert_eq!(workspace.canvas.view.mode, CanvasMode::Canvas);
        assert_eq!(workspace.canvas.pins.len(), 2);
        let (saved, found) = Canvas::load(&root);
        assert!(found, "canvas.json записан");
        assert_eq!(saved.pins.len(), 2);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn corrupt_canvas_is_not_rewritten_until_canvas_changes() {
        let root = temp_dir("canvas-corrupt");
        Folder::init(&root, "Полотно", true).unwrap();
        let mut workspace = WorkspaceState::open(&root).unwrap();
        workspace.new_document(DocumentKind::Amino);
        let path = root.join(canvas::CANVAS_FILE);
        let corrupt = b"{not a canvas";
        std::fs::write(&path, corrupt).unwrap();

        let mut workspace = WorkspaceState::open(&root).unwrap();
        workspace.canvas.view.mode = CanvasMode::Canvas;
        workspace.canvas_ui.needs_center = true;
        let mut recipes = UserRecipes::default();
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(1280.0, 820.0),
            )),
            ..Default::default()
        };
        let output = ctx.run_ui(input, |ui| {
            let ctx = ui.ctx().clone();
            let _ = workspace.ui(ui, &ctx, &mut recipes);
        });
        output.drop_without_applying_deltas();

        assert_eq!(
            std::fs::read(&path).unwrap(),
            corrupt,
            "повреждённый файл не перезаписывается до правки полотна"
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn canvas_pin_opens_closed_document() {
        let root = temp_dir("canvas-reopen");
        Folder::init(&root, "Пины", true).unwrap();
        let mut workspace = WorkspaceState::open(&root).unwrap();
        workspace.new_document(DocumentKind::Amino);
        let id = workspace.documents[0].entry.id.clone();
        workspace.remove_open(0);
        assert!(workspace.documents.is_empty());

        workspace.open_document_by_id(&id).unwrap();
        assert_eq!(workspace.documents.len(), 1);
        assert_eq!(workspace.active, 0);
        assert_eq!(workspace.documents[0].entry.id, id);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn canvas_ctrl_zero_resets_zoom_and_centers() {
        let root = temp_dir("canvas-ctrl-zero");
        Folder::init(&root, "Масштаб", true).unwrap();
        let mut workspace = WorkspaceState::open(&root).unwrap();
        workspace.new_document(DocumentKind::Amino);
        workspace.canvas.view.mode = CanvasMode::Canvas;
        workspace.canvas.view.zoom = 1.8;
        workspace.canvas.view.pan_x = 0.0;
        workspace.canvas.view.pan_y = 0.0;

        let mut recipes = UserRecipes::default();
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let modifiers = egui::Modifiers {
            ctrl: true,
            command: true,
            ..Default::default()
        };
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(1280.0, 820.0),
            )),
            events: vec![
                egui::Event::ModifiersChanged(modifiers),
                egui::Event::Key {
                    key: egui::Key::Num0,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers,
                },
            ],
            ..Default::default()
        };
        let output = ctx.run_ui(input, |ui| {
            let ctx = ui.ctx().clone();
            let _ = workspace.ui(ui, &ctx, &mut recipes);
        });
        output.drop_without_applying_deltas();

        assert_eq!(workspace.canvas.view.zoom, 1.0);
        assert_ne!(workspace.canvas.view.pan_x, 0.0, "содержимое центрировано");
        let (saved, found) = Canvas::load(&root);
        assert!(found);
        assert_eq!(saved.view.zoom, 1.0);
        assert_eq!(saved.view.pan_x, workspace.canvas.view.pan_x);
        let _ = std::fs::remove_dir_all(root);
    }
}
