//! Лабораторный экран: работы, поля, результат, формулы и справочник.
//!
//! Экран строится из `Work`, `Block`, `FieldKind`, `FieldSource` и `WorkResult`.
//! Никаких веток по конкретной работе здесь нет.

use std::collections::BTreeMap;
use std::path::PathBuf;

use eframe::egui::{self, Align, Label, Layout, RichText, ScrollArea, TextEdit, Ui};
use lab_core::{
    choice_available, field_default, field_visible, format_decimal_ru, render_html, render_txt,
    ChoiceOption, Field, FieldKind, FieldSource, NormStatus, Registry, ReportModel, Step, StepKind,
    Value, Work, WorkInput, WorkResult,
};

use crate::files::{FileTask, Format};
use crate::icons::{self, Icon, IconButton};
use crate::theme::{self, Mode, ACCENT_TEXT, DANGER, TEXT, TEXT_DIM, TEXT_FAINT, WARNING};

const SIDEBAR_WIDTH: f32 = 232.0;
const TWO_COLUMNS_MIN: f32 = 980.0;

/// Действие экрана, которое выполняет рабочая папка.
pub enum LabAction {
    None,
    Create(String),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LabTab {
    Result,
    Formulas,
    Reference,
}

#[derive(Clone, Debug)]
struct SeriesDraft {
    cells: BTreeMap<String, String>,
}

#[derive(Clone, Debug)]
enum DraftValue {
    Number(String),
    Flag(bool),
    Choice(Option<String>),
    Series(Vec<SeriesDraft>),
}

#[derive(Clone, Debug, Default)]
struct ParsedDrafts {
    common: BTreeMap<String, Value>,
    blocks: BTreeMap<String, BTreeMap<String, Value>>,
    errors: BTreeMap<String, String>,
}

/// Снимок закрытого лабораторного пина: без чтения JSON в отрисовке.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LabPreview {
    pub work_title: String,
    pub key_result: String,
}

/// Проверенный реестр лабораторного режима.
pub fn registry() -> Result<&'static Registry, String> {
    let registry = lab_core::default_registry();
    registry
        .validate()
        .map_err(|error| format!("Лабораторный режим недоступен: {error}"))?;
    Ok(registry)
}

/// Ключ поля для ошибок и стабильных id.
fn field_key(block: Option<&str>, field: &str) -> String {
    match block {
        Some(block) => format!("{block}:{field}"),
        None => format!("common:{field}"),
    }
}

fn parse_number(text: &str) -> Result<Option<f64>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let normalized = text.replace(',', ".");
    let value = normalized
        .parse::<f64>()
        .map_err(|_| "Введите число, например 12,5".to_string())?;
    if value.is_finite() {
        Ok(Some(value))
    } else {
        Err("Число должно быть конечным".to_string())
    }
}

impl DraftValue {
    fn empty(field: &Field) -> Self {
        match &field.kind {
            FieldKind::Number => Self::Number(String::new()),
            FieldKind::Flag => Self::Flag(false),
            FieldKind::Choice { .. } => Self::Choice(None),
            FieldKind::Series {
                columns, min_rows, ..
            } => {
                let rows = (0..(*min_rows).max(1))
                    .map(|_| SeriesDraft {
                        cells: columns
                            .iter()
                            .map(|column| (column.id.clone(), String::new()))
                            .collect(),
                    })
                    .collect();
                Self::Series(rows)
            }
        }
    }

    fn from_value(field: &Field, value: &Value) -> Self {
        match value {
            Value::Number(number) => {
                Self::Number(format_decimal_ru(*number, field.decimals as u32))
            }
            Value::Flag(flag) => Self::Flag(*flag),
            Value::Choice(choice) => Self::Choice(Some(choice.clone())),
            Value::Series(rows) => {
                let columns = field.kind.columns();
                let rows = rows
                    .iter()
                    .map(|row| SeriesDraft {
                        cells: columns
                            .iter()
                            .map(|column| {
                                let text = row.get(&column.id).map_or_else(String::new, |value| {
                                    format_decimal_ru(value, column.decimals as u32)
                                });
                                (column.id.clone(), text)
                            })
                            .collect(),
                    })
                    .collect();
                Self::Series(rows)
            }
        }
    }

    /// `Ok(None)` — поле пустое, `Err` — неразбираемый текст.
    fn parse(&self, field: &Field) -> Result<Option<Value>, Vec<String>> {
        match (self, &field.kind) {
            (Self::Number(text), FieldKind::Number) => match parse_number(text) {
                Ok(Some(value)) => Ok(Some(Value::Number(value))),
                Ok(None) => Ok(None),
                Err(error) => Err(vec![error]),
            },
            (Self::Flag(flag), FieldKind::Flag) => Ok(Some(Value::Flag(*flag))),
            (Self::Choice(choice), FieldKind::Choice { .. }) => match choice {
                None => Ok(None),
                Some(choice) => {
                    if field
                        .kind
                        .options()
                        .iter()
                        .any(|option| option.value == *choice)
                    {
                        Ok(Some(Value::Choice(choice.clone())))
                    } else {
                        Err(vec![format!("недопустимый вариант «{choice}»")])
                    }
                }
            },
            (Self::Series(rows), FieldKind::Series { columns, .. }) => {
                let mut errors = Vec::new();
                let mut values = Vec::new();
                for (row_index, row) in rows.iter().enumerate() {
                    let mut cells = BTreeMap::new();
                    for column in columns {
                        let Some(text) = row.cells.get(&column.id) else {
                            continue;
                        };
                        if text.trim().is_empty() {
                            continue;
                        }
                        match parse_number(text) {
                            Ok(Some(value)) => {
                                cells.insert(column.id.clone(), value);
                            }
                            Ok(None) => {}
                            Err(error) => errors.push(format!(
                                "строка {}, {}: {error}",
                                row_index + 1,
                                column.label
                            )),
                        }
                    }
                    if !cells.is_empty() {
                        values.push(lab_core::SeriesRow { cells });
                    }
                }
                if errors.is_empty() {
                    if values.is_empty() {
                        Ok(None)
                    } else {
                        Ok(Some(Value::Series(values)))
                    }
                } else {
                    Err(errors)
                }
            }
            _ => Err(vec!["тип значения не совпадает с полем".to_string()]),
        }
    }
}

pub struct LabState {
    work: Work,
    name: String,
    common: BTreeMap<String, DraftValue>,
    blocks: BTreeMap<String, BTreeMap<String, DraftValue>>,
    selected_work: String,
    tab: LabTab,
    input: WorkInput,
    result: WorkResult,
    errors: BTreeMap<String, String>,
    parse_error: Option<String>,
    banner: Option<String>,
    dirty: bool,
    save_txt: Option<FileTask<PathBuf>>,
    save_html: Option<FileTask<PathBuf>>,
}

