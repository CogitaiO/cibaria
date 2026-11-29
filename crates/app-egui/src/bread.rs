//! Экран BreadCalc: рецептура, параметры, группы и пошаговый расчёт.
//!
//! Ядро (`bread_core`) перенесено из Go-версии; расчёты сверены на примерах.
//! Этот модуль отвечает только за черновик, действия и отрисовку.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;

use bread_core::recipe::DOCUMENT_VERSION;
use bread_core::{
    aggregates, default_model, format_number, plain_report, presets, CalcResult, Document, Formula,
    Ingredient, Inputs, Model, Param, Preset,
};
use eframe::egui::scroll_area::ScrollBarVisibility;
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, Label, Rect, Response, RichText, Sense, Stroke, TextEdit, Ui,
};

use crate::files::{FileTask, Format};
use crate::icons::{self, Icon};
use crate::motion;
use crate::recipes::{BreadRecipe, UserRecipes};
use crate::theme::{
    self, Mode, ACCENT, ACCENT_TEXT, CARD, CARD_BORDER, DANGER, FIELD_BORDER, RADIUS, RADIUS_SM,
    TEXT, TEXT_DIM, TEXT_FAINT,
};

const ROW_GAP: f32 = 10.0;
const COL_INDEX: f32 = 22.0;
const COL_MASS: f32 = 96.0;
const COL_MOISTURE: f32 = 84.0;
const COL_REMOVE: f32 = 30.0;

struct Row {
    name: String,
    mass: String,
    moisture: String,
}

impl Row {
    fn from_ingredient(ingredient: &Ingredient) -> Self {
        Self {
            name: ingredient.name.clone(),
            mass: theme::fmt_num(ingredient.mass),
            moisture: theme::fmt_num(ingredient.moisture),
        }
    }

    fn empty() -> Self {
        Self {
            name: String::new(),
            mass: String::new(),
            moisture: String::new(),
        }
    }
}

struct DraftParam {
    param: Param,
    value: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EditorTab {
    Formulas,
    Params,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EditorAction {
    Apply,
    Reset,
    Save,
    Open,
    Close,
    AddFormula,
    RemoveFormula(usize),
    AddParam,
    RemoveParam(usize),
}

struct FormulaDraft {
    id: String,
    title: String,
    unit: String,
    expr: String,
    group: String,
    is_final: bool,
    reference: String,
}

impl FormulaDraft {
    fn from_formula(formula: &Formula) -> Self {
        Self {
            id: formula.id.clone(),
            title: formula.title.clone(),
            unit: formula.unit.clone(),
            expr: formula.expr.clone(),
            group: formula.group.clone(),
            is_final: formula.is_final,
            reference: formula.reference.clone(),
        }
    }

    fn blank() -> Self {
        Self {
            id: String::new(),
            title: String::new(),
            unit: String::new(),
            expr: String::new(),
            group: String::new(),
            is_final: false,
            reference: String::new(),
        }
    }

    fn to_formula(&self) -> Formula {
        Formula {
            id: self.id.trim().to_string(),
            title: self.title.trim().to_string(),
            unit: self.unit.trim().to_string(),
            expr: self.expr.trim().to_string(),
            reference: self.reference.clone(),
            group: self.group.trim().to_string(),
            is_final: self.is_final,
        }
    }
}

struct ParamDraft {
    id: String,
    title: String,
    unit: String,
    note: String,
    value: String,
}

impl ParamDraft {
    fn from_param(param: &Param) -> Self {
        Self {
            id: param.id.clone(),
            title: param.title.clone(),
            unit: param.unit.clone(),
            note: param.note.clone(),
            value: theme::fmt_num(param.value),
        }
    }

    fn blank() -> Self {
        Self {
            id: String::new(),
            title: String::new(),
            unit: String::new(),
            note: String::new(),
            value: String::new(),
        }
    }

    fn to_param(&self) -> Result<Param, String> {
        let value = theme::parse_num(&self.value).ok_or_else(|| {
            format!(
                "Параметр «{}»: значение должно быть числом",
                if self.id.trim().is_empty() {
                    self.title.trim()
                } else {
                    self.id.trim()
                }
            )
        })?;
        Ok(Param {
            id: self.id.trim().to_string(),
            title: self.title.trim().to_string(),
            unit: self.unit.trim().to_string(),
            note: self.note.trim().to_string(),
            value,
        })
    }
}

struct ModelEditor {
    tab: EditorTab,
    formulas: Vec<FormulaDraft>,
    params: Vec<ParamDraft>,
    error: Option<String>,
}

impl ModelEditor {
    fn from_model(model: &Model) -> Self {
        Self {
            tab: EditorTab::Formulas,
            formulas: model
                .formulas
                .iter()
                .map(FormulaDraft::from_formula)
                .collect(),
            params: model.params.iter().map(ParamDraft::from_param).collect(),
            error: None,
        }
    }

    fn to_model(&self) -> Result<Model, String> {
        let params = self
            .params
            .iter()
            .map(ParamDraft::to_param)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Model {
            params,
            formulas: self.formulas.iter().map(FormulaDraft::to_formula).collect(),
        })
    }

    fn check(&self) -> Result<Model, Vec<String>> {
        let model = self.to_model().map_err(|error| vec![error])?;
        let problems = model.validate();
        if problems.is_empty() {
            Ok(model)
        } else {
            Err(problems.iter().take(6).map(ToString::to_string).collect())
        }
    }

    fn reset_default(&mut self) {
        *self = Self::from_model(&default_model());
    }
}

struct Outcome {
    result: CalcResult,
    report: String,
}

/// Материальный баланс стандартной модели BreadCalc. Строится только если
/// в результате есть `Bt` и `Bres`; пользовательская модель без этих формул
/// просто не показывает схему.
struct MassFlow {
    mc: f64,
    water: f64,
    dough: f64,
    output: f64,
    losses: f64,
    parts: [FlowPart; 4],
}

struct FlowPart {
    label: &'static str,
    value: f64,
    detail: &'static str,
}

impl MassFlow {
    fn from_result(result: &CalcResult) -> Option<Self> {
        let mc = *result.vars.get("Mc")?;
        let dough = result.value("Bt")?;
        let output = result.value("Bres")?;
        if !mc.is_finite()
            || !dough.is_finite()
            || !output.is_finite()
            || dough <= 0.0
            || output < 0.0
        {
            return None;
        }
        let sum = |ids: &[&str]| -> f64 {
            ids.iter()
                .filter_map(|id| result.value(id))
                .filter(|value| value.is_finite())
                .sum()
        };
        let parts = [
            FlowPart {
                label: "Подготовка",
                value: sum(&["Pm", "Ptm", "Zbr", "Zrazd"]),
                detail: "Пм + Птм + Збр + Зразд",
            },
            FlowPart {
                label: "Упёк",
                value: sum(&["Zup"]),
                detail: "Зуп",
            },
            FlowPart {
                label: "Усушка",
                value: sum(&["Zus"]),
                detail: "Зус",
            },
            FlowPart {
                label: "Крошка и брак",
                value: sum(&["Pkr", "Psht", "Pbr"]),
                detail: "Пкр + Пшт + Пбр",
            },
        ];
        let losses = parts.iter().map(|part| part.value).sum();
        Some(Self {
            mc,
            water: (dough - mc).max(0.0),
            dough,
            output,
            losses,
            parts,
        })
    }

