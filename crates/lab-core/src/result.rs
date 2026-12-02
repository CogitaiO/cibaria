//! Результаты вычисления: блоки, шаги, нормы и итог работы.

use std::collections::BTreeMap;
use std::fmt;

use formula_core::LookupSpan;

use crate::model::FieldSource;
use crate::value::{SeriesRow, Value};

/// Статус блока.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockStatus {
    Ok,
    Warning,
    Invalid,
    Missing,
    Blocked,
}

impl fmt::Display for BlockStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ok => f.write_str("рассчитан"),
            Self::Warning => f.write_str("рассчитан с предупреждением"),
            Self::Invalid => f.write_str("ошибка ввода"),
            Self::Missing => f.write_str("нет данных"),
            Self::Blocked => f.write_str("заблокирован"),
        }
    }
}

/// Вид ошибки поля.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldError {
    Parse,
    Missing,
    Range,
    Domain,
    Conflict,
}

impl fmt::Display for FieldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse => f.write_str("не удалось разобрать значение"),
            Self::Missing => f.write_str("значение не заполнено"),
            Self::Range => f.write_str("значение вне диапазона"),
            Self::Domain => f.write_str("недопустимое значение"),
            Self::Conflict => f.write_str("значение конфликтует с другими полями"),
        }
    }
}

/// Вид ошибки блока.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockError {
    MissingInput,
    InvalidInput,
    TableOutOfRange,
    Upstream,
    Internal,
}

impl fmt::Display for BlockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingInput => f.write_str("не хватает входных данных"),
            Self::InvalidInput => f.write_str("некорректные входные данные"),
            Self::TableOutOfRange => f.write_str("значение вне таблицы"),
            Self::Upstream => f.write_str("зависимость не рассчитана"),
            Self::Internal => f.write_str("внутренняя ошибка расчёта"),
        }
    }
}

/// Ошибка вычисления блока.
#[derive(Clone, Debug, PartialEq)]
pub struct CalcError {
    pub kind: BlockError,
    pub field: Option<String>,
    pub message: String,
}

impl CalcError {
    pub fn new(kind: BlockError, message: impl Into<String>) -> Self {
        Self {
            kind,
            field: None,
            message: message.into(),
        }
    }

    pub fn field(mut self, field: impl Into<String>) -> Self {
        self.field = Some(field.into());
        self
    }

    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new(BlockError::InvalidInput, message)
    }

    pub fn table(message: impl Into<String>) -> Self {
        Self::new(BlockError::TableOutOfRange, message)
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(BlockError::Internal, message)
    }
}

impl fmt::Display for CalcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.message.is_empty() {
            f.write_str(&self.kind.to_string())
        } else {
            f.write_str(&self.message)
        }
    }
}

impl std::error::Error for CalcError {}

/// Вид шага.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepKind {
    Formula,
    Lookup,
    Note,
    Norm,
}

/// Один шаг вычисления для отчёта.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub kind: StepKind,
    pub title: String,
    pub formula: String,
    pub substitution: String,
    pub value: Option<f64>,
    pub unit: String,
    pub precision: u8,
    /// Для [`StepKind::Lookup`] — использованный интервал таблицы.
    pub lookup: Option<LookupSpan>,
    /// Плоские копии полей интервала для отчёта.
    pub x0: Option<f64>,
    pub y0: Option<f64>,
    pub x1: Option<f64>,
    pub y1: Option<f64>,
}

impl Step {
    pub fn new(
        kind: StepKind,
        title: impl Into<String>,
        formula: impl Into<String>,
        substitution: impl Into<String>,
        value: Option<f64>,
        unit: impl Into<String>,
        precision: u8,
    ) -> Self {
        Self {
            kind,
            title: title.into(),
            formula: formula.into(),
            substitution: substitution.into(),
            value,
            unit: unit.into(),
            precision,
            lookup: None,
            x0: None,
            y0: None,
            x1: None,
            y1: None,
        }
    }

    pub fn formula(
        title: impl Into<String>,
        formula: impl Into<String>,
        substitution: impl Into<String>,
        value: f64,
        unit: impl Into<String>,
        precision: u8,
    ) -> Self {
        Self::new(
            StepKind::Formula,
            title,
            formula,
            substitution,
            Some(value),
            unit,
            precision,
        )
    }

    pub fn note(
        title: impl Into<String>,
        formula: impl Into<String>,
        substitution: impl Into<String>,
        value: Option<f64>,
        unit: impl Into<String>,
        precision: u8,
    ) -> Self {
        Self::new(
            StepKind::Note,
            title,
            formula,
            substitution,
            value,
            unit,
            precision,
        )
    }

    pub fn lookup(
        title: impl Into<String>,
        formula: impl Into<String>,
        substitution: impl Into<String>,
        value: f64,
        unit: impl Into<String>,
        precision: u8,
        span: LookupSpan,
    ) -> Self {
        let mut step = Self::new(
            StepKind::Lookup,
            title,
            formula,
            substitution,
            Some(value),
            unit,
            precision,
        );
        step.lookup = Some(span);
        step.x0 = Some(span.x0);
        step.y0 = Some(span.y0);
        step.x1 = Some(span.x1);
        step.y1 = Some(span.y1);
        step
    }
}