impl LabState {
    pub fn new(work: Work, name: impl Into<String>) -> Self {
        let mut state = Self::blank(work, name.into());
        state.recalculate();
        state.dirty = true;
        state
    }

    pub fn from_document(document: &workspace_core::LabDocument) -> Result<Self, String> {
        let registry = registry()?;
        let work = registry
            .work(&document.work)
            .cloned()
            .ok_or_else(|| format!("неизвестная лабораторная работа «{}»", document.work))?;
        let mut state = Self::blank(work, document.name.clone());
        state.fill_from_document(document);
        state.dirty = false;
        state.recalculate();
        Ok(state)
    }

    fn blank(work: Work, name: String) -> Self {
        let selected_work = work.id.clone();
        let common = work
            .common
            .iter()
            .map(|field| (field.id.clone(), DraftValue::empty(field)))
            .collect();
        let blocks = work
            .blocks
            .iter()
            .map(|block| {
                let fields = block
                    .fields
                    .iter()
                    .filter(|field| matches!(field.source, FieldSource::Manual))
                    .map(|field| (field.id.clone(), DraftValue::empty(field)))
                    .collect();
                (block.id.clone(), fields)
            })
            .collect();
        let mut state = Self {
            work,
            name,
            common,
            blocks,
            selected_work,
            tab: LabTab::Result,
            input: WorkInput::new(),
            result: WorkResult {
                work: String::new(),
                blocks: Vec::new(),
                key: None,
                complete: false,
                issues: Vec::new(),
            },
            errors: BTreeMap::new(),
            parse_error: None,
            banner: None,
            dirty: false,
            save_txt: None,
            save_html: None,
        };
        state.result = lab_core::evaluate(&state.work, &state.input);
        state
    }

    fn fill_from_document(&mut self, document: &workspace_core::LabDocument) {
        for field in &self.work.common {
            if let Some(value) = document.common.get(&field.id) {
                self.common.insert(
                    field.id.clone(),
                    DraftValue::from_value(field, &value.to_value()),
                );
            }
        }
        for block in &self.work.blocks {
            if let Some(fields) = document.blocks.get(&block.id) {
                for field in &block.fields {
                    if !matches!(field.source, FieldSource::Manual) {
                        continue;
                    }
                    let Some(value) = fields.get(&field.id) else {
                        continue;
                    };
                    if let Some(map) = self.blocks.get_mut(&block.id) {
                        map.insert(
                            field.id.clone(),
                            DraftValue::from_value(field, &value.to_value()),
                        );
                    }
                }
            }
        }
        self.ensure_series_rows();
    }

    fn ensure_series_rows(&mut self) {
        for field in &self.work.common {
            if let FieldKind::Series {
                columns, min_rows, ..
            } = &field.kind
            {
                if let Some(DraftValue::Series(rows)) = self.common.get_mut(&field.id) {
                    while rows.len() < (*min_rows).max(1) {
                        rows.push(SeriesDraft {
                            cells: columns
                                .iter()
                                .map(|column| (column.id.clone(), String::new()))
                                .collect(),
                        });
                    }
                }
            }
        }
        for block in &self.work.blocks {
            for field in &block.fields {
                let FieldKind::Series {
                    columns, min_rows, ..
                } = &field.kind
                else {
                    continue;
                };
                if let Some(DraftValue::Series(rows)) = self
                    .blocks
                    .get_mut(&block.id)
                    .and_then(|fields| fields.get_mut(&field.id))
                {
                    while rows.len() < (*min_rows).max(1) {
                        rows.push(SeriesDraft {
                            cells: columns
                                .iter()
                                .map(|column| (column.id.clone(), String::new()))
                                .collect(),
                        });
                    }
                }
            }
        }
    }

    pub fn title(&self) -> String {
        let name = self.name.trim();
        if name.is_empty() {
            self.work.title.clone()
        } else {
            name.to_string()
        }
    }

    pub fn work_title(&self) -> &str {
        &self.work.title
    }