    fn balance(&self) -> f64 {
        self.losses + self.output
    }
}

fn flow_fractions(values: &[f64]) -> Vec<f32> {
    let total: f64 = values.iter().map(|value| value.max(0.0)).sum();
    if total <= 0.0 {
        return vec![0.0; values.len()];
    }
    values
        .iter()
        .map(|value| (value.max(0.0) / total) as f32)
        .collect()
}

const FLOW_GAP: f32 = 3.0;
const FLOW_RADIUS: u8 = 8;

#[derive(Clone, Copy, Debug, PartialEq)]
struct FlowSegment {
    index: usize,
    rect: Rect,
    first: bool,
    last: bool,
}

/// Раскладка сегментов полосы баланса. Видимые сегменты разделены пустым
/// пространством `gap`; ширины пропорциональны долям, последний сегмент
/// прижат к правому краю. Нулевые сегменты пропускаются целиком, поэтому
/// первый и последний видимые определяются по факту, а не по индексу.
fn flow_segment_layout(bar: Rect, fractions: &[f32], gap: f32) -> Vec<FlowSegment> {
    let visible: Vec<(usize, f32)> = fractions
        .iter()
        .enumerate()
        .filter(|(_, fraction)| **fraction > 0.0)
        .map(|(index, fraction)| (index, *fraction))
        .collect();
    let total: f32 = visible.iter().map(|(_, fraction)| *fraction).sum();
    if visible.is_empty() || total <= 0.0 {
        return Vec::new();
    }
    let usable = (bar.width() - gap * (visible.len() - 1) as f32).max(0.0);
    let last_index = visible.len() - 1;
    let mut segments = Vec::with_capacity(visible.len());
    let mut x = bar.left();
    for (position, (index, fraction)) in visible.into_iter().enumerate() {
        let last = position == last_index;
        let width = if last {
            (bar.right() - x).max(0.0)
        } else {
            usable * fraction / total
        };
        segments.push(FlowSegment {
            index,
            rect: Rect::from_min_max(pos2(x, bar.top()), pos2(x + width, bar.bottom())),
            first: position == 0,
            last,
        });
        x += width + gap;
    }
    segments
}

pub struct BreadState {
    presets: Vec<Preset>,
    model: Model,
    preset_idx: Option<usize>,
    name: String,
    rows: Vec<Row>,
    params: Vec<DraftParam>,
    groups: Vec<(String, bool)>,
    outcome: Option<Outcome>,
    error: Option<String>,
    row_errors: Vec<(usize, u8)>,
    param_errors: Vec<usize>,
    save_txt: Option<FileTask<PathBuf>>,
    save_html: Option<FileTask<PathBuf>>,
    save_json: Option<FileTask<PathBuf>>,
    open_json: Option<FileTask<Document>>,
    editor: Option<ModelEditor>,
    save_model_task: Option<FileTask<PathBuf>>,
    open_model_task: Option<FileTask<Model>>,
    dirty: bool,
    model_revision: u64,
    examples_open: bool,
    pending_delete: Option<usize>,
    delete_opened_at: Instant,
}

impl BreadState {
    /// Состояние для документа, использующего модель рабочей папки.
    pub fn with_model(model: Model) -> Self {
        let params = model
            .params
            .iter()
            .map(|param| DraftParam {
                value: theme::fmt_num(param.value),
                param: param.clone(),
            })
            .collect();
        let groups = model
            .groups()
            .into_iter()
            .map(|group| (group, false))
            .collect();
        let mut this = Self {
            presets: presets(),
            model,
            preset_idx: None,
            name: String::new(),
            rows: Vec::new(),
            params,
            groups,
            outcome: None,
            error: None,
            row_errors: Vec::new(),
            param_errors: Vec::new(),
            save_txt: None,
            save_html: None,
            save_json: None,
            open_json: None,
            editor: None,
            save_model_task: None,
            open_model_task: None,
            dirty: true,
            model_revision: 0,
            examples_open: !crate::settings::load().bread_examples_collapsed,
            pending_delete: None,
            delete_opened_at: Instant::now(),
        };
        this.load_preset(0);
        this
    }

    // ── данные ────────────────────────────────────────────────────────────

    fn load_preset(&mut self, index: usize) {
        let preset = self.presets[index].clone();
        self.load_recipe(
            preset.name,
            preset.desc,
            &preset.recipe,
            &preset.overrides,
            &preset.groups,
        );
        self.preset_idx = Some(index);
    }

    fn load_recipe(
        &mut self,
        name: &str,
        _desc: &str,
        recipe: &[Ingredient],
        overrides: &HashMap<String, f64>,
        groups: &HashMap<String, bool>,
    ) {
        self.preset_idx = None;
        self.dirty = true;
        self.name = name.to_string();
        self.rows = recipe.iter().map(Row::from_ingredient).collect();
        for field in &mut self.params {
            let value = overrides
                .get(&field.param.id)
                .copied()
                .unwrap_or(field.param.value);
            field.value = theme::fmt_num(value);
        }
        self.groups = self
            .model
            .groups()
            .into_iter()
            .map(|group| {
                let enabled = groups.get(&group).copied().unwrap_or(false);
                (group, enabled)
            })
            .collect();
        self.recalc();
    }

    fn new_recipe(&mut self) {
        self.preset_idx = None;
        self.dirty = true;
        self.name.clear();
        self.rows = vec![Row::empty()];
        for field in &mut self.params {
            field.value = theme::fmt_num(field.param.value);
        }
        self.groups = self
            .model
            .groups()
            .into_iter()
            .map(|group| (group, false))
            .collect();
        self.error = None;
        self.outcome = None;
    }

    fn save_user_recipe(&mut self, recipes: &mut UserRecipes, ctx: &egui::Context) {
        let Some((items, inputs)) = self.build_draft() else {
            if self.error.is_none() {
                self.error = Some("Проверьте рецептуру перед сохранением".into());
            }
            return;
        };
        if self.name.trim().is_empty() {
            self.error = Some("Укажите название изделия".into());
            return;
        }
        let recipe = BreadRecipe {
            name: self.name.trim().to_string(),
            desc: "моя рецептура".into(),
            ingredients: items,
            overrides: inputs.params,
            groups: inputs.groups,
        };
        match recipes.add_bread(recipe) {
            Ok(()) => {
                self.preset_idx = None;
                crate::toast::success(ctx, "Рецептура сохранена");
            }
            Err(error) => self.error = Some(error),
        }
    }

    fn reset_defaults(&mut self) {
        self.dirty = true;
        for field in &mut self.params {
            field.value = theme::fmt_num(field.param.value);
        }
        self.recalc();
    }

    fn build_draft(&mut self) -> Option<(Vec<Ingredient>, Inputs)> {
        self.row_errors.clear();
        self.param_errors.clear();

        if self.rows.is_empty() {
            self.error = Some("Рецептура пуста. Добавьте хотя бы один вид сырья".into());
            return None;
        }

        let mut items = Vec::with_capacity(self.rows.len());
        for (index, row) in self.rows.iter().enumerate() {
            if row.name.trim().is_empty() {
                self.row_errors.push((index, 0));
            }
            let Some(mass) = theme::parse_num(&row.mass) else {
                self.row_errors.push((index, 1));
                continue;
            };
            if mass < 0.0 {
                self.row_errors.push((index, 1));
            }
            let Some(moisture) = theme::parse_num(&row.moisture) else {
                self.row_errors.push((index, 2));
                continue;
            };
            if !(0.0..=100.0).contains(&moisture) {
                self.row_errors.push((index, 2));
            }
            items.push(Ingredient {
                name: row.name.trim().to_string(),
                mass,
                moisture,
            });
        }

        let mut values = std::collections::HashMap::new();
        for (index, field) in self.params.iter().enumerate() {
            match theme::parse_num(&field.value) {
                Some(value) if value.is_finite() => {
                    values.insert(field.param.id.clone(), value);
                }
                _ => self.param_errors.push(index),
            }
        }

        if !self.row_errors.is_empty() || !self.param_errors.is_empty() {
            self.error = Some("Проверьте подсвеченные поля".into());
            return None;
        }

        let (mc, sum_mw) = aggregates(&items);
        if mc <= 0.0 {
            self.error = Some("Суммарная масса сырья должна быть больше нуля".into());
            return None;
        }

        let groups = self.groups.iter().cloned().collect();
        Some((
            items,
            Inputs {
                mc,
                sum_mw,
                cnt: self.rows.len(),
                params: values,
                groups,
            },
        ))
    }

    /// Явный расчёт: кнопка, Enter или загрузка примера.
    pub fn recalc(&mut self) {
        self.calculate();
    }

    /// Живой расчёт при правке поля. Истории в BreadCalc нет, поведение
    /// результата то же, но точки вызова отделены от явного расчёта.
    pub fn recalc_live(&mut self) {
        self.calculate();
    }

    fn calculate(&mut self) {
        self.error = None;
        let Some((items, inputs)) = self.build_draft() else {
            self.outcome = None;
            return;
        };

        let problems = self.model.validate();
        if !problems.is_empty() {
            let mut message = String::from("В модели есть ошибки:");
            for problem in problems.iter().take(4) {
                message.push_str(&format!("\n• {problem}"));
            }
            if problems.len() > 4 {
                message.push_str(&format!("\n… и ещё {}", problems.len() - 4));
            }
            self.error = Some(message);
            self.outcome = None;
            return;
        }

        match self.model.calculate(&inputs) {
            Ok(result) => {
                let name = if self.name.trim().is_empty() {
                    "Новая рецептура"
                } else {
                    self.name.trim()
                };
                let report = plain_report(name, &items, &self.model, &inputs, &result);
                self.outcome = Some(Outcome { result, report });
            }
            Err(error) => {
                self.error = Some(error);
                self.outcome = None;
            }
        }
    }

    // ── документ ──────────────────────────────────────────────────────────

    fn build_document(&mut self) -> Option<Document> {
        let (items, inputs) = self.build_draft()?;
        let name = if self.name.trim().is_empty() {
            "Новая рецептура".to_string()
        } else {
            self.name.trim().to_string()
        };
        Some(Document {
            version: DOCUMENT_VERSION,
            name,
            ingredients: items,
            parameters: inputs.params,
            groups: inputs.groups,
        })
    }

    fn apply_document(&mut self, document: Document) -> Result<(), String> {
        document.validate()?;
        self.dirty = true;
        if document.parameters.len() != self.model.params.len()
            || document.groups.len() != self.model.groups().len()
        {
            return Err(
                "параметры или группы рецептуры не совпадают с текущей моделью расчёта".into(),
            );
        }
        for param in &self.model.params {
            if !document.parameters.contains_key(&param.id) {
                return Err(format!(
                    "в рецептуре отсутствует параметр текущей модели «{}»",
                    param.id
                ));
            }
        }
        for group in self.model.groups() {
            if !document.groups.contains_key(&group) {
                return Err(format!(
                    "в рецептуре отсутствует группа текущей модели «{group}»"
                ));
            }
        }

        self.preset_idx = None;
        self.name = document.name;
        self.rows = document
            .ingredients
            .iter()
            .map(Row::from_ingredient)
            .collect();
        for field in &mut self.params {
            let value = document.parameters[&field.param.id];
            field.value = theme::fmt_num(value);
        }
        self.groups = self
            .model
            .groups()
            .into_iter()
            .map(|group| {
                let enabled = document.groups.get(&group).copied().unwrap_or(false);
                (group, enabled)
            })
            .collect();
        self.recalc();
        Ok(())
    }

