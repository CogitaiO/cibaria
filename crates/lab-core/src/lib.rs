//! Лабораторные работы Cibaria: модель, реестр, вычисления и нормы.
//!
//! Крейт не зависит от UI и формата хранения. `serde`-зеркало документа живёт
//! в `workspace-core`; здесь только значения, описания полей и расчёт.

mod calcs;
pub mod engine;
pub mod model;
pub mod registry;
pub mod report;
pub mod result;
pub mod value;
pub mod work2;

use std::sync::OnceLock;

pub use engine::{
    choice_available, condition_matches, evaluate, field_default, field_visible, norm_passes,
};
pub use formula_core::{format_decimal_ru, format_significant, LookupSpan, Table1D, TableError};
pub use model::{
    Block, BlockCalc, ChoiceOption, Condition, DefaultRule, Field, FieldKind, FieldSource,
    KeyOutput, NormCheck, NormRule, Output, ReferenceSection, SeriesColumn, ValueRange, Work,
};
pub use registry::{evaluation_order, Registry, RegistryError};
pub use report::{
    render_html, render_txt, ReportBlock, ReportField, ReportKey, ReportModel, ReportNorm,
    ReportOutput, ReportSummaryRow, ReportValue,
};
pub use result::{
    BlockError, BlockResult, BlockStatus, CalcError, FieldError, InputEcho, Issue, IssueKind,
    KeyValue, NormResult, NormStatus, OutputValue, Step, StepKind, WorkInput, WorkResult,
};
pub use value::{SeriesRow, Value};
pub use work2::{
    acidity, barley_weight, color, dry_matter, extract_cold, extract_hot, extract_hot_barley,
    moisture, table6, FormulaError, TABLE6_MAX_D, TABLE6_MIN_D, TABLE6_POINTS, TABLE6_SOURCE,
};

/// Чистые формулы работы 2 в отдельном пространстве имён.
pub mod formulas {
    pub use crate::work2::{
        acidity, barley_weight, color, dry_matter, extract_cold, extract_hot, extract_hot_barley,
        moisture, FormulaError,
    };
}

/// Описание работы 2.
pub fn work2() -> Work {
    work2::work()
}

/// Псевдоним для читаемости: работа 2.
pub fn work_2() -> Work {
    work2()
}

/// Реестр по умолчанию (пока только работа 2).
pub fn default_registry() -> &'static Registry {
    static REGISTRY: OnceLock<Registry> = OnceLock::new();
    REGISTRY.get_or_init(|| Registry::new(vec![work2::work()]))
}