    pub fn set_title(&mut self, title: impl Into<String>) {
        self.name = title.into();
        self.dirty = true;
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn mark_clean(&mut self) {
        self.dirty = false;
    }

    pub fn key_result(&self) -> String {
        key_result_text(&self.result)
    }

    pub fn event_selected(&self, work_id: &str) -> bool {
        self.selected_work == work_id
    }

    pub fn select_work(&mut self, work_id: impl Into<String>) {
        self.selected_work = work_id.into();
    }

    pub fn recalculate(&mut self) {
        let parsed = self.parse_all();
        self.input = self.build_input(&parsed);
        self.result = lab_core::evaluate(&self.work, &self.input);
        self.parse_error = if parsed.errors.is_empty() {
            None
        } else {
            Some(format!(
                "Есть ошибки разбора: {} поле(й). Исправьте выделенные значения.",
                parsed.errors.len()
            ))
        };
        self.errors = parsed.errors;
        for block in &self.result.blocks {
            for issue in &block.issues {
                if matches!(
                    issue.kind,
                    lab_core::IssueKind::Field(lab_core::FieldError::Missing)
                ) {
                    continue;
                }
                let Some(field) = &issue.field else {
                    continue;
                };
                let key = if self.work.common_field(field).is_some() {
                    field_key(None, field)
                } else {
                    field_key(Some(&block.id), field)
                };
                self.errors
                    .entry(key)
                    .or_insert_with(|| issue.message.clone());
            }
        }
    }

    pub fn document(&self) -> Result<workspace_core::LabDocument, String> {
        let name = self.name.trim();
        if name.is_empty() {
            return Err("Укажите название образца".to_string());
        }
        if let Some(error) = &self.parse_error {
            return Err(error.clone());
        }
        let parsed = self.parse_all();
        if !parsed.errors.is_empty() {
            return Err("Исправьте поля с ошибками разбора перед сохранением".to_string());
        }
        let mut document = workspace_core::LabDocument::new(self.work.id.clone(), name);
        for (field, value) in parsed.common {
            document
                .common
                .insert(field, workspace_core::LabValue::from_value(&value));
        }
        for (block, fields) in parsed.blocks {
            if fields.is_empty() {
                continue;
            }
            document.blocks.insert(
                block,
                fields
                    .into_iter()
                    .map(|(field, value)| (field, workspace_core::LabValue::from_value(&value)))
                    .collect(),
            );
        }
        document.validate()?;
        Ok(document)
    }

    fn parse_all(&self) -> ParsedDrafts {
        let mut parsed = ParsedDrafts::default();
        for field in &self.work.common {
            let Some(draft) = self.common.get(&field.id) else {
                continue;
            };
            match draft.parse(field) {
                Ok(Some(value)) => {
                    parsed.common.insert(field.id.clone(), value);
                }
                Ok(None) => {}
                Err(errors) => {
                    parsed
                        .errors
                        .insert(field_key(None, &field.id), errors.join("; "));
                }
            }
        }
        for block in &self.work.blocks {
            let mut fields = BTreeMap::new();
            for field in &block.fields {
                if !matches!(field.source, FieldSource::Manual) {
                    continue;
                }
                let Some(draft) = self
                    .blocks
                    .get(&block.id)
                    .and_then(|values| values.get(&field.id))
                else {
                    continue;
                };
                match draft.parse(field) {
                    Ok(Some(value)) => {
                        fields.insert(field.id.clone(), value);
                    }
                    Ok(None) => {}
                    Err(errors) => {
                        parsed
                            .errors
                            .insert(field_key(Some(&block.id), &field.id), errors.join("; "));
                    }
                }
            }
            if !fields.is_empty() {
                parsed.blocks.insert(block.id.clone(), fields);
            }
        }
        parsed
    }

    fn build_input(&self, parsed: &ParsedDrafts) -> WorkInput {
        let mut input = WorkInput::new();
        for (field, value) in &parsed.common {
            input.common.insert(field.clone(), value.clone());
        }
        let mut context = parsed.common.clone();
        for field in &self.work.common {
            if !context.contains_key(&field.id) {
                if let Some(value) = field_default(field, &context) {
                    context.insert(field.id.clone(), value);
                }
            }
        }
        for block in &self.work.blocks {
            let mut values = BTreeMap::new();
            for field in &block.fields {
                if !matches!(field.source, FieldSource::Manual) {
                    continue;
                }
                if let Some(value) = parsed
                    .blocks
                    .get(&block.id)
                    .and_then(|fields| fields.get(&field.id))
                {
                    context.insert(field.id.clone(), value.clone());
                    if field_visible(field, &context) {
                        values.insert(field.id.clone(), value.clone());
                    }
                } else if let Some(value) = field_default(field, &context) {
                    context.insert(field.id.clone(), value);
                }
            }
            if !values.is_empty() {
                input.blocks.insert(block.id.clone(), values);
            }
        }
        input
    }

    fn effective_context(&self) -> BTreeMap<String, Value> {
        let mut context = self.input.common.clone();
        for block in &self.result.blocks {
            for echo in &block.input_echo {
                context.insert(echo.field.clone(), echo.value.clone());
            }
        }
        context
    }

    fn report_model(&self) -> ReportModel {
        ReportModel::build(
            &self.work,
            &self.title(),
            &self.input,
            &self.result,
            self.parse_error.as_deref(),
        )
    }

    pub fn poll_tasks(&mut self, ctx: &egui::Context) {
        match FileTask::take_finished(&mut self.save_txt) {
            Some(Ok(Some(_))) => {
                self.banner = None;
                crate::toast::success(ctx, "TXT-отчёт готов");
            }
            Some(Ok(None)) => crate::toast::info(ctx, "Сохранение отменено"),
            Some(Err(error)) => {
                crate::toast::error(ctx, error.clone());
                self.banner = Some(error);
            }
            None => {}
        }
        match FileTask::take_finished(&mut self.save_html) {
            Some(Ok(Some(_))) => {
                self.banner = None;
                crate::toast::success(ctx, "Отчёт для печати сохранён");
            }
            Some(Ok(None)) => crate::toast::info(ctx, "Сохранение отменено"),
            Some(Err(error)) => {
                crate::toast::error(ctx, error.clone());
                self.banner = Some(error);
            }
            None => {}
        }
    }

    pub fn save_txt(&mut self, ctx: &egui::Context) {
        if self.save_txt.is_some() {
            return;
        }
        let text = render_txt(&self.report_model());
        match FileTask::spawn(ctx, move || Format::Text.save("lab", text)) {
            Ok(task) => self.save_txt = Some(task),
            Err(error) => self.banner = Some(error),
        }
    }

    pub fn save_html(&mut self, ctx: &egui::Context) {
        if self.save_html.is_some() {
            return;
        }
        let html = render_html(&self.report_model());
        match FileTask::spawn(ctx, move || Format::Html.save("lab", html)) {
            Ok(task) => self.save_html = Some(task),
            Err(error) => self.banner = Some(error),
        }
    }

    // ── отрисовка ─────────────────────────────────────────────────────────

    pub fn ui(&mut self, ui: &mut Ui, ctx: &egui::Context) -> LabAction {
        self.poll_tasks(ctx);
        let wide = ui.available_width() >= 1060.0;
        let mut create = None;
        if wide {
            egui::Panel::left("lab-works-sidebar")
                .exact_size(SIDEBAR_WIDTH)
                .resizable(false)
                .frame(theme::panel_frame())
                .show(ui, |ui| {
                    if let Some(work) = self.sidebar(ui) {
                        create = Some(work);
                    }
                });
            egui::Frame::NONE
                .fill(theme::CANVAS.resolve())
                .show(ui, |ui| {
                    ScrollArea::vertical()
                        .id_salt("lab-content-scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if let Some(work) = self.content(ui, ctx, false) {
                                create = Some(work);
                            }
                        });
                });
        } else {
            egui::Frame::NONE
                .fill(theme::CANVAS.resolve())
                .show(ui, |ui| {
                    ScrollArea::vertical()
                        .id_salt("lab-content-scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if let Some(work) = self.content(ui, ctx, true) {
                                create = Some(work);
                            }
                        });
                });
        }
        match create {
            Some(work) => LabAction::Create(work),
            None => LabAction::None,
        }
    }

    fn sidebar(&mut self, ui: &mut Ui) -> Option<String> {
        let mut create = None;
        ui.add_space(12.0);
        ui.label(
            RichText::new("Работы")
                .font(theme::display(22.0))
                .color(ACCENT_TEXT.resolve()),
        );
        theme::faint(ui, "Работа выбирается для нового образца.");
        ui.add_space(10.0);
        match registry() {
            Ok(registry) => {
                for work in registry.works() {
                    let selected = self.event_selected(&work.id);
                    let response = theme::mode_choice(
                        ui,
                        ui.available_width(),
                        Mode::Lab,
                        &work.title,
                        &format!("Работа {}", work.code),
                        selected,
                    );
                    if response.clicked() {
                        self.select_work(&work.id);
                    }
                    ui.add_space(4.0);
                }
                ui.add_space(8.0);
                if ui
                    .add(theme::primary("Создать расчёт").icon(Icon::Plus).wide())
                    .clicked()
                {
                    create = Some(self.selected_work.clone());
                }
                ui.add_space(8.0);
                theme::faint(ui, format!("Текущий образец: {}", self.title()));
            }
            Err(error) => theme::error_banner(ui, &error),
        }
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            icons::paint(
                ui.painter(),
                egui::Rect::from_min_size(ui.cursor().min, egui::vec2(14.0, 14.0)),
                Icon::Flask,
                theme::mode_accent(Mode::Lab),
            );
            ui.add_space(18.0);
            theme::faint(ui, "Лаборатория");
        });
        create
    }

    fn content(&mut self, ui: &mut Ui, ctx: &egui::Context, narrow: bool) -> Option<String> {
        let mut save_txt = false;
        let mut save_html = false;
        let mut create = None;
        ui.add_space(14.0);
        if let Some(error) = &self.banner {
            theme::error_banner(ui, error);
            ui.add_space(8.0);
        }
        if let Some(error) = &self.parse_error {
            theme::error_banner(ui, error);
            ui.add_space(8.0);
        }
        ui.horizontal(|ui| {
            icons::paint(
                ui.painter(),
                egui::Rect::from_min_size(ui.cursor().min, egui::vec2(26.0, 26.0)),
                Icon::Flask,
                theme::mode_accent(Mode::Lab),
            );
            ui.add_space(34.0);
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(&self.work.title)
                            .font(theme::display(24.0))
                            .color(theme::mode_text(Mode::Lab)),
                    );
                    theme::faint(ui, format!("· работа {}", self.work.code));
                });
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Образец")
                            .font(theme::ui(12.0, 500))
                            .color(TEXT_FAINT.resolve()),
                    );
                    let response = ui.add(
                        TextEdit::singleline(&mut self.name)
                            .hint_text("Название образца")
                            .desired_width(260.0),
                    );
                    if response.changed() {
                        self.dirty = true;
                    }
                });
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(
                        theme::outline(if self.save_html.is_some() {
                            "HTML…"
                        } else {
                            "Сохранить для печати"
                        })
                        .icon(Icon::Report)
                        .busy(self.save_html.is_some())
                        .enabled(self.save_html.is_none()),
                    )
                    .clicked()
                {
                    save_html = true;
                }
                if ui
                    .add(
                        theme::outline(if self.save_txt.is_some() {
                            "TXT…"
                        } else {
                            "TXT"
                        })
                        .icon(Icon::Report)
                        .busy(self.save_txt.is_some())
                        .enabled(self.save_txt.is_none()),
                    )
                    .clicked()
                {
                    save_txt = true;
                }
            });
        });
        ui.add_space(8.0);
        self.summary(ui);
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if theme::mode_segment(ui, Mode::Lab, "Результат", self.tab == LabTab::Result).clicked()
            {
                self.tab = LabTab::Result;
            }
            if theme::mode_segment(ui, Mode::Lab, "Формулы", self.tab == LabTab::Formulas).clicked()
            {
                self.tab = LabTab::Formulas;
            }
            if theme::mode_segment(ui, Mode::Lab, "Справочник", self.tab == LabTab::Reference)
                .clicked()
            {
                self.tab = LabTab::Reference;
            }
        });
        ui.add_space(10.0);
        if narrow {
            let mut selected = self.selected_work.clone();
            let registry = registry();
            if let Ok(registry) = registry {
                egui::ComboBox::from_id_salt("lab-work-select")
                    .width(ui.available_width().min(420.0))
                    .selected_text(
                        registry.work(&selected).map_or_else(
                            || "Выберите работу".to_string(),
                            |work| work.title.clone(),
                        ),
                    )
                    .show_ui(ui, |ui| {
                        for work in registry.works() {
                            ui.selectable_value(
                                &mut selected,
                                work.id.clone(),
                                format!("{} · работа {}", work.title, work.code),
                            );
                        }
                    });
                if selected != self.selected_work {
                    self.select_work(selected);
                }
                if ui
                    .add(theme::primary("Создать расчёт").icon(Icon::Plus))
                    .clicked()
                {
                    create = Some(self.selected_work.clone());
                }
            } else if let Err(error) = registry {
                theme::error_banner(ui, &error);
            }
            ui.add_space(10.0);
        }
        let changed = match self.tab {
            LabTab::Result => self.result_tab(ui),
            LabTab::Formulas => {
                self.formulas_tab(ui);
                false
            }
            LabTab::Reference => {
                self.reference_tab(ui);
                false
            }
        };
        if changed {
            self.recalculate();
            ctx.request_repaint();
        }
        if save_txt {
            self.save_txt(ctx);
        }
        if save_html {
            self.save_html(ctx);
        }
        ui.add_space(24.0);
        create
    }

    fn summary(&self, ui: &mut Ui) {
        theme::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                match &self.result.key {
                    Some(key) => {
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(&key.label)
                                    .font(theme::ui(12.0, 500))
                                    .color(TEXT_FAINT.resolve()),
                            );
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format_decimal_ru(
                                        key.value,
                                        key.precision as u32,
                                    ))
                                    .font(theme::mono(28.0, 500))
                                    .color(theme::mode_text(Mode::Lab)),
                                );
                                if !key.unit.is_empty() {
                                    ui.label(
                                        RichText::new(&key.unit)
                                            .font(theme::ui(13.0, 400))
                                            .color(TEXT_FAINT.resolve()),
                                    );
                                }
                            });
                        });
                    }
                    None => {
                        ui.label(
                            RichText::new("—")
                                .font(theme::mono(28.0, 500))
                                .color(TEXT_FAINT.resolve()),
                        );
                    }
                }
                ui.add_space(22.0);
                ui.vertical(|ui| {
                    let (text, color) = if self.result.complete {
                        ("Расчёт полный", theme::mode_text(Mode::Lab))
                    } else {
                        ("Предварительный расчёт", WARNING.resolve())
                    };
                    ui.label(RichText::new(text).font(theme::ui(13.0, 600)).color(color));
                    let pass = self
                        .result
                        .norms()
                        .filter(|norm| norm.status == NormStatus::Pass)
                        .count();
                    let fail = self
                        .result
                        .norms()
                        .filter(|norm| norm.status == NormStatus::Fail)
                        .count();
                    let not_applicable = self
                        .result
                        .norms()
                        .filter(|norm| norm.status == NormStatus::NotApplicable)
                        .count();
                    let not_checked = self
                        .result
                        .norms()
                        .filter(|norm| norm.status == NormStatus::NotChecked)
                        .count();
                    theme::faint(
                        ui,
                        format!(
                            "Нормы: {pass} в норме · {fail} не соответствуют · {not_applicable} не применимы · {not_checked} не проверены"
                        ),
                    );
                });
            });
        });
    }

    fn result_tab(&mut self, ui: &mut Ui) -> bool {
        let work = self.work.clone();
        let context = self.effective_context();
        let mut changed = false;
        let two_columns = ui.available_width() >= TWO_COLUMNS_MIN;
        theme::card(ui, |ui| {
            ui.set_width(ui.available_width());
            theme::section_title(ui, "Общие поля");
            ui.add_space(4.0);
            if two_columns {
                let split = work.common.len().div_ceil(2);
                ui.columns(2, |columns| {
                    for field in &work.common[..split] {
                        changed |= self.field_widget(&mut columns[0], None, field, &context);
                    }
                    for field in &work.common[split..] {
                        changed |= self.field_widget(&mut columns[1], None, field, &context);
                    }
                });
            } else {
                for field in &work.common {
                    changed |= self.field_widget(ui, None, field, &context);
                }
            }
        });
        ui.add_space(10.0);
        if two_columns {
            for chunk in work.blocks.chunks(2) {
                if chunk.len() == 2 {
                    ui.columns(2, |columns| {
                        changed |= self.block_card(&mut columns[0], &chunk[0], &context);
                        changed |= self.block_card(&mut columns[1], &chunk[1], &context);
                    });
                } else if let Some(block) = chunk.first() {
                    changed |= self.block_card(ui, block, &context);
                }
                ui.add_space(10.0);
            }
        } else {
            for block in &work.blocks {
                changed |= self.block_card(ui, block, &context);
                ui.add_space(10.0);
            }
        }
        changed
    }

    fn block_card(
        &mut self,
        ui: &mut Ui,
        block: &lab_core::Block,
        context: &BTreeMap<String, Value>,
    ) -> bool {
        let result = self.result.block(&block.id).cloned();
        let mut changed = false;
        theme::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(&block.code)
                        .font(theme::mono(11.5, 500))
                        .color(theme::mode_accent(Mode::Lab)),
                );
                ui.label(RichText::new(&block.title).font(theme::ui(15.0, 600)));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if let Some(result) = &result {
                        let color = match result.status {
                            lab_core::BlockStatus::Ok | lab_core::BlockStatus::Warning => {
                                theme::mode_text(Mode::Lab)
                            }
                            lab_core::BlockStatus::Invalid
                            | lab_core::BlockStatus::Missing
                            | lab_core::BlockStatus::Blocked => DANGER.resolve(),
                        };
                        ui.label(
                            RichText::new(block_status_text(result.status))
                                .font(theme::ui(11.5, 600))
                                .color(color),
                        );
                    }
                });
            });
            ui.add_space(4.0);
            theme::section_title(ui, "Исходные данные");
            for field in &block.fields {
                match &field.source {
                    FieldSource::Manual => {
                        if field_visible(field, context) {
                            changed |= self.field_widget(ui, Some(&block.id), field, context);
                        }
                    }
                    FieldSource::BlockOutput { .. } => {
                        if field_visible(field, context) {
                            self.source_widget(ui, &block.id, field);
                        }
                    }
                }
            }
            ui.add_space(4.0);
            if let Some(result) = &result {
                if matches!(
                    result.status,
                    lab_core::BlockStatus::Ok | lab_core::BlockStatus::Warning
                ) {
                    theme::section_title(ui, "Результат");
                    for output in &result.outputs {
                        output_row(ui, output);
                    }
                } else {
                    theme::faint(ui, "Результат не рассчитан.");
                }
                if !result.norms.is_empty() {
                    theme::section_title(ui, "Нормы");
                    for norm in &result.norms {
                        norm_row(ui, norm);
                    }
                }
                for issue in &result.issues {
                    if matches!(
                        issue.kind,
                        lab_core::IssueKind::Field(lab_core::FieldError::Missing)
                    ) {
                        continue;
                    }
                    let color = match issue.kind {
                        lab_core::IssueKind::Warning => WARNING.resolve(),
                        _ => DANGER.resolve(),
                    };
                    ui.label(
                        RichText::new(&issue.message)
                            .font(theme::ui(11.5, 400))
                            .color(color),
                    );
                }
            } else {
                theme::faint(ui, "Результат не рассчитан.");
            }
        });
        changed
    }

    fn source_widget(&mut self, ui: &mut Ui, block_id: &str, field: &Field) {
        let value = self
            .result
            .block(block_id)
            .and_then(|block| block.input_echo.iter().find(|echo| echo.field == field.id))
            .and_then(|echo| echo.value.as_number());
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(&field.label)
                    .font(theme::ui(12.0, 500))
                    .color(TEXT_DIM.resolve()),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let text = value.map_or_else(
                    || "—".to_string(),
                    |value| {
                        let mut text = format_decimal_ru(value, field.decimals as u32);
                        if !field.unit.is_empty() {
                            text.push(' ');
                            text.push_str(&field.unit);
                        }
                        text
                    },
                );
                ui.label(
                    RichText::new(text)
                        .font(theme::mono(12.5, 500))
                        .color(TEXT_DIM.resolve()),
                );
            });
        });
        if let FieldSource::BlockOutput { block, output } = &field.source {
            let source = self
                .work
                .block(block)
                .map(|block| format!("из блока {} «{}» · {output}", block.code, block.title))
                .unwrap_or_else(|| format!("из блока {block} · {output}"));
            theme::faint(ui, source);
        }
    }

    fn field_widget(
        &mut self,
        ui: &mut Ui,
        block: Option<&str>,
        field: &Field,
        context: &BTreeMap<String, Value>,
    ) -> bool {
        let key = field_key(block, &field.id);
        let error = self.errors.get(&key).cloned();
        let mut changed = false;
        ui.push_id(("lab-field", block.unwrap_or("common"), &field.id), |ui| {
            ui.horizontal(|ui| {
                let label = ui.label(
                    RichText::new(&field.label)
                        .font(theme::ui(12.0, 500))
                        .color(TEXT_DIM.resolve()),
                );
                if !field.help.is_empty() {
                    label.on_hover_text(&field.help);
                }
                if !field.unit.is_empty() {
                    ui.label(
                        RichText::new(&field.unit)
                            .font(theme::ui(11.0, 400))
                            .color(TEXT_FAINT.resolve()),
                    );
                }
            });
            let draft = match block {
                Some(block) => self
                    .blocks
                    .get_mut(block)
                    .and_then(|fields| fields.get_mut(&field.id)),
                None => self.common.get_mut(&field.id),
            };
            let Some(draft) = draft else {
                return;
            };
            match (&field.kind, draft) {
                (FieldKind::Number, DraftValue::Number(text)) => {
                    let response = ui.add(
                        TextEdit::singleline(text)
                            .hint_text("—")
                            .desired_width(f32::INFINITY),
                    );
                    if response.changed() {
                        changed = true;
                        self.dirty = true;
                    }
                }
                (FieldKind::Flag, DraftValue::Flag(flag)) => {
                    if ui.checkbox(flag, "да").changed() {
                        changed = true;
                        self.dirty = true;
                    }
                }
                (FieldKind::Choice { options }, DraftValue::Choice(choice)) => {
                    let available: Vec<&ChoiceOption> = options
                        .iter()
                        .filter(|option| choice_available(option, context))
                        .collect();
                    let current = choice.clone();
                    let mut current_unavailable = None;
                    if let Some(current) = current.as_ref() {
                        if let Some(option) = options.iter().find(|option| option.value == *current)
                        {
                            if !choice_available(option, context) {
                                current_unavailable = Some(option);
                            }
                        }
                    }
                    let default = field_default(field, context)
                        .and_then(|value| value.as_choice().map(str::to_string));
                    if current.is_none() {
                        if let Some(default) = default {
                            if let Some(option) =
                                options.iter().find(|option| option.value == default)
                            {
                                theme::faint(ui, format!("По умолчанию: {}", option.label));
                            }
                        }
                    }
                    if let Some(option) = current_unavailable {
                        ui.horizontal_wrapped(|ui| {
                            let _ = theme::mode_segment(ui, Mode::Lab, &option.label, true);
                        });
                        ui.label(
                            RichText::new(
                                "Текущий вариант вне матрицы: расчёт разрешён, норма может быть неприменима.",
                            )
                            .font(theme::ui(11.0, 400))
                            .color(WARNING.resolve()),
                        );
                    }
                    if available.is_empty() {
                        theme::faint(
                            ui,
                            "Сначала заполните условия, от которых зависит выбор.",
                        );
                    } else {
                        ui.horizontal_wrapped(|ui| {
                            for option in available {
                                let response = theme::mode_segment(
                                    ui,
                                    Mode::Lab,
                                    &option.label,
                                    current.as_deref() == Some(option.value.as_str()),
                                );
                                if response.clicked()
                                    && current.as_deref() != Some(option.value.as_str())
                                {
                                    *choice = Some(option.value.clone());
                                    changed = true;
                                    self.dirty = true;
                                }
                            }
                        });
                    }
                }
                (
                    FieldKind::Series {
                        columns,
                        min_rows,
                        max_rows,
                    },
                    DraftValue::Series(rows),
                ) => {
                    let total = ui.available_width();
                    let remove_width = if rows.len() > *min_rows { 28.0 } else { 0.0 };
                    let gap = 8.0;
                    let cell_width =
                        ((total - remove_width - gap * columns.len().saturating_sub(1) as f32)
                            / columns.len().max(1) as f32)
                            .max(64.0);
                    ui.horizontal(|ui| {
                        for column in columns {
                            let label = ui.add_sized(
                                [cell_width, 16.0],
                                Label::new(
                                    RichText::new(&column.label)
                                        .font(theme::ui(10.5, 500))
                                        .color(TEXT_FAINT.resolve()),
                                )
                                .truncate(),
                            );
                            if label.hovered() {
                                label.on_hover_text(&column.label);
                            }
                        }
                        if remove_width > 0.0 {
                            ui.add_space(remove_width);
                        }
                    });
                    let mut remove = None;
                    let row_count = rows.len();
                    let can_remove_row = row_count > *min_rows;
                    for (row_index, row) in rows.iter_mut().enumerate() {
                        ui.push_id(
                            ("lab-row", block.unwrap_or("common"), &field.id, row_index),
                            |ui| {
                                ui.horizontal(|ui| {
                                    for column in columns {
                                        let text = row.cells.entry(column.id.clone()).or_default();
                                        let response = ui.add_sized(
                                            [cell_width, 24.0],
                                            TextEdit::singleline(text).hint_text("—"),
                                        );
                                        if response.changed() {
                                            changed = true;
                                            self.dirty = true;
                                        }
                                    }
                                    if can_remove_row
                                        && ui
                                            .add(
                                                IconButton::new(Icon::Trash, "Удалить строку")
                                                    .size(13.0)
                                                    .bare(),
                                            )
                                            .clicked()
                                    {
                                        remove = Some(row_index);
                                    }
                                });
                            },
                        );
                    }
                    let can_add = rows.len() < *max_rows;
                    if can_add && ui.add(theme::action("Добавить строку").icon(Icon::Plus)).clicked()
                    {
                        rows.push(SeriesDraft {
                            cells: columns
                                .iter()
                                .map(|column| (column.id.clone(), String::new()))
                                .collect(),
                        });
                        changed = true;
                        self.dirty = true;
                    }
                    if let Some(index) = remove {
                        rows.remove(index);
                        changed = true;
                        self.dirty = true;
                    }
                }
                _ => {}
            }
            if let Some(error) = error {
                ui.label(
                    RichText::new(error)
                        .font(theme::ui(11.0, 400))
                        .color(DANGER.resolve()),
                );
            }
        });
        changed
    }

    fn formulas_tab(&mut self, ui: &mut Ui) {
        let work = self.work.clone();
        for block in &work.blocks {
            let result = self.result.block(&block.id);
            theme::card(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(format!("{} · {}", block.code, block.title))
                        .font(theme::ui(15.0, 600)),
                );
                match result {
                    Some(result) if !result.steps.is_empty() => {
                        for (index, step) in result.steps.iter().enumerate() {
                            step_card(ui, index + 1, step);
                        }
                    }
                    Some(result) => {
                        theme::faint(ui, "Нет расчёта: шаги не сформированы.");
                        for issue in &result.issues {
                            ui.label(
                                RichText::new(&issue.message)
                                    .font(theme::ui(11.5, 400))
                                    .color(WARNING.resolve()),
                            );
                        }
                    }
                    None => theme::faint(ui, "Блок отсутствует в результате."),
                }
            });
            ui.add_space(8.0);
        }
    }

    fn reference_tab(&mut self, ui: &mut Ui) {
        let work = self.work.clone();
        for reference in &work.reference {
            theme::card(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(&reference.title)
                        .font(theme::ui(15.0, 600))
                        .color(theme::mode_text(Mode::Lab)),
                );
                ui.label(
                    RichText::new(&reference.body)
                        .font(theme::ui(12.5, 400))
                        .color(TEXT_DIM.resolve()),
                );
            });
            ui.add_space(8.0);
        }
        theme::card(ui, |ui| {
            ui.set_width(ui.available_width());
            theme::section_title(ui, "Пояснения к полям");
            for field in &work.common {
                reference_field(ui, field);
            }
            for block in &work.blocks {
                for field in &block.fields {
                    reference_field(ui, field);
                }
            }
        });
    }
}