    fn document_for_save(&mut self) -> Result<Vec<u8>, String> {
        let document = self.build_document().ok_or_else(|| {
            self.error
                .clone()
                .unwrap_or_else(|| "Исправьте поля перед сохранением".into())
        })?;
        let mut buffer = Vec::new();
        document.write(&mut buffer)?;
        Ok(buffer)
    }

    // ── действия ──────────────────────────────────────────────────────────

    pub fn recalc_from_ui(&mut self) {
        self.recalc();
    }

    fn open_editor(&mut self) {
        self.editor = Some(ModelEditor::from_model(&self.model));
    }

    fn replace_model(&mut self, model: Model) {
        let values: HashMap<String, String> = self
            .params
            .drain(..)
            .map(|field| (field.param.id, field.value))
            .collect();
        let enabled_groups: HashMap<String, bool> = self.groups.drain(..).collect();
        self.model = model;
        self.params = self
            .model
            .params
            .iter()
            .map(|param| DraftParam {
                value: values
                    .get(&param.id)
                    .cloned()
                    .unwrap_or_else(|| theme::fmt_num(param.value)),
                param: param.clone(),
            })
            .collect();
        self.groups = self
            .model
            .groups()
            .into_iter()
            .map(|group| {
                let enabled = enabled_groups.get(&group).copied().unwrap_or(false);
                (group, enabled)
            })
            .collect();
        self.preset_idx = None;
        self.dirty = true;
        self.recalc();
    }

    pub(crate) fn apply_model(&mut self, model: Model) {
        self.replace_model(model);
        self.model_revision += 1;
    }

    /// Применяет модель, изменённую в другой вкладке рабочей папки.
    pub fn install_model(&mut self, model: &Model, revision: u64) {
        self.replace_model(model.clone());
        self.model_revision = revision;
    }

    pub fn model(&self) -> &Model {
        &self.model
    }

    pub fn model_revision(&self) -> u64 {
        self.model_revision
    }

    pub fn set_model_revision(&mut self, revision: u64) {
        self.model_revision = revision;
    }

    pub fn title(&self) -> String {
        if self.name.trim().is_empty() {
            "Новая рецептура".to_string()
        } else {
            self.name.trim().to_string()
        }
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Короткая строка результата для пина на полотне.
    pub fn key_result(&self) -> Option<String> {
        self.outcome
            .as_ref()
            .and_then(|outcome| crate::canvas::bread_summary(&outcome.result))
    }

    pub fn mark_clean(&mut self) {
        self.dirty = false;
    }

    pub fn set_title(&mut self, title: impl Into<String>) {
        self.name = title.into();
        self.preset_idx = None;
        self.dirty = true;
        self.recalc();
    }

    pub fn document_for_workspace(&mut self) -> Result<Document, String> {
        self.build_document().ok_or_else(|| {
            self.error
                .clone()
                .unwrap_or_else(|| "Проверьте рецептуру".into())
        })
    }

    pub fn apply_workspace_document(&mut self, document: Document) -> Result<(), String> {
        self.apply_document(document)?;
        self.mark_clean();
        Ok(())
    }

    fn save_model(&mut self, ctx: &egui::Context) {
        if self.save_model_task.is_some() {
            return;
        }
        let Some(editor) = &self.editor else {
            return;
        };
        let model = match editor.check() {
            Ok(model) => model,
            Err(problems) => {
                if let Some(editor) = &mut self.editor {
                    editor.error = Some(problems.join("\n"));
                }
                return;
            }
        };
        match FileTask::spawn(ctx, move || Format::Model.save_model("model", &model)) {
            Ok(task) => self.save_model_task = Some(task),
            Err(error) => {
                if let Some(editor) = &mut self.editor {
                    editor.error = Some(error);
                }
            }
        }
    }

    fn open_model(&mut self, ctx: &egui::Context) {
        if self.open_model_task.is_some() {
            return;
        }
        match FileTask::spawn(ctx, || Format::Model.open_model()) {
            Ok(task) => self.open_model_task = Some(task),
            Err(error) => {
                if let Some(editor) = &mut self.editor {
                    editor.error = Some(error);
                }
            }
        }
    }

    fn copy_report(&mut self, ctx: &egui::Context) {
        let Some(outcome) = &self.outcome else {
            self.error = Some("Сначала выполните расчёт".into());
            return;
        };
        ctx.copy_text(outcome.report.clone());
        crate::toast::success(ctx, "Скопировано");
    }

    pub fn save_txt(&mut self, ctx: &egui::Context) {
        let Some(report) = self.outcome.as_ref().map(|o| o.report.clone()) else {
            self.error = Some("Сначала выполните расчёт".into());
            return;
        };
        if self.save_txt.is_some() {
            return;
        }
        match FileTask::spawn(ctx, move || Format::Text.save("raschet", report)) {
            Ok(task) => self.save_txt = Some(task),
            Err(error) => self.error = Some(error),
        }
    }

    fn save_html(&mut self, ctx: &egui::Context) {
        let Some(report) = self.outcome.as_ref().map(|o| o.report.clone()) else {
            self.error = Some("Сначала выполните расчёт".into());
            return;
        };
        if self.save_html.is_some() {
            return;
        }
        let html = crate::math::printable_html(&report);
        match FileTask::spawn(ctx, move || Format::Html.save("raschet", html)) {
            Ok(task) => self.save_html = Some(task),
            Err(error) => self.error = Some(error),
        }
    }

    fn save_json(&mut self, ctx: &egui::Context) {
        if self.save_json.is_some() {
            return;
        }
        match self.document_for_save() {
            Ok(bytes) => {
                match FileTask::spawn(ctx, move || Format::Json.save("receptura", bytes)) {
                    Ok(task) => self.save_json = Some(task),
                    Err(error) => self.error = Some(error),
                }
            }
            Err(error) => self.error = Some(error),
        }
    }

    fn open_json(&mut self, ctx: &egui::Context) {
        if self.open_json.is_some() {
            return;
        }
        let task = FileTask::spawn(ctx, || {
            let Some(path) = rfd::FileDialog::new()
                .add_filter("Рецептура", &["json"])
                .pick_file()
            else {
                return Ok(None);
            };
            let file = std::fs::File::open(&path)
                .map_err(|error| format!("Не удалось открыть «{}»: {error}", path.display()))?;
            Document::read(file).map(Some)
        });
        match task {
            Ok(task) => self.open_json = Some(task),
            Err(error) => self.error = Some(error),
        }
    }

    fn poll_tasks(&mut self, ctx: &egui::Context) {
        match FileTask::take_finished(&mut self.save_txt) {
            Some(Ok(Some(_))) => crate::toast::success(ctx, "Отчёт готов"),
            Some(Ok(None)) => crate::toast::info(ctx, "Сохранение отменено"),
            Some(Err(error)) => {
                crate::toast::error(ctx, error.clone());
                self.error = Some(error);
            }
            None => {}
        }
        match FileTask::take_finished(&mut self.save_html) {
            Some(Ok(Some(_))) => crate::toast::success(ctx, "Отчёт готов"),
            Some(Ok(None)) => crate::toast::info(ctx, "Сохранение отменено"),
            Some(Err(error)) => {
                crate::toast::error(ctx, error.clone());
                self.error = Some(error);
            }
            None => {}
        }
        match FileTask::take_finished(&mut self.save_json) {
            Some(Ok(Some(_))) => crate::toast::success(ctx, "Рецептура сохранена"),
            Some(Ok(None)) => crate::toast::info(ctx, "Сохранение отменено"),
            Some(Err(error)) => {
                crate::toast::error(ctx, error.clone());
                self.error = Some(error);
            }
            None => {}
        }
        match FileTask::take_finished(&mut self.open_json) {
            Some(Ok(Some(document))) => match self.apply_document(document) {
                Ok(()) => crate::toast::success(ctx, "Рецептура открыта"),
                Err(error) => {
                    crate::toast::error(ctx, error.clone());
                    self.error = Some(error);
                }
            },
            Some(Ok(None)) => {}
            Some(Err(error)) => {
                crate::toast::error(ctx, error.clone());
                self.error = Some(error);
            }
            None => {}
        }
        match FileTask::take_finished(&mut self.save_model_task) {
            Some(Ok(Some(_))) => crate::toast::success(ctx, "Модель сохранена"),
            Some(Ok(None)) => crate::toast::info(ctx, "Сохранение отменено"),
            Some(Err(error)) => {
                crate::toast::error(ctx, error.clone());
                self.error = Some(error);
            }
            None => {}
        }
        match FileTask::take_finished(&mut self.open_model_task) {
            Some(Ok(Some(model))) => {
                self.editor = Some(ModelEditor::from_model(&model));
                crate::toast::success(ctx, "Модель открыта");
            }
            Some(Ok(None)) => {}
            Some(Err(error)) => {
                crate::toast::error(ctx, error.clone());
                if let Some(editor) = &mut self.editor {
                    editor.error = Some(error);
                } else {
                    self.error = Some(error);
                }
            }
            None => {}
        }
    }

    // ── отрисовка ─────────────────────────────────────────────────────────

    pub fn ui(&mut self, ui: &mut Ui, ctx: &egui::Context, recipes: &mut UserRecipes) {
        self.poll_tasks(ctx);

        egui::Panel::left("bread-sidebar")
            .exact_size(240.0)
            .resizable(false)
            .frame(theme::panel_frame())
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("bread-sidebar-scroll")
                    .scroll_bar_visibility(ScrollBarVisibility::AlwaysVisible)
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.sidebar(ui, recipes));
            });

