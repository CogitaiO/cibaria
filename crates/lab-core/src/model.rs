//! Описание работы: поля, блоки, выходы, нормы и справочные разделы.
//!
//! Это данные, а не вычисления. Вычислительный движок живёт в [`crate::engine`],
//! а конкретная работа 2 — в [`crate::work2`].

use crate::value::Value;

/// Вариант выбора в поле [`FieldKind::Choice`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChoiceOption {
    pub value: String,
    pub label: String,
    /// Вариант доступен только при выполнении условия. `None` — всегда.
    pub available_when: Option<Condition>,
}

impl ChoiceOption {
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            available_when: None,
        }
    }

    pub fn with_available_when(mut self, condition: Condition) -> Self {
        self.available_when = Some(condition);
        self
    }
}

/// Колонка серии.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeriesColumn {
    pub id: String,
    pub label: String,
    pub unit: String,
    pub decimals: u8,
}

impl SeriesColumn {
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        unit: impl Into<String>,
        decimals: u8,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            unit: unit.into(),
            decimals,
        }
    }
}

/// Тип поля.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FieldKind {
    Number,
    Flag,
    Choice {
        options: Vec<ChoiceOption>,
    },
    Series {
        columns: Vec<SeriesColumn>,
        min_rows: usize,
        max_rows: usize,
    },
}

impl FieldKind {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Number => "число",
            Self::Flag => "признак",
            Self::Choice { .. } => "выбор",
            Self::Series { .. } => "серия",
        }
    }

    pub fn options(&self) -> &[ChoiceOption] {
        match self {
            Self::Choice { options } => options,
            _ => &[],
        }
    }

    pub fn columns(&self) -> &[SeriesColumn] {
        match self {
            Self::Series { columns, .. } => columns,
            _ => &[],
        }
    }
}

/// Откуда берётся значение поля.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FieldSource {
    Manual,
    BlockOutput { block: String, output: String },
}

impl FieldSource {
    pub fn is_manual(&self) -> bool {
        matches!(self, Self::Manual)
    }
}

/// Включительный диапазон числового поля.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ValueRange {
    pub min: f64,
    pub max: f64,
}

impl ValueRange {
    pub const fn new(min: f64, max: f64) -> Self {
        Self { min, max }
    }
}

/// Значение по умолчанию для незаполненного поля.
#[derive(Clone, Debug, PartialEq)]
pub enum DefaultRule {
    Fixed(Value),
    /// Выбор значения по уже разрешённому полю.
    ByChoice {
        field: String,
        values: Vec<(String, Value)>,
    },
}

/// Условие видимости поля или применимости нормы.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Condition {
    /// Поле должно быть одним из перечисленных значений.
    Choice { field: String, values: Vec<String> },
    /// Признак должен иметь заданное значение.
    Flag { field: String, value: bool },
}

impl Condition {
    pub fn choice(field: impl Into<String>, values: &[&str]) -> Self {
        Self::Choice {
            field: field.into(),
            values: values.iter().map(|value| (*value).to_string()).collect(),
        }
    }

    pub fn flag(field: impl Into<String>, value: bool) -> Self {
        Self::Flag {
            field: field.into(),
            value,
        }
    }

    pub fn field(&self) -> &str {
        match self {
            Self::Choice { field, .. } | Self::Flag { field, .. } => field,
        }
    }
}

/// Поле ввода.
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub id: String,
    pub label: String,
    pub kind: FieldKind,
    pub source: FieldSource,
    pub required: bool,
    pub visible_when: Option<Condition>,
    pub help: String,
    pub range: Option<ValueRange>,
    pub decimals: u8,
    pub unit: String,
    pub default: Option<DefaultRule>,
}

impl Field {
    pub fn number(
        id: impl Into<String>,
        label: impl Into<String>,
        unit: impl Into<String>,
        decimals: u8,
        required: bool,
        range: Option<ValueRange>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            kind: FieldKind::Number,
            source: FieldSource::Manual,
            required,
            visible_when: None,
            help: String::new(),
            range,
            decimals,
            unit: unit.into(),
            default: None,
        }
    }

    pub fn choice(
        id: impl Into<String>,
        label: impl Into<String>,
        options: Vec<ChoiceOption>,
        required: bool,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            kind: FieldKind::Choice { options },
            source: FieldSource::Manual,
            required,
            visible_when: None,
            help: String::new(),
            range: None,
            decimals: 0,
            unit: String::new(),
            default: None,
        }
    }

    pub fn series(
        id: impl Into<String>,
        label: impl Into<String>,
        columns: Vec<SeriesColumn>,
        min_rows: usize,
        max_rows: usize,
        required: bool,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            kind: FieldKind::Series {
                columns,
                min_rows,
                max_rows,
            },
            source: FieldSource::Manual,
            required,
            visible_when: None,
            help: String::new(),
            range: None,
            decimals: 3,
            unit: String::new(),
            default: None,
        }
    }

    pub fn with_help(mut self, help: impl Into<String>) -> Self {
        self.help = help.into();
        self
    }

    pub fn with_visible_when(mut self, condition: Condition) -> Self {
        self.visible_when = Some(condition);
        self
    }

    pub fn with_default(mut self, default: DefaultRule) -> Self {
        self.default = Some(default);
        self
    }

    pub fn with_source(mut self, block: impl Into<String>, output: impl Into<String>) -> Self {
        self.source = FieldSource::BlockOutput {
            block: block.into(),
            output: output.into(),
        };
        self
    }
}