fn key_result_text(result: &WorkResult) -> String {
    let Some(key) = &result.key else {
        return "—".to_string();
    };
    let label = key.short_label.as_deref().unwrap_or(&key.label);
    let mut text = format!(
        "{label} {}",
        format_decimal_ru(key.value, key.precision as u32)
    );
    if !key.unit.is_empty() {
        text.push(' ');
        text.push_str(&key.unit);
    }
    text
}

pub fn preview(document: &workspace_core::LabDocument) -> Result<LabPreview, String> {
    let registry = registry()?;
    let work = registry
        .work(&document.work)
        .ok_or_else(|| format!("неизвестная лабораторная работа «{}»", document.work))?;
    let input = document.to_work_input()?;
    let result = lab_core::evaluate(work, &input);
    Ok(LabPreview {
        work_title: work.title.clone(),
        key_result: key_result_text(&result),
    })
}

fn block_status_text(status: lab_core::BlockStatus) -> &'static str {
    match status {
        lab_core::BlockStatus::Ok => "рассчитан",
        lab_core::BlockStatus::Warning => "с предупреждением",
        lab_core::BlockStatus::Invalid => "ошибка ввода",
        lab_core::BlockStatus::Missing => "нет данных",
        lab_core::BlockStatus::Blocked => "заблокирован",
    }
}