        egui::Frame::NONE
            .fill(theme::CANVAS.resolve())
            .inner_margin(20)
            .show(ui, |ui| {
                self.header(ui, ctx);
                let wide = ui.available_width() >= 980.0;
                let mut changed = false;
                if wide {
                    let left_width = ((ui.available_width() - 16.0) * 0.58).max(520.0);
                    ui.horizontal_top(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width(left_width);
                            egui::ScrollArea::vertical()
                                .id_salt("bread-left-scroll")
                                .scroll_bar_visibility(ScrollBarVisibility::AlwaysVisible)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    changed |= self.recipe_card(ui, ctx);
                                    ui.add_space(12.0);
                                    changed |= self.params_card(ui);
                                });
                        });
                        ui.add_space(16.0);
                        ui.vertical(|ui| {
                            egui::ScrollArea::vertical()
                                .id_salt("bread-right-scroll")
                                .scroll_bar_visibility(ScrollBarVisibility::AlwaysVisible)
                                .auto_shrink([false, false])
                                .show(ui, |ui| self.results(ui));
                        });
                    });
                } else {
                    egui::ScrollArea::vertical()
                        .id_salt("bread-main-scroll")
                        .scroll_bar_visibility(ScrollBarVisibility::AlwaysVisible)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            changed |= self.recipe_card(ui, ctx);
                            ui.add_space(12.0);
                            changed |= self.params_card(ui);
                            ui.add_space(12.0);
                            self.results(ui);
                        });
                }
                if changed {
                    self.dirty = true;
                    self.recalc_live();
                }
            });
        self.delete_confirm_ui(ctx, recipes);
        self.editor_ui(ctx);
    }

    fn delete_confirm_ui(&mut self, ctx: &egui::Context, recipes: &mut UserRecipes) {
        let Some(index) = self.pending_delete else {
            return;
        };
        let Some(recipe) = recipes.bread.get(index) else {
            self.pending_delete = None;
            return;
        };
        let name = recipe.name.clone();
        match theme::confirm_modal(
            ctx,
            "delete-bread-recipe",
            "Удалить рецептуру?",
            &format!("«{name}» будет удалена из списка сохранённых. Это действие нельзя отменить."),
            "Удалить",
            self.delete_opened_at,
        ) {
            theme::ConfirmAction::Confirmed => {
                match recipes.remove_bread(index) {
                    Ok(()) => crate::toast::info(ctx, "Рецептура удалена"),
                    Err(error) => {
                        crate::toast::error(ctx, error.clone());
                        self.error = Some(error);
                    }
                }
                self.pending_delete = None;
            }
            theme::ConfirmAction::Cancelled => self.pending_delete = None,
            theme::ConfirmAction::Open => {}
        }
    }

    fn editor_ui(&mut self, ctx: &egui::Context) {
        if self.editor.is_none() {
            return;
        }
        let mut open = true;
        let mut action = None;
        if let Some(editor) = self.editor.as_mut() {
            egui::Window::new("Модель формул")
                .open(&mut open)
                .resizable(true)
                .default_width(820.0)
                .min_width(640.0)
                .show(ctx, |ui| {
                    ui.set_min_width(640.0);
                    ui.horizontal(|ui| {
                        if ui
                            .selectable_label(editor.tab == EditorTab::Formulas, "Формулы")
                            .clicked()
                        {
                            editor.tab = EditorTab::Formulas;
                        }
                        if ui
                            .selectable_label(editor.tab == EditorTab::Params, "Параметры")
                            .clicked()
                        {
                            editor.tab = EditorTab::Params;
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.add(theme::outline("Открыть .cibaria")).clicked() {
                                action = Some(EditorAction::Open);
                            }
                            if ui.add(theme::outline("Сохранить .cibaria")).clicked() {
                                action = Some(EditorAction::Save);
                            }
                        });
                    });
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(
                            "Модель задаёт параметры и формулы расчёта. Её можно передать другому человеку файлом .cibaria.",
                        )
                        .font(theme::ui(11.5, 400))
                        .color(TEXT_FAINT),
                    );
                    if let Some(error) = &editor.error {
                        ui.add_space(8.0);
                        egui::Frame::NONE
                            .fill(theme::DANGER_BG.resolve())
                            .corner_radius(RADIUS_SM)
                            .inner_margin(8)
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(error)
                                        .font(theme::ui(12.0, 400))
                                        .color(DANGER),
                                );
                            });
                    }
                    ui.add_space(8.0);
                    egui::ScrollArea::vertical()
                        .id_salt("bread-model-editor-scroll")
                        .max_height(430.0)
                        .auto_shrink([false, false])
                        .show(ui, |ui| match editor.tab {
                            EditorTab::Formulas => {
                                formula_editor(ui, &mut editor.formulas, &mut action)
                            }
                            EditorTab::Params => {
                                param_editor(ui, &mut editor.params, &mut action)
                            }
                        });
                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.add(theme::primary("Применить")).clicked() {
                            action = Some(EditorAction::Apply);
                        }
                        if ui.add(theme::action("Встроенная модель")).clicked() {
                            action = Some(EditorAction::Reset);
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.add(theme::action("Закрыть")).clicked() {
                                action = Some(EditorAction::Close);
                            }
                        });
                    });
                });
        }
        match action {
            Some(EditorAction::Apply) => {
                let checked = self.editor.as_ref().map(ModelEditor::check);
                match checked {
                    Some(Ok(model)) => {
                        self.apply_model(model);
                        self.editor = None;
                        crate::toast::success(ctx, "Модель обновлена");
                    }
                    Some(Err(problems)) => {
                        if let Some(editor) = &mut self.editor {
                            editor.error = Some(problems.join("\n"));
                        }
                    }
                    None => {}
                }
            }
            Some(EditorAction::Reset) => {
                if let Some(editor) = &mut self.editor {
                    editor.reset_default();
                }
            }
            Some(EditorAction::Save) => self.save_model(ctx),
            Some(EditorAction::Open) => self.open_model(ctx),
            Some(EditorAction::Close) => self.editor = None,
            Some(EditorAction::AddFormula) => {
                if let Some(editor) = &mut self.editor {
                    editor.formulas.push(FormulaDraft::blank());
                }
            }
            Some(EditorAction::RemoveFormula(index)) => {
                if let Some(editor) = &mut self.editor {
                    if index < editor.formulas.len() {
                        editor.formulas.remove(index);
                    }
                }
            }
            Some(EditorAction::AddParam) => {
                if let Some(editor) = &mut self.editor {
                    editor.params.push(ParamDraft::blank());
                }
            }
            Some(EditorAction::RemoveParam(index)) => {
                if let Some(editor) = &mut self.editor {
                    if index < editor.params.len() {
                        editor.params.remove(index);
                    }
                }
            }
            None => {}
        }
        if !open {
            self.editor = None;
        }
    }

    fn sidebar(&mut self, ui: &mut Ui, recipes: &mut UserRecipes) {
        ui.add_space(4.0);
        ui.label(
            RichText::new(Mode::Bread.eyebrow())
                .font(theme::ui(10.0, 600))
                .color(theme::mode_accent(Mode::Bread)),
        );
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
            icons::paint(
                ui.painter(),
                rect.shrink(3.0),
                Icon::Wheat,
                theme::mode_accent(Mode::Bread),
            );
            ui.label(
                RichText::new(Mode::Bread.label())
                    .font(theme::display(24.0))
                    .color(theme::mode_text(Mode::Bread)),
            );
        });
        theme::faint(ui, "расчёт выхода изделия");
        ui.add_space(16.0);

        let examples_were_open = self.examples_open;
        theme::collapsible_section(ui, "Примеры рецептур", &mut self.examples_open);
        if self.examples_open != examples_were_open {
            crate::settings::save_bread_examples_collapsed(!self.examples_open);
        }
        ui.add_space(4.0);
        let mut load_preset = None;
        if self.examples_open {
            let rows: Vec<(String, String)> = self
                .presets
                .iter()
                .map(|preset| (preset.name.to_string(), preset.desc.to_string()))
                .collect();
            for (index, (name, description)) in rows.iter().enumerate() {
                let width = ui.available_width();
                if theme::choice(ui, width, name, description, self.preset_idx == Some(index))
                    .clicked()
                {
                    load_preset = Some(index);
                }
                ui.add_space(2.0);
            }
        }
        if let Some(index) = load_preset {
            self.load_preset(index);
        }

        ui.add_space(12.0);
        ui.separator();
        ui.add_space(8.0);
        theme::section_title(ui, "Мои рецептуры");
        ui.add_space(4.0);
        if recipes.bread.is_empty() {
            theme::faint(ui, "сохранённые рецептуры появятся здесь");
        }
        let user_rows: Vec<(String, String)> = recipes
            .bread
            .iter()
            .map(|recipe| (recipe.name.clone(), recipe.desc.clone()))
            .collect();
        let mut load_user = None;
        let mut remove_user = None;
        for (index, (name, description)) in user_rows.iter().enumerate() {
            let row = theme::recipe_row(ui, name, description, false);
            if row.choice.clicked() {
                load_user = Some(index);
            }
            if row.remove.clicked() {
                remove_user = Some(index);
            }
            ui.add_space(2.0);
        }
        if let Some(index) = load_user {
            let recipe = recipes.bread[index].clone();
            self.load_recipe(
                &recipe.name,
                &recipe.desc,
                &recipe.ingredients,
                &recipe.overrides,
                &recipe.groups,
            );
        }
        if let Some(index) = remove_user {
            self.pending_delete = Some(index);
            self.delete_opened_at = Instant::now();
        }
        ui.add_space(6.0);
        if ui
            .add(theme::outline("Сохранить текущую").icon(Icon::Save).wide())
            .clicked()
        {
            let ctx = ui.ctx().clone();
            self.save_user_recipe(recipes, &ctx);
        }
        ui.add_space(6.0);
        if ui
            .add(theme::secondary("+ Новая").icon(Icon::Plus).wide())
            .clicked()
        {
            self.new_recipe();
        }

        ui.add_space(14.0);
        ui.separator();
        ui.add_space(8.0);
        theme::section_title(ui, "Итоги");
        ui.add_space(4.0);
        match &self.outcome {
            Some(outcome) => {
                for (id, title) in [("Bres", "Выход изделия"), ("SuhYield", "Выход сухариков")]
                {
                    if let Some(value) = outcome.result.value(id) {
                        summary_row(ui, title, &format!("{} кг", fmt2(value)));
                    }
                }
                if let Some(losses) = outcome.result.value("Losses") {
                    summary_row(ui, "Потери", &format!("{} кг", fmt2(losses)));
                }
            }
            None => theme::faint(ui, "рассчитайте рецептуру"),
        }
    }

    fn header(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let wide = ui.available_width() >= 860.0;
        let title = |ui: &mut Ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("Расчёт выхода изделия").font(theme::display(26.0)));
                theme::faint(ui, "BreadCalc · выход изделия, потери и пошаговый отчёт");
            });
        };
        let saving = self.save_txt.is_some();
        if wide {
            ui.horizontal(|ui| {
                title(ui);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            theme::outline(if saving {
                                "Сохранение…"
                            } else {
                                "Сохранить .txt"
                            })
                            .icon(Icon::Report)
                            .busy(saving)
                            .enabled(!saving),
                        )
                        .clicked()
                    {
                        self.save_txt(ctx);
                    }
                    if ui.add(theme::action("Копировать")).clicked() {
                        self.copy_report(ctx);
                    }
                    if ui.add(theme::outline("Формулы…")).clicked() {
                        self.open_editor();
                    }
                    if ui.add(theme::primary("Рассчитать")).clicked() {
                        self.recalc();
                    }
                });
            });
        } else {
            title(ui);
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.add(theme::primary("Рассчитать")).clicked() {
                    self.recalc();
                }
                if ui.add(theme::outline("Формулы…")).clicked() {
                    self.open_editor();
                }
                if ui.add(theme::action("Копировать")).clicked() {
                    self.copy_report(ctx);
                }
                if ui
                    .add(
                        theme::outline(if saving {
                            "Сохранение…"
                        } else {
                            "Сохранить .txt"
                        })
                        .icon(Icon::Report)
                        .busy(saving)
                        .enabled(!saving),
                    )
                    .clicked()
                {
                    self.save_txt(ctx);
                }
            });
        }
        ui.add_space(12.0);
    }

    fn recipe_card(&mut self, ui: &mut Ui, ctx: &egui::Context) -> bool {
        let mut changed = false;
        let row_errors = self.row_errors.clone();
        let content_width = ui.available_width().max(560.0);
        let fixed = COL_INDEX + COL_MASS + COL_MOISTURE + COL_REMOVE + ROW_GAP * 4.0;
        let name_width = (content_width - 40.0 - fixed).max(140.0);

        theme::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                theme::section_title(ui, "Рецептура");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(theme::action("Для печати…").icon(Icon::Report))
                        .clicked()
                    {
                        self.save_html(ctx);
                    }
                    if ui
                        .add(theme::action("Сохранить JSON").icon(Icon::Save))
                        .clicked()
                    {
                        self.save_json(ctx);
                    }
                    if ui
                        .add(theme::action("Открыть…").icon(Icon::Folder))
                        .clicked()
                    {
                        self.open_json(ctx);
                    }
                });
            });
            ui.add_space(8.0);

            ui.label(
                RichText::new("Изделие")
                    .font(theme::ui(11.5, 400))
                    .color(TEXT_FAINT),
            );
            if ui
                .add(
                    TextEdit::singleline(&mut self.name)
                        .hint_text("название изделия")
                        .desired_width(f32::INFINITY),
                )
                .changed()
            {
                changed = true;
            }
            ui.add_space(8.0);

            let header = |ui: &mut Ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = ROW_GAP;
                    cell_text(ui, COL_INDEX, Align2::LEFT_CENTER, "№", true);
                    cell_text(ui, name_width, Align2::LEFT_CENTER, "Сырьё", true);
                    cell_text(ui, COL_MASS, Align2::RIGHT_CENTER, "Масса, кг", true);
                    cell_text(ui, COL_MOISTURE, Align2::RIGHT_CENTER, "Влажность, %", true);
                    cell_text(ui, COL_REMOVE, Align2::LEFT_CENTER, "", true);
                });
            };
            header(ui);
            ui.add_space(2.0);
            ui.separator();
            ui.add_space(2.0);

            let mut remove = None;
            for index in 0..self.rows.len() {
                let name_error = row_errors.contains(&(index, 0));
                let mass_error = row_errors.contains(&(index, 1));
                let moisture_error = row_errors.contains(&(index, 2));
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = ROW_GAP;
                    let (index_rect, _) =
                        ui.allocate_exact_size(vec2(COL_INDEX, 32.0), Sense::hover());
                    ui.painter().text(
                        index_rect.left_center(),
                        Align2::LEFT_CENTER,
                        (index + 1).to_string(),
                        theme::mono(11.5, 400),
                        TEXT_FAINT.resolve(),
                    );
                    let row = &mut self.rows[index];
                    if text_field(ui, &mut row.name, name_width, name_error, false).changed() {
                        changed = true;
                    }
                    if text_field(ui, &mut row.mass, COL_MASS, mass_error, true).changed() {
                        changed = true;
                    }
                    if text_field(ui, &mut row.moisture, COL_MOISTURE, moisture_error, true)
                        .changed()
                    {
                        changed = true;
                    }
                    let response = ui.add_sized(
                        [COL_REMOVE, 32.0],
                        crate::icons::IconButton::new(Icon::Trash, "Удалить строку")
                            .danger()
                            .bare()
                            .size(14.0),
                    );
                    if response.clicked() {
                        remove = Some(index);
                    }
                });
                ui.add_space(3.0);
            }
            if let Some(index) = remove {
                self.rows.remove(index);
                changed = true;
            }

            ui.add_space(4.0);
            let add = egui::Button::new(
                RichText::new("+ Добавить сырьё")
                    .font(theme::ui(13.0, 600))
                    .color(ACCENT_TEXT),
            )
            .fill(CARD.resolve())
            .stroke(Stroke::new(1.0, CARD_BORDER))
            .corner_radius(RADIUS_SM)
            .min_size(vec2(name_width, 32.0));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = ROW_GAP;
                ui.allocate_exact_size(vec2(COL_INDEX, 32.0), Sense::hover());
                if ui.add(add).clicked() {
                    self.rows.push(Row::empty());
                    changed = true;
                }
            });
            ui.add_space(8.0);

            let quick: Vec<Ingredient> = self
                .rows
                .iter()
                .map(|row| Ingredient {
                    name: String::new(),
                    mass: theme::parse_num(&row.mass).unwrap_or(0.0),
                    moisture: theme::parse_num(&row.moisture).unwrap_or(0.0),
                })
                .collect();
            let (mc, sum_mw) = aggregates(&quick);
            let summary = format!(
                "Σ масса m_c = {} кг · Σ(масса·влажность) = {} · позиций: {} · W_ср: {} %",
                format_number(mc),
                format_number(sum_mw),
                self.rows.len(),
                if mc > 0.0 {
                    fmt2(sum_mw / mc)
                } else {
                    "0,00".to_string()
                }
            );
            theme::math_label(ui, &summary, theme::mono(11.0, 400), TEXT_FAINT);
        });
        changed
    }

    fn params_card(&mut self, ui: &mut Ui) -> bool {
        let mut changed = false;
        let mut toggle: Option<usize> = None;
        let param_errors = self.param_errors.clone();
        let labels: Vec<(String, String, String)> = self
            .params
            .iter()
            .map(|field| {
                (
                    field.param.title.clone(),
                    format!("{} · {}", field.param.id, field.param.unit),
                    field.param.note.clone(),
                )
            })
            .collect();

        theme::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                theme::section_title(ui, "Параметры расчёта");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(theme::action("Значения по умолчанию")).clicked() {
                        changed = true;
                        self.reset_defaults();
                    }
                });
            });
            ui.add_space(8.0);

            if !self.groups.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    for (index, (group, enabled)) in self.groups.iter().enumerate() {
                        let chip = egui::Button::selectable(
                            *enabled,
                            RichText::new(format!("Считать: {group}")).font(theme::ui(12.5, 500)),
                        )
                        .fill(if *enabled {
                            theme::ACCENT.linear_multiply(0.22)
                        } else {
                            CARD.resolve()
                        })
                        .stroke(Stroke::new(
                            1.0,
                            if *enabled { ACCENT } else { FIELD_BORDER },
                        ))
                        .corner_radius(RADIUS_SM);
                        if ui.add(chip).clicked() {
                            toggle = Some(index);
                        }
                    }
                });
                ui.add_space(8.0);
            }

            let columns_count = if ui.available_width() >= 860.0 { 3 } else { 2 };
            let chunks: Vec<Vec<usize>> = (0..self.params.len())
                .collect::<Vec<_>>()
                .chunks(self.params.len().div_ceil(columns_count).max(1))
                .map(|chunk| chunk.to_vec())
                .collect();
            ui.columns(columns_count, |columns| {
                for (column_index, indices) in chunks.iter().enumerate() {
                    let ui = &mut columns[column_index.min(columns_count - 1)];
                    for &index in indices {
                        let (title, hint, note) = &labels[index];
                        theme::math_label(ui, title, theme::ui(12.0, 500), TEXT_DIM);
                        let hint_label = Label::new(
                            RichText::new(hint)
                                .font(theme::ui(10.5, 400))
                                .color(TEXT_FAINT),
                        )
                        .truncate();
                        let hint_response = ui.add(hint_label);
                        if !note.is_empty() {
                            hint_response.on_hover_text(note.clone());
                        }
                        let error = param_errors.contains(&index);
                        let field = &mut self.params[index];
                        let width = ui.available_width();
                        if text_field(ui, &mut field.value, width, error, true).changed() {
                            changed = true;
                        }
                        ui.add_space(6.0);
                    }
                }
            });
        });

        if let Some(index) = toggle {
            if let Some(group) = self.groups.get_mut(index) {
                group.1 = !group.1;
            }
            changed = true;
        }
        changed
    }

    fn results(&mut self, ui: &mut Ui) {
        ui.vertical(|ui| {
            if let Some(error) = &self.error {
                egui::Frame::NONE
                    .fill(theme::DANGER_BG.resolve())
                    .corner_radius(RADIUS_SM)
                    .inner_margin(10)
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(error)
                                .font(theme::ui(13.0, 400))
                                .color(DANGER),
                        );
                    });
                ui.add_space(10.0);
            }

            let Some(outcome) = &self.outcome else {
                theme::card(ui, |ui| {
                    ui.set_min_height(120.0);
                    ui.centered_and_justified(|ui| {
                        ui.label(
                            RichText::new("Заполните рецептуру, и шаги расчёта появятся здесь")
                                .font(theme::ui(15.0, 400))
                                .color(TEXT_DIM),
                        );
                    });
                });
                return;
            };

            let flow = MassFlow::from_result(&outcome.result);
            if let Some(flow) = &flow {
                mass_flow_card(ui, flow);
                ui.add_space(10.0);
            }

            let finals: Vec<_> = outcome
                .result
                .steps
                .iter()
                .filter(|step| step.formula.is_final)
                .collect();
            for step in &finals {
                if flow.is_some() && step.formula.id == "Bres" {
                    continue;
                }
                let detail = step.formula.id.clone();
                let animated = ui.ctx().animate_value_with_time(
                    ui.scope_id().with(("bread-final", &step.formula.id)),
                    step.value as f32,
                    motion::duration(motion::RECALC),
                ) as f64;
                let shown = if (animated - step.value).abs() < 0.005 {
                    step.value
                } else {
                    animated
                };
                theme::metric(
                    ui,
                    &step.formula.title,
                    &fmt2(shown),
                    &step.formula.unit,
                    &detail,
                );
                ui.add_space(10.0);
            }

            if flow.is_none() {
                if let Some(losses) = outcome.result.value("Losses") {
                    egui::Frame::NONE
                        .fill(CARD.resolve())
                        .stroke(Stroke::new(1.0, CARD_BORDER))
                        .corner_radius(RADIUS)
                        .inner_margin(egui::Margin::symmetric(12, 10))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("Сумма технологических потерь")
                                        .font(theme::ui(12.5, 400))
                                        .color(TEXT_DIM),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            RichText::new(format!("{} кг", fmt2(losses)))
                                                .font(theme::mono(12.5, 500))
                                                .color(TEXT),
                                        );
                                    },
                                );
                            });
                        });
                    ui.add_space(10.0);
                }
            }

            theme::card(ui, |ui| {
                ui.set_width(ui.available_width());
                theme::section_title(ui, "Пошаговый расчёт");
                ui.add_space(6.0);
                for step in &outcome.result.steps {
                    let head = step.formula.title.clone();
                    let animated_value = step.value;
                    ui.horizontal_top(|ui| {
                        let value_width = 110.0;
                        let title_width = (ui.available_width() - value_width - 10.0).max(120.0);
                        ui.allocate_ui_with_layout(
                            vec2(title_width, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.set_width(title_width);
                                theme::math_label(ui, &head, theme::ui(13.0, 500), TEXT);
                                let formula_text =
                                    format!("{} = {}", step.formula.id, step.expanded);
                                let formula = Label::new(theme::math(
                                    &formula_text,
                                    theme::mono(10.5, 400),
                                    TEXT_FAINT,
                                ))
                                .truncate();
                                ui.add(formula).on_hover_text(formula_text.clone());
                            },
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                            ui.allocate_ui(vec2(value_width, 32.0), |ui| {
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            RichText::new(format!(
                                                "{} {}",
                                                format_number(animated_value).replace('.', ","),
                                                step.formula.unit
                                            ))
                                            .font(theme::mono(12.5, 500))
                                            .color(
                                                if step.formula.is_final {
                                                    ACCENT_TEXT
                                                } else {
                                                    TEXT
                                                },
                                            ),
                                        );
                                    },
                                );
                            });
                        });
                    });
                    ui.add_space(2.0);
                    ui.separator();
                    ui.add_space(2.0);
                }
            });
        });
    }
}