/// Строка входных данных, попавшая в расчёт.
#[derive(Clone, Debug, PartialEq)]
pub struct InputEcho {
    pub field: String,
    pub label: String,
    pub value: Value,
    pub display: String,
    pub unit: String,
    pub source: FieldSource,
    /// Значение подставлено правилом по умолчанию, а не введено.
    pub from_default: bool,
}

/// Значение выхода блока. `None` — блок не рассчитан.
#[derive(Clone, Debug, PartialEq)]
pub struct OutputValue {
    pub id: String,
    pub label: String,
    pub value: Option<f64>,
    pub unit: String,
    pub precision: u8,
}

/// Предупреждение или ошибка уровня блока/работы.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IssueKind {
    Field(FieldError),
    Block(BlockError),
    Warning,
}

impl fmt::Display for IssueKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Field(error) => error.fmt(f),
            Self::Block(error) => error.fmt(f),
            Self::Warning => f.write_str("предупреждение"),
        }
    }
}

/// Замечание расчёта.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issue {
    pub kind: IssueKind,
    pub field: Option<String>,
    pub message: String,
}

impl Issue {
    pub fn new(kind: IssueKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            field: None,
            message: message.into(),
        }
    }

    pub fn field(kind: IssueKind, field: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            kind,
            field: Some(field.into()),
            message: message.into(),
        }
    }
}

/// Статус нормы.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NormStatus {
    Pass,
    Fail,
    NotApplicable,
    NotChecked,
}

/// Результат проверки нормы.
#[derive(Clone, Debug, PartialEq)]
pub struct NormResult {
    pub id: String,
    pub output: String,
    pub label: String,
    pub status: NormStatus,
    pub observed: Option<f64>,
    pub rule_text: String,
    pub message: String,
    /// Структурированное правило для шкал отчёта.
    pub rule: crate::model::NormRule,
    pub decimals: u8,
}

/// Результат блока.
#[derive(Clone, Debug, PartialEq)]
pub struct BlockResult {
    pub id: String,
    pub status: BlockStatus,
    pub outputs: Vec<OutputValue>,
    pub norms: Vec<NormResult>,
    pub steps: Vec<Step>,
    pub issues: Vec<Issue>,
    pub input_echo: Vec<InputEcho>,
}

impl BlockResult {
    pub fn output(&self, id: &str) -> Option<&OutputValue> {
        self.outputs.iter().find(|output| output.id == id)
    }

    pub fn output_value(&self, id: &str) -> Option<f64> {
        self.output(id).and_then(|output| output.value)
    }
}

/// Главный результат работы.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyValue {
    pub block: String,
    pub output: String,
    pub label: String,
    pub short_label: Option<String>,
    pub value: f64,
    pub unit: String,
    pub precision: u8,
}

/// Итог работы.
#[derive(Clone, Debug, PartialEq)]
pub struct WorkResult {
    pub work: String,
    pub blocks: Vec<BlockResult>,
    pub key: Option<KeyValue>,
    pub complete: bool,
    pub issues: Vec<Issue>,
}

impl WorkResult {
    pub fn block(&self, id: &str) -> Option<&BlockResult> {
        self.blocks.iter().find(|block| block.id == id)
    }

    pub fn block_value(&self, block: &str, output: &str) -> Option<f64> {
        self.block(block)
            .and_then(|block| block.output_value(output))
    }

    pub fn steps(&self) -> impl Iterator<Item = &Step> {
        self.blocks.iter().flat_map(|block| block.steps.iter())
    }

    pub fn norms(&self) -> impl Iterator<Item = &NormResult> {
        self.blocks.iter().flat_map(|block| block.norms.iter())
    }

    pub fn inputs(&self) -> impl Iterator<Item = &InputEcho> {
        self.blocks.iter().flat_map(|block| block.input_echo.iter())
    }
}

/// Входные данные работы, уже разложенные по полям.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WorkInput {
    pub common: BTreeMap<String, Value>,
    pub blocks: BTreeMap<String, BTreeMap<String, Value>>,
}

impl WorkInput {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_common(&mut self, field: impl Into<String>, value: Value) -> &mut Self {
        self.common.insert(field.into(), value);
        self
    }

    pub fn set_block(
        &mut self,
        block: impl Into<String>,
        field: impl Into<String>,
        value: Value,
    ) -> &mut Self {
        self.blocks
            .entry(block.into())
            .or_default()
            .insert(field.into(), value);
        self
    }

    pub fn series_row(
        &mut self,
        block: impl Into<String>,
        field: impl Into<String>,
        row: SeriesRow,
    ) {
        let entry = self
            .blocks
            .entry(block.into())
            .or_default()
            .entry(field.into())
            .or_insert_with(|| Value::Series(Vec::new()));
        if let Value::Series(rows) = entry {
            rows.push(row);
        } else {
            *entry = Value::Series(vec![row]);
        }
    }
}