fn norm_status_text(status: NormStatus) -> &'static str {
    match status {
        NormStatus::Pass => "в норме",
        NormStatus::Fail => "не соответствует",
        NormStatus::NotApplicable => "не применима",
        NormStatus::NotChecked => "не проверена",
    }
}

fn output_row(ui: &mut Ui, output: &lab_core::OutputValue) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(&output.label)
                .font(theme::ui(12.0, 400))
                .color(TEXT_DIM.resolve()),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let text = output.value.map_or_else(
                || "—".to_string(),
                |value| {
                    let mut text = format_decimal_ru(value, output.precision as u32);
                    if !output.unit.is_empty() {
                        text.push(' ');
                        text.push_str(&output.unit);
                    }
                    text
                },
            );
            ui.label(
                RichText::new(text)
                    .font(theme::mono(12.5, 500))
                    .color(TEXT.resolve()),
            );
        });
    });
}

fn norm_row(ui: &mut Ui, norm: &lab_core::NormResult) {
    let color = match norm.status {
        NormStatus::Pass => theme::mode_text(Mode::Lab),
        NormStatus::Fail => DANGER.resolve(),
        NormStatus::NotApplicable | NormStatus::NotChecked => TEXT_FAINT.resolve(),
    };
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(&norm.label)
                .font(theme::ui(12.0, 400))
                .color(TEXT_DIM.resolve()),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(norm_status_text(norm.status))
                    .font(theme::ui(11.0, 600))
                    .color(color),
            );
        });
    });
    ui.horizontal(|ui| {
        let observed = norm.observed.map_or_else(
            || "—".to_string(),
            |value| format_decimal_ru(value, norm.decimals as u32),
        );
        theme::faint(ui, format!("{observed} · {}", norm.rule_text));
        if norm.status == NormStatus::Fail {
            ui.label(
                RichText::new(&norm.message)
                    .font(theme::ui(11.0, 400))
                    .color(DANGER.resolve()),
            );
        }
    });
}