// ── элементы ───────────────────────────────────────────────────────────────

fn editor_caption(ui: &mut Ui, text: &str) {
    ui.label(
        RichText::new(text)
            .font(theme::ui(10.5, 400))
            .color(TEXT_FAINT),
    );
}

fn formula_editor(ui: &mut Ui, formulas: &mut [FormulaDraft], action: &mut Option<EditorAction>) {
    theme::faint(
        ui,
        "ID это короткое имя переменной в выражениях. Порядок строк не важен: программа сама определит зависимости.",
    );
    ui.add_space(8.0);
    if formulas.is_empty() {
        theme::faint(ui, "Пока нет формул. Добавьте первую.");
    }
    for (index, formula) in formulas.iter_mut().enumerate() {
        egui::Frame::NONE
            .fill(theme::FIELD.resolve())
            .stroke(Stroke::new(1.0, FIELD_BORDER))
            .corner_radius(RADIUS_SM)
            .inner_margin(10)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        editor_caption(ui, "ID");
                        ui.add(TextEdit::singleline(&mut formula.id).desired_width(78.0));
                    });
                    ui.vertical(|ui| {
                        editor_caption(ui, "Название");
                        ui.add(TextEdit::singleline(&mut formula.title).desired_width(210.0));
                        if crate::math::has_markup(&formula.title) {
                            theme::math_label(ui, &formula.title, theme::ui(10.5, 400), TEXT_FAINT);
                        }
                    });
                    ui.vertical(|ui| {
                        editor_caption(ui, "Единица");
                        ui.add(TextEdit::singleline(&mut formula.unit).desired_width(62.0));
                    });
                    ui.vertical(|ui| {
                        editor_caption(ui, "Группа");
                        ui.add(TextEdit::singleline(&mut formula.group).desired_width(120.0));
                    });
                    ui.vertical(|ui| {
                        editor_caption(ui, "Итог");
                        ui.checkbox(&mut formula.is_final, "");
                    });
                    if ui
                        .add(
                            crate::icons::IconButton::new(Icon::Trash, "Удалить формулу")
                                .danger()
                                .bare()
                                .size(14.0),
                        )
                        .clicked()
                    {
                        *action = Some(EditorAction::RemoveFormula(index));
                    }
                });
                editor_caption(ui, "Выражение");
                ui.add(
                    TextEdit::singleline(&mut formula.expr)
                        .hint_text("например, Mc * 0.95")
                        .desired_width(f32::INFINITY)
                        .font(egui::TextStyle::Monospace),
                );
            });
        ui.add_space(4.0);
    }
    ui.add_space(4.0);
    if ui.add(theme::outline("+ Формула")).clicked() {
        *action = Some(EditorAction::AddFormula);
    }
}