/// Выход блока.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    pub id: String,
    pub label: String,
    /// Короткая подпись для пина и сводки; полная остаётся в отчёте.
    pub short_label: Option<String>,
    pub unit: String,
    pub precision: u8,
}

impl Output {
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        unit: impl Into<String>,
        precision: u8,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            short_label: None,
            unit: unit.into(),
            precision,
        }
    }

    pub fn with_short_label(mut self, label: impl Into<String>) -> Self {
        self.short_label = Some(label.into());
        self
    }
}

/// Правило проверки нормы.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NormRule {
    Range { min: f64, max: f64 },
    AtLeast(f64),
    AtMost(f64),
}

impl NormRule {
    pub fn bounds(&self) -> (Option<f64>, Option<f64>) {
        match *self {
            Self::Range { min, max } => (Some(min), Some(max)),
            Self::AtLeast(min) => (Some(min), None),
            Self::AtMost(max) => (None, Some(max)),
        }
    }
}

/// Проверка нормы для выхода блока.
#[derive(Clone, Debug, PartialEq)]
pub struct NormCheck {
    pub id: String,
    pub label: String,
    pub output: String,
    pub when: Vec<Condition>,
    pub rule: NormRule,
    pub decimals: u8,
    pub message: String,
}

impl NormCheck {
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        output: impl Into<String>,
        when: Vec<Condition>,
        rule: NormRule,
        message: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            output: output.into(),
            when,
            rule,
            decimals: 1,
            message: message.into(),
        }
    }
}

/// Идентификатор вычислителя блока.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockCalc {
    Work2Moisture,
    Work2Extract,
    Work2Acidity,
    Work2Color,
}

/// Блок работы.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub id: String,
    pub code: String,
    pub title: String,
    pub fields: Vec<Field>,
    pub outputs: Vec<Output>,
    pub norms: Vec<NormCheck>,
    /// Ключевой выход блока для сводки отчёта. `None` — блок в сводку не входит.
    pub summary_output: Option<String>,
    /// Общие поля работы, нужные этому блоку.
    pub common_inputs: Vec<String>,
    pub calc: BlockCalc,
}

impl Block {
    pub fn field(&self, id: &str) -> Option<&Field> {
        self.fields.iter().find(|field| field.id == id)
    }

    pub fn output(&self, id: &str) -> Option<&Output> {
        self.outputs.iter().find(|output| output.id == id)
    }

    pub fn with_summary_output(mut self, output: impl Into<String>) -> Self {
        self.summary_output = Some(output.into());
        self
    }
}

/// Главный выход работы и запасной вариант.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyOutput {
    pub block: String,
    pub output: String,
    pub fallback: Option<(String, String)>,
}

/// Справочный раздел отчёта.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReferenceSection {
    pub title: String,
    pub body: String,
}

impl ReferenceSection {
    pub fn new(title: impl Into<String>, body: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            body: body.into(),
        }
    }
}

/// Описание лабораторной работы.
#[derive(Clone, Debug, PartialEq)]
pub struct Work {
    pub id: String,
    pub code: String,
    pub title: String,
    pub common: Vec<Field>,
    pub blocks: Vec<Block>,
    pub key: KeyOutput,
    pub reference: Vec<ReferenceSection>,
}

impl Work {
    pub fn common_field(&self, id: &str) -> Option<&Field> {
        self.common.iter().find(|field| field.id == id)
    }

    pub fn block(&self, id: &str) -> Option<&Block> {
        self.blocks.iter().find(|block| block.id == id)
    }

    pub fn block_index(&self, id: &str) -> Option<usize> {
        self.blocks.iter().position(|block| block.id == id)
    }

    pub fn field(&self, id: &str) -> Option<&Field> {
        self.common_field(id)
            .or_else(|| self.blocks.iter().find_map(|block| block.field(id)))
    }
}