fn step_card(ui: &mut Ui, index: usize, step: &Step) {
    ui.add_space(6.0);
    let kind = match step.kind {
        StepKind::Formula => "формула",
        StepKind::Lookup => "поиск",
        StepKind::Note => "примечание",
        StepKind::Norm => "норма",
    };
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!("{index}."))
                .font(theme::mono(11.0, 500))
                .color(theme::mode_accent(Mode::Lab)),
        );
        ui.label(RichText::new(&step.title).font(theme::ui(13.0, 600)));
        theme::faint(ui, format!("· {kind}"));
    });
    if !step.formula.is_empty() {
        ui.label(
            RichText::new(&step.formula)
                .font(theme::mono(11.5, 400))
                .color(TEXT_DIM.resolve()),
        );
    }
    if !step.substitution.is_empty() {
        ui.label(
            RichText::new(&step.substitution)
                .font(theme::mono(11.5, 400))
                .color(TEXT_FAINT.resolve()),
        );
    }
    if step.kind == StepKind::Lookup {
        if let (Some(x0), Some(y0), Some(x1), Some(y1)) = (step.x0, step.y0, step.x1, step.y1) {
            let text = if x0 == x1 {
                format!(
                    "Опорная строка: {} → {}",
                    format_decimal_ru(x0, 5),
                    format_decimal_ru(y0, step.precision as u32)
                )
            } else {
                format!(
                    "Интервал: {} → {}; {} → {}",
                    format_decimal_ru(x0, 5),
                    format_decimal_ru(y0, step.precision as u32),
                    format_decimal_ru(x1, 5),
                    format_decimal_ru(y1, step.precision as u32)
                )
            };
            ui.label(
                RichText::new(text)
                    .font(theme::mono(11.0, 400))
                    .color(TEXT_FAINT.resolve()),
            );
        }
    }
    if let Some(value) = step.value {
        let mut text = format_decimal_ru(value, step.precision as u32);
        if !step.unit.is_empty() {
            text.push(' ');
            text.push_str(&step.unit);
        }
        ui.label(
            RichText::new(text)
                .font(theme::mono(12.5, 600))
                .color(TEXT.resolve()),
        );
    }
    ui.add_space(4.0);
}