fn param_editor(ui: &mut Ui, params: &mut [ParamDraft], action: &mut Option<EditorAction>) {
    theme::faint(
        ui,
        "Параметры это числовые значения, которые можно менять перед расчётом.",
    );
    ui.add_space(8.0);
    if params.is_empty() {
        theme::faint(ui, "Пока нет параметров. Добавьте первый.");
    }
    for (index, param) in params.iter_mut().enumerate() {
        egui::Frame::NONE
            .fill(theme::FIELD.resolve())
            .stroke(Stroke::new(1.0, FIELD_BORDER))
            .corner_radius(RADIUS_SM)
            .inner_margin(10)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        editor_caption(ui, "ID");
                        ui.add(TextEdit::singleline(&mut param.id).desired_width(78.0));
                    });
                    ui.vertical(|ui| {
                        editor_caption(ui, "Название");
                        ui.add(TextEdit::singleline(&mut param.title).desired_width(220.0));
                        if crate::math::has_markup(&param.title) {
                            theme::math_label(ui, &param.title, theme::ui(10.5, 400), TEXT_FAINT);
                        }
                    });
                    ui.vertical(|ui| {
                        editor_caption(ui, "Единица");
                        ui.add(TextEdit::singleline(&mut param.unit).desired_width(62.0));
                    });
                    ui.vertical(|ui| {
                        editor_caption(ui, "Значение");
                        ui.add(
                            TextEdit::singleline(&mut param.value)
                                .desired_width(80.0)
                                .font(egui::TextStyle::Monospace),
                        );
                    });
                    if ui
                        .add(
                            crate::icons::IconButton::new(Icon::Trash, "Удалить параметр")
                                .danger()
                                .bare()
                                .size(14.0),
                        )
                        .clicked()
                    {
                        *action = Some(EditorAction::RemoveParam(index));
                    }
                });
                editor_caption(ui, "Подсказка");
                ui.add(
                    TextEdit::singleline(&mut param.note)
                        .hint_text("необязательно")
                        .desired_width(f32::INFINITY),
                );
            });
        ui.add_space(4.0);
    }
    ui.add_space(4.0);
    if ui.add(theme::outline("+ Параметр")).clicked() {
        *action = Some(EditorAction::AddParam);
    }
}

fn cell_text(ui: &mut Ui, width: f32, align: Align2, text: &str, header: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(width, 20.0), egui::Sense::hover());
    let color = if header { TEXT_FAINT } else { TEXT };
    theme::paint_line(
        ui.painter(),
        rect,
        text,
        if header {
            theme::ui(11.0, 600)
        } else {
            theme::ui(13.0, 400)
        },
        color,
        align,
    );
    response
}

fn text_field(
    ui: &mut Ui,
    buffer: &mut String,
    width: f32,
    error: bool,
    mono: bool,
) -> egui::Response {
    ui.scope(|ui| {
        if error {
            let visuals = ui.visuals_mut();
            let stroke = Stroke::new(1.0, DANGER);
            visuals.widgets.inactive.bg_stroke = stroke;
            visuals.widgets.hovered.bg_stroke = stroke;
            visuals.widgets.active.bg_stroke = stroke;
        }
        let mut edit = TextEdit::singleline(buffer).desired_width(width);
        if mono {
            edit = edit
                .font(egui::TextStyle::Monospace)
                .align(Align2::RIGHT_CENTER);
        }
        ui.add(edit)
    })
    .inner
}

fn flow_caption(ui: &mut Ui, label: &str, value: f64, color: Color32) {
    ui.label(
        RichText::new(label)
            .font(theme::ui(11.0, 400))
            .color(TEXT_FAINT),
    );
    ui.label(
        RichText::new(format!("{} кг", fmt2(value)))
            .font(theme::mono(12.5, 500))
            .color(color),
    );
}

fn flow_swatch(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
    ui.painter().rect_filled(rect, 2.0, color);
}

fn flow_percent(value: f64, total: f64) -> String {
    if total <= 0.0 {
        "—".to_string()
    } else {
        format!("{} %", theme::fmt1(value / total * 100.0))
    }
}

fn flow_legend_row(ui: &mut Ui, color: Color32, part: &FlowPart, total: f64) -> Response {
    ui.horizontal(|ui| {
        flow_swatch(ui, color);
        ui.label(
            RichText::new(part.label)
                .font(theme::ui(11.5, 400))
                .color(TEXT_DIM),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new(format!(
                    "{} кг · {}",
                    fmt2(part.value),
                    flow_percent(part.value, total)
                ))
                .font(theme::mono(10.5, 400))
                .color(TEXT_FAINT),
            );
        });
    })
    .response
}

fn mass_flow_card(ui: &mut Ui, flow: &MassFlow) {
    let balance = flow.balance();
    let values = [
        flow.parts[0].value,
        flow.parts[1].value,
        flow.parts[2].value,
        flow.parts[3].value,
        flow.output,
    ];
    let target = flow_fractions(&values);
    let animation = motion::duration(motion::RECALC);
    let animated: Vec<f32> = target
        .iter()
        .enumerate()
        .map(|(index, fraction)| {
            ui.ctx().animate_value_with_time(
                ui.scope_id().with(("flow-fraction", index)),
                *fraction,
                animation,
            )
        })
        .collect();
    let animated_total: f32 = animated.iter().sum();
    let fractions: Vec<f32> = if animated_total > 0.0 {
        animated
            .iter()
            .map(|value| value / animated_total)
            .collect()
    } else {
        vec![0.0; animated.len()]
    };

    theme::card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                theme::section_title(ui, "Материальные потоки");
                theme::faint(ui, "Сырьё → тесто → выход");
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                ui.vertical(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new("кг")
                                .font(theme::ui(11.0, 400))
                                .color(TEXT_FAINT),
                        );
                        ui.label(
                            RichText::new(fmt2(flow.output))
                                .font(theme::mono(22.0, 500))
                                .color(theme::ACCENT_TEXT.resolve()),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new("готовый выход")
                                .font(theme::ui(10.5, 400))
                                .color(TEXT_FAINT),
                        );
                    });
                });
            });
        });
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            flow_caption(ui, "Сырьё", flow.mc, TEXT.resolve());
            ui.label(
                RichText::new("+")
                    .font(theme::ui(12.0, 400))
                    .color(TEXT_FAINT),
            );
            flow_caption(ui, "вода", flow.water, TEXT_DIM.resolve());
            ui.label(
                RichText::new("→")
                    .font(theme::ui(12.0, 400))
                    .color(TEXT_FAINT),
            );
            flow_caption(ui, "тесто", flow.dough, theme::ACCENT_TEXT.resolve());
        });
        ui.add_space(8.0);

        let (bar_rect, bar_response) =
            ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
        let painter = ui.painter();
        let segments = flow_segment_layout(bar_rect, &fractions, FLOW_GAP);
        for segment in &segments {
            let color = if segment.index < 4 {
                theme::chart_loss(segment.index)
            } else {
                theme::chart_secondary()
            };
            painter.rect_filled(
                segment.rect,
                egui::CornerRadius {
                    nw: if segment.first { FLOW_RADIUS } else { 0 },
                    sw: if segment.first { FLOW_RADIUS } else { 0 },
                    ne: if segment.last { FLOW_RADIUS } else { 0 },
                    se: if segment.last { FLOW_RADIUS } else { 0 },
                },
                color,
            );
        }

        let hovered = bar_response.hover_pos().and_then(|position| {
            segments
                .iter()
                .find(|segment| segment.rect.contains(position))
                .map(|segment| segment.index)
        });
        if let Some(segment) =
            hovered.and_then(|index| segments.iter().find(|candidate| candidate.index == index))
        {
            painter.rect_stroke(
                segment.rect.shrink(0.5),
                3.0,
                Stroke::new(1.5, theme::TEXT.resolve()),
                egui::StrokeKind::Inside,
            );
        }
        if let Some(segment) = segments.iter().find(|segment| segment.index == 4) {
            if segment.rect.width() > 96.0 {
                painter.text(
                    segment.rect.center(),
                    Align2::CENTER_CENTER,
                    format!("{} кг", fmt2(flow.output)),
                    theme::mono(12.0, 600),
                    theme::CANVAS.resolve(),
                );
            }
        }

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            flow_swatch(ui, theme::chart_secondary());
            ui.label(
                RichText::new("Выход изделия")
                    .font(theme::ui(11.5, 500))
                    .color(TEXT_DIM),
            );
            ui.label(
                RichText::new(format!("{} кг", fmt2(flow.output)))
                    .font(theme::mono(12.0, 600))
                    .color(TEXT),
            );
            ui.label(
                RichText::new(flow_percent(flow.output, balance))
                    .font(theme::mono(10.5, 400))
                    .color(TEXT_FAINT),
            );
        });
        ui.horizontal(|ui| {
            ui.add_space(16.0);
            ui.label(
                RichText::new(format!(
                    "Потери {} кг · {} от баланса",
                    fmt2(flow.losses),
                    flow_percent(flow.losses, balance)
                ))
                .font(theme::mono(10.5, 400))
                .color(TEXT_FAINT),
            );
        });
        ui.add_space(6.0);
        if ui.available_width() >= 520.0 {
            ui.columns(2, |columns| {
                for (index, part) in flow.parts.iter().enumerate() {
                    let column = &mut columns[index % 2];
                    let response = flow_legend_row(column, theme::chart_loss(index), part, balance);
                    let _ = response.on_hover_text(part.detail);
                }
            });
        } else {
            for (index, part) in flow.parts.iter().enumerate() {
                let response = flow_legend_row(ui, theme::chart_loss(index), part, balance);
                let _ = response.on_hover_text(part.detail);
            }
        }

        if let Some(index) = hovered {
            let text = if index < 4 {
                let part = &flow.parts[index];
                format!(
                    "{}\n{}\n{} кг · {} от баланса",
                    part.label,
                    part.detail,
                    fmt2(part.value),
                    flow_percent(part.value, balance)
                )
            } else {
                format!(
                    "Готовый выход\nBres\n{} кг · {} от баланса",
                    fmt2(flow.output),
                    flow_percent(flow.output, balance)
                )
            };
            let _ = bar_response.on_hover_text(text);
        }
    });
}