fn reference_field(ui: &mut Ui, field: &Field) {
    if field.help.is_empty() {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(&field.label)
                .font(theme::ui(12.0, 500))
                .color(TEXT_DIM.resolve()),
        );
        theme::faint(ui, &field.help);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_accepts_dot_and_comma_and_rejects_text() {
        assert_eq!(parse_number("12,5"), Ok(Some(12.5)));
        assert_eq!(parse_number("12.5"), Ok(Some(12.5)));
        assert_eq!(parse_number("  "), Ok(None));
        assert!(parse_number("12,5 г").is_err());
    }

    #[test]
    fn lab_state_keeps_text_separate_from_typed_value() {
        let work = lab_core::work2();
        let mut state = LabState::new(work, "Образец");
        state
            .common
            .insert("d_wort".into(), DraftValue::Number("1,02abc".into()));
        state.recalculate();
        assert!(state.parse_error.is_some());
        assert!(state.input.common.get("d_wort").is_none());
        assert!(state.document().is_err());
    }

    #[test]
    fn closed_preview_reads_saved_inputs() {
        let document = workspace_core::LabDocument::new("w2", "Образец");
        let preview = preview(&document).unwrap();
        assert_eq!(preview.work_title, "Солод ржаной сухой");
        assert_eq!(preview.key_result, "—");
    }

    fn full_state() -> LabState {
        let mut state = LabState::new(lab_core::work2(), "Образец 1");
        state.common.insert(
            "malt_type".into(),
            DraftValue::Choice(Some("fermented".into())),
        );
        state
            .common
            .insert("malt_class".into(), DraftValue::Choice(Some("I".into())));
        state.common.insert(
            "sample_form".into(),
            DraftValue::Choice(Some("grain".into())),
        );
        state
            .common
            .insert("d_wort".into(), DraftValue::Number("1,01968".into()));
        state.blocks.get_mut("w2.1").unwrap().insert(
            "weighings".into(),
            DraftValue::Series(vec![SeriesDraft {
                cells: [
                    ("m_empty".to_string(), "20".to_string()),
                    ("m_before".to_string(), "25".to_string()),
                    ("m_after".to_string(), "24,5".to_string()),
                ]
                .into_iter()
                .collect(),
            }]),
        );
        state
            .blocks
            .get_mut("w2.2")
            .unwrap()
            .insert("method".into(), DraftValue::Choice(Some("cold".into())));
        state
            .blocks
            .get_mut("w2.3")
            .unwrap()
            .insert("V".into(), DraftValue::Number("1".into()));
        state
            .blocks
            .get_mut("w2.4")
            .unwrap()
            .insert("V1".into(), DraftValue::Number("1".into()));
        state
            .blocks
            .get_mut("w2.4")
            .unwrap()
            .insert("V2".into(), DraftValue::Number("10".into()));
        state.recalculate();
        state
    }

    #[test]
    fn full_state_calculates_and_saves_without_results() {
        let state = full_state();
        assert!(state.parse_error.is_none());
        assert!(state.key_result().contains("59,1"));
        assert!(state.result.complete);
        let document = state.document().unwrap();
        assert_eq!(document.name, "Образец 1");
        let json = serde_json::to_string(&document).unwrap();
        assert!(!json.contains("results"));
        assert!(!json.contains("norms"));
        assert!(json.contains("weighings"));
    }

    #[test]
    fn saved_method_outside_matrix_is_not_switched() {
        let mut state = full_state();
        state
            .blocks
            .get_mut("w2.2")
            .unwrap()
            .insert("method".into(), DraftValue::Choice(Some("hot".into())));
        state.recalculate();
        let norm = state
            .result
            .block("w2.2")
            .unwrap()
            .norms
            .iter()
            .find(|norm| norm.output == "M_sv")
            .unwrap();
        assert_eq!(norm.status, NormStatus::NotApplicable);
        let document = state.document().unwrap();
        match document.blocks.get("w2.2").unwrap().get("method").unwrap() {
            workspace_core::LabValue::Choice(value) => assert_eq!(value, "hot"),
            other => panic!("ожидался Choice, получено {other:?}"),
        }

        state
            .blocks
            .get_mut("w2.2")
            .unwrap()
            .insert("method".into(), DraftValue::Choice(None));
        state.recalculate();
        assert!(state.key_result().contains("59,1"));
        let document = state.document().unwrap();
        assert!(document
            .blocks
            .get("w2.2")
            .and_then(|fields| fields.get("method"))
            .is_none());
    }

    #[test]
    fn hidden_values_are_retained_and_only_visible_fields_calculate() {
        let mut state = full_state();
        state
            .blocks
            .get_mut("w2.2")
            .unwrap()
            .insert("d_barley".into(), DraftValue::Number("1,02".into()));
        state.recalculate();
        assert!(state.input.blocks["w2.2"].get("d_barley").is_none());
        let document = state.document().unwrap();
        assert!(document.blocks["w2.2"].get("d_barley").is_some());

        state.blocks.get_mut("w2.2").unwrap().insert(
            "method".into(),
            DraftValue::Choice(Some("hot_barley".into())),
        );
        state.recalculate();
        assert!(state.result.block_value("w2.2", "M_ext_barley").is_some());
        assert!(state.input.blocks["w2.2"].get("d_barley").is_some());
    }

    #[test]
    fn partial_series_and_out_of_range_numbers_are_saveable() {
        let mut state = full_state();
        state.blocks.get_mut("w2.1").unwrap().insert(
            "weighings".into(),
            DraftValue::Series(vec![SeriesDraft {
                cells: [
                    ("m_empty".to_string(), "20".to_string()),
                    ("m_before".to_string(), "".to_string()),
                    ("m_after".to_string(), "".to_string()),
                ]
                .into_iter()
                .collect(),
            }]),
        );
        state
            .common
            .insert("d_wort".into(), DraftValue::Number("1,0".into()));
        state.recalculate();
        assert!(state.parse_error.is_none());
        assert_eq!(
            state.result.block("w2.1").unwrap().status,
            lab_core::BlockStatus::Missing
        );
        let document = state.document().unwrap();
        assert!(document.blocks["w2.1"].get("weighings").is_some());
        assert!(matches!(
            document.common.get("d_wort"),
            Some(workspace_core::LabValue::Number(1.0))
        ));
    }

    #[test]
    fn lab_tabs_render_without_panic() {
        let mut state = full_state();
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        for tab in [LabTab::Result, LabTab::Formulas, LabTab::Reference] {
            state.tab = tab;
            for size in [egui::vec2(1280.0, 820.0), egui::vec2(900.0, 620.0)] {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), size)),
                    ..Default::default()
                };
                let output = ctx.run_ui(input, |ui| {
                    let _ = state.ui(ui, &ctx);
                });
                output.drop_without_applying_deltas();
            }
        }
    }

    #[test]
    fn parse_error_blocks_save_and_marks_report_preliminary() {
        let mut state = full_state();
        state
            .common
            .insert("d_wort".into(), DraftValue::Number("1,0oops".into()));
        state.recalculate();
        assert!(state.parse_error.is_some());
        assert!(state.document().is_err());
        let report = state.report_model();
        assert!(report.preliminary);
        assert!(lab_core::render_txt(&report).contains("ПРЕДВАРИТЕЛЬНЫЙ"));
    }
}