fn summary_row(ui: &mut Ui, title: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(title)
                .font(theme::ui(12.0, 400))
                .color(TEXT_FAINT),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new(value)
                    .font(theme::mono(12.5, 500))
                    .color(TEXT),
            );
        });
    });
    ui.add_space(2.0);
}

fn fmt2(value: f64) -> String {
    format!("{value:.2}").replace('.', ",")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn state_with_preset(index: usize) -> BreadState {
        let mut state = BreadState::with_model(default_model());
        state.load_preset(index);
        state
    }

    #[test]
    fn kontrolny_zlack_match_go_golden() {
        let state = state_with_preset(0);
        let outcome = state.outcome.expect("Злаковик считается");
        let bres = outcome.result.value("Bres").expect("выход изделия");
        let suh = outcome.result.value("SuhYield").expect("выход сухариков");
        assert!((bres - 168.13768859961525).abs() < 1e-9);
        assert!((suh - 117.69638201973066).abs() < 1e-9);
        assert!(outcome.report.contains("Bres = 168.14 кг"));
        assert!(outcome.report.contains("SuhYield = 117.70 кг"));
    }

    #[test]
    fn invalid_mass_clears_result() {
        let mut state = state_with_preset(0);
        state.rows[0].mass = "abc".into();
        state.recalc();
        assert!(state.outcome.is_none());
        assert!(state.error.is_some());
    }

    #[test]
    fn empty_recipe_is_reported() {
        let mut state = state_with_preset(2);
        state.rows.clear();
        state.recalc();
        assert!(state.outcome.is_none());
        assert!(state
            .error
            .as_deref()
            .unwrap_or("")
            .contains("Рецептура пуста"));
    }

    #[test]
    fn preset_switch_updates_totals() {
        let mut state = state_with_preset(0);
        assert!(state.outcome.is_some());
        state.load_preset(2);
        let outcome = state.outcome.expect("лепёшка считается");
        assert!(outcome.result.value("SuhYield").is_none());
        assert_eq!(state.rows.len(), 5);
    }

    #[test]
    fn document_roundtrip_applies_state() {
        let mut source = state_with_preset(1);
        let document = source.build_document().expect("документ строится");
        let mut target = state_with_preset(3);
        target
            .apply_document(document)
            .expect("документ применяется");
        assert_eq!(target.rows.len(), 10);
        assert!(target.outcome.is_some());
    }

    #[test]
    fn document_with_foreign_parameters_is_rejected() {
        let mut state = state_with_preset(0);
        let mut document = state.build_document().expect("документ строится");
        let value = document.parameters.remove("Wt").expect("параметр есть");
        document.parameters.insert("WtX".into(), value);
        let error = state.apply_document(document).unwrap_err();
        assert!(error.contains("отсутствует параметр"), "{error}");
    }

    #[test]
    fn model_editor_roundtrips_default_model() {
        let model = default_model();
        let editor = ModelEditor::from_model(&model);
        assert_eq!(editor.check().expect("модель корректна"), model);
    }

    #[test]
    fn model_editor_rejects_broken_expression() {
        let mut editor = ModelEditor::from_model(&default_model());
        editor.formulas[0].expr = "1 +".into();
        assert!(editor.check().is_err());
    }

    #[test]
    fn model_editor_renders() {
        let mut state = state_with_preset(0);
        state.open_editor();
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(1280.0, 820.0),
            )),
            ..Default::default()
        };
        let output = ctx.run_ui(input, |ctx| state.editor_ui(ctx));
        output.drop_without_applying_deltas();
    }

    #[test]
    fn report_matches_golden() {
        let state = state_with_preset(1);
        let outcome = state.outcome.expect("томатный хлеб считается");
        let golden = include_str!("../../bread-core/tests/golden/report_1.txt");
        assert_eq!(outcome.report, golden);
    }

    #[test]
    fn report_html_uses_subscripts() {
        let state = state_with_preset(0);
        let outcome = state.outcome.expect("Злаковик считается");
        let html = crate::math::printable_html(&outcome.report);
        assert!(html.contains("W<sub>ср</sub>"), "{html}");
        assert!(html.contains("m<sub>c</sub>"), "{html}");
        assert!(html.contains("В<sub>хл</sub><sup>расч</sup>"), "{html}");
        assert!(html.contains("<pre>"));
    }

    #[test]
    fn document_parameters_survive_copy() {
        let mut state = state_with_preset(0);
        let document = state.build_document().unwrap();
        let expected: HashMap<String, f64> = document.parameters.clone();
        state.load_preset(4);
        state.apply_document(document.clone()).unwrap();
        for (id, value) in expected {
            let field = state.params.iter().find(|f| f.param.id == id).unwrap();
            let parsed = theme::parse_num(&field.value).unwrap();
            assert!((parsed - value).abs() < 1e-12);
        }
        assert!(!document.ingredients.is_empty());
    }

    #[test]
    fn mass_flow_matches_golden() {
        let state = state_with_preset(0);
        let outcome = state.outcome.expect("Злаковик считается");
        let flow = MassFlow::from_result(&outcome.result).expect("баланс строится");
        assert!((flow.dough - 199.35238095238094).abs() < 1e-9);
        assert!((flow.output - 168.13768859961525).abs() < 1e-9);
        assert!((flow.losses - 31.214692352765688).abs() < 1e-9);
        assert!((flow.mc - 119.0).abs() < 1e-9);
        assert!((flow.water - 80.35238095238094).abs() < 1e-9);
        let sum: f64 = flow.parts.iter().map(|part| part.value).sum::<f64>() + flow.output;
        assert!((sum - flow.dough).abs() < 1e-9);
    }

    #[test]
    fn mass_flow_fractions_sum_to_one() {
        let fractions = flow_fractions(&[3.5, 19.6, 7.1, 0.1, 168.1]);
        let sum: f32 = fractions.iter().sum();
        assert!((sum - 1.0).abs() < 1e-6);
        assert!(fractions[4] > 0.8);
        assert!(flow_fractions(&[0.0; 5]).iter().all(|value| *value == 0.0));
    }

    #[test]
    fn mass_flow_segments_leave_gaps_and_skip_empty() {
        let bar = Rect::from_min_size(pos2(100.0, 20.0), vec2(300.0, 34.0));
        let segments = flow_segment_layout(bar, &[0.25, 0.0, 0.25, 0.5], FLOW_GAP);
        assert_eq!(
            segments
                .iter()
                .map(|segment| segment.index)
                .collect::<Vec<_>>(),
            vec![0, 2, 3]
        );
        assert!(segments[0].first && !segments[0].last);
        assert!(!segments[1].first && !segments[1].last);
        assert!(!segments[2].first && segments[2].last);
        // 300 − 2·3 = 294 → 73.5, 73.5, 147.
        assert!((segments[0].rect.width() - 73.5).abs() < 0.01);
        assert!((segments[2].rect.width() - 147.0).abs() < 0.01);
        assert!((segments[1].rect.left() - segments[0].rect.right() - FLOW_GAP).abs() < 0.01);
        assert!((segments[2].rect.left() - segments[1].rect.right() - FLOW_GAP).abs() < 0.01);
        assert!((segments[2].rect.right() - bar.right()).abs() < 0.01);
    }

    #[test]
    fn mass_flow_segments_handle_zero_and_single() {
        let bar = Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 34.0));
        assert!(flow_segment_layout(bar, &[0.0; 5], FLOW_GAP).is_empty());
        assert!(flow_segment_layout(bar, &[], FLOW_GAP).is_empty());
        let single = flow_segment_layout(bar, &[0.0, 1.0, 0.0], FLOW_GAP);
        assert_eq!(single.len(), 1);
        assert!(single[0].first && single[0].last);
        assert_eq!(single[0].rect.width(), bar.width());
    }

    #[test]
    fn mass_flow_is_absent_without_standard_formulas() {
        let result = CalcResult {
            steps: Vec::new(),
            vars: HashMap::new(),
        };
        assert!(MassFlow::from_result(&result).is_none());
    }
}
