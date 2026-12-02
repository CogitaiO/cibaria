//! Отчёт по лабораторной работе: модель и два чистых рендера.
//!
//! Модель собирается из описания работы, снимка входов и уже готового
//! [`WorkResult`]. Повторный `evaluate`, lookup и проверка норм запрещены:
//! отчёт показывает ровно то, что рассчитал движок.

use std::fmt::Write as _;

use formula_core::format_decimal_ru;

use crate::model::{Field, FieldSource, NormRule, ReferenceSection, Work};
use crate::result::{
    BlockResult, BlockStatus, NormResult, NormStatus, OutputValue, Step, StepKind, WorkInput,
    WorkResult,
};
use crate::value::{SeriesRow, Value};

/// Значение в отчёте.
#[derive(Clone, Debug, PartialEq)]
pub enum ReportValue {
    Number {
        value: f64,
        unit: String,
        precision: u8,
    },
    Text(String),
    Choice {
        value: String,
        label: String,
    },
    Empty,
}

impl ReportValue {
    pub fn number(value: f64, unit: impl Into<String>, precision: u8) -> Self {
        Self::Number {
            value,
            unit: unit.into(),
            precision,
        }
    }

    pub fn text(value: impl Into<String>) -> Self {
        Self::Text(value.into())
    }

    pub fn is_empty(&self) -> bool {
        matches!(self, Self::Empty)
    }

    pub fn display(&self) -> String {
        match self {
            Self::Number {
                value,
                unit,
                precision,
            } => {
                let mut out = format_decimal_ru(*value, *precision as u32);
                if !unit.is_empty() {
                    out.push(' ');
                    out.push_str(unit);
                }
                out
            }
            Self::Text(text) => text.clone(),
            Self::Choice { label, .. } => label.clone(),
            Self::Empty => "—".to_string(),
        }
    }
}

/// Строка исходных данных.
#[derive(Clone, Debug, PartialEq)]
pub struct ReportField {
    pub id: String,
    pub label: String,
    pub value: ReportValue,
    pub source: FieldSource,
    pub source_label: Option<String>,
    pub from_default: bool,
}

/// Выход блока.
#[derive(Clone, Debug, PartialEq)]
pub struct ReportOutput {
    pub id: String,
    pub label: String,
    pub value: ReportValue,
}

/// Норма с сохранённым структурированным правилом для SVG-шкалы.
#[derive(Clone, Debug, PartialEq)]
pub struct ReportNorm {
    pub id: String,
    pub label: String,
    pub output: String,
    pub status: NormStatus,
    pub observed: Option<f64>,
    pub observed_value: ReportValue,
    pub rule_text: String,
    pub rule: NormRule,
    pub decimals: u8,
    pub unit: String,
    pub message: String,
}

/// Блок отчёта.
#[derive(Clone, Debug, PartialEq)]
pub struct ReportBlock {
    pub id: String,
    pub code: String,
    pub title: String,
    pub status: BlockStatus,
    pub inputs: Vec<ReportField>,
    pub outputs: Vec<ReportOutput>,
    pub norms: Vec<ReportNorm>,
    pub steps: Vec<Step>,
    pub issues: Vec<String>,
}

/// Главный результат.
#[derive(Clone, Debug, PartialEq)]
pub struct ReportKey {
    pub label: String,
    pub value: ReportValue,
    pub block: String,
    pub output: String,
}

/// Строка сводки по образцу: ключевой показатель блока и применимые нормы.
#[derive(Clone, Debug, PartialEq)]
pub struct ReportSummaryRow {
    pub code: String,
    pub title: String,
    pub value: ReportValue,
    pub norms: Vec<ReportNorm>,
    /// Итог по нормам строки: Fail важнее NotChecked, NotChecked важнее Pass.
    pub status: Option<NormStatus>,
    pub block_status: BlockStatus,
}

/// Полная модель отчёта.
#[derive(Clone, Debug, PartialEq)]
pub struct ReportModel {
    pub work_id: String,
    pub work_code: String,
    pub work_title: String,
    pub sample_name: String,
    pub preliminary: bool,
    pub incomplete: Vec<String>,
    pub common: Vec<ReportField>,
    pub blocks: Vec<ReportBlock>,
    pub summary: Vec<ReportSummaryRow>,
    pub issues: Vec<String>,
    pub key: Option<ReportKey>,
    pub references: Vec<ReferenceSection>,
}

impl ReportModel {
    pub fn build(
        work: &Work,
        sample_name: &str,
        input: &WorkInput,
        result: &WorkResult,
        draft_error: Option<&str>,
    ) -> Self {
        let mut context = input.common.clone();
        for block in &result.blocks {
            for echo in &block.input_echo {
                context.insert(echo.field.clone(), echo.value.clone());
            }
        }

        let common = work
            .common
            .iter()
            .map(|field| {
                let value = input
                    .common
                    .get(&field.id)
                    .map_or(ReportValue::Empty, |value| value_from(field, value));
                ReportField {
                    id: field.id.clone(),
                    label: field.label.clone(),
                    value,
                    source: field.source.clone(),
                    source_label: None,
                    from_default: false,
                }
            })
            .collect();

        let mut incomplete = Vec::new();
        if let Some(error) = draft_error.filter(|error| !error.trim().is_empty()) {
            incomplete.push(error.to_string());
        }
        if !result.complete {
            incomplete.push("Расчёт неполный".to_string());
        }
        for block in &result.blocks {
            if !matches!(block.status, BlockStatus::Ok | BlockStatus::Warning) {
                let label = work
                    .block(&block.id)
                    .map_or(block.id.as_str(), |block| block.code.as_str());
                let title = work
                    .block(&block.id)
                    .map_or(block.id.as_str(), |block| block.title.as_str());
                incomplete.push(format!("Блок {label} «{title}»: {}", block.status));
            }
        }
        if !result.complete
            && result
                .blocks
                .iter()
                .all(|block| matches!(block.status, BlockStatus::Ok | BlockStatus::Warning))
        {
            incomplete
                .push("Не заполнены обязательные общие поля, от которых зависят нормы".to_string());
        }
        for block in &work.blocks {
            if result.block(&block.id).is_none() {
                incomplete.push(format!("Блок {} «{}» отсутствует", block.code, block.title));
            }
        }
        let preliminary = !incomplete.is_empty() || !result.complete;

        let blocks: Vec<ReportBlock> = work
            .blocks
            .iter()
            .map(|block| report_block(work, block, result.block(&block.id), &context))
            .collect();
        let summary = work
            .blocks
            .iter()
            .zip(blocks.iter())
            .filter_map(|(block, report)| summary_row(block, report))
            .collect();

        let key = result.key.as_ref().map(|key| ReportKey {
            label: key.label.clone(),
            value: ReportValue::number(key.value, key.unit.clone(), key.precision),
            block: key.block.clone(),
            output: key.output.clone(),
        });

        Self {
            work_id: work.id.clone(),
            work_code: work.code.clone(),
            work_title: work.title.clone(),
            sample_name: if sample_name.trim().is_empty() {
                "Без названия".to_string()
            } else {
                sample_name.to_string()
            },
            preliminary,
            incomplete,
            common,
            blocks,
            summary,
            issues: result
                .issues
                .iter()
                .map(|issue| issue.message.clone())
                .collect(),
            key,
            references: work.reference.clone(),
        }
    }
}

fn report_block(
    work: &Work,
    block: &crate::model::Block,
    result: Option<&BlockResult>,
    context: &std::collections::BTreeMap<String, Value>,
) -> ReportBlock {
    let status = result.map_or(BlockStatus::Missing, |result| result.status);
    let echo: std::collections::BTreeMap<&str, &crate::result::InputEcho> = result
        .map(|result| {
            result
                .input_echo
                .iter()
                .map(|echo| (echo.field.as_str(), echo))
                .collect()
        })
        .unwrap_or_default();

    let mut inputs = Vec::new();
    for field_id in &block.common_inputs {
        let Some(field) = work.common_field(field_id) else {
            continue;
        };
        let value = context
            .get(field_id.as_str())
            .map_or(ReportValue::Empty, |value| value_from(field, value));
        inputs.push(ReportField {
            id: field.id.clone(),
            label: field.label.clone(),
            value,
            source: field.source.clone(),
            source_label: None,
            from_default: echo
                .get(field_id.as_str())
                .is_some_and(|echo| echo.from_default),
        });
    }

    for field in &block.fields {
        let visible = crate::engine::field_visible(field, context);
        let input_echo = echo.get(field.id.as_str()).copied();
        if !visible && input_echo.is_none() {
            continue;
        }
        let value = input_echo.map_or(ReportValue::Empty, |echo| value_from(field, &echo.value));
        inputs.push(ReportField {
            id: field.id.clone(),
            label: field.label.clone(),
            value,
            source: field.source.clone(),
            source_label: source_label(work, &field.source),
            from_default: input_echo.is_some_and(|echo| echo.from_default),
        });
    }

    let mut outputs = Vec::new();
    for output in &block.outputs {
        let value = result
            .and_then(|result| result.output(&output.id))
            .map_or(ReportValue::Empty, |value| output_value(value));
        outputs.push(ReportOutput {
            id: output.id.clone(),
            label: output.label.clone(),
            value,
        });
    }
    if let Some(result) = result {
        for value in &result.outputs {
            if block.outputs.iter().any(|output| output.id == value.id) {
                continue;
            }
            outputs.push(ReportOutput {
                id: value.id.clone(),
                label: value.label.clone(),
                value: output_value(value),
            });
        }
    }

    let norms: Vec<ReportNorm> = result
        .map(|result| {
            result
                .norms
                .iter()
                .map(|norm| report_norm(block, norm))
                .collect()
        })
        .unwrap_or_default();

    let mut issues: Vec<String> = result
        .map(|result| {
            result
                .issues
                .iter()
                .map(|issue| issue.message.clone())
                .collect()
        })
        .unwrap_or_default();
    if !matches!(status, BlockStatus::Ok | BlockStatus::Warning) && issues.is_empty() {
        issues.push(format!("Блок не рассчитан: {status}"));
        if norms.is_empty() {
            issues.push("Нормы не проверены: блок не рассчитан".to_string());
        }
    }

    ReportBlock {
        id: block.id.clone(),
        code: block.code.clone(),
        title: block.title.clone(),
        status,
        inputs,
        outputs,
        norms,
        steps: result.map_or_else(Vec::new, |result| result.steps.clone()),
        issues,
    }
}

fn report_norm(block: &crate::model::Block, norm: &NormResult) -> ReportNorm {
    let output = block.output(&norm.output);
    let unit = output.map_or("", |output| output.unit.as_str()).to_string();
    let observed_value = norm.observed.map_or(ReportValue::Empty, |observed| {
        ReportValue::number(observed, unit.clone(), norm.decimals)
    });
    ReportNorm {
        id: norm.id.clone(),
        label: norm.label.clone(),
        output: norm.output.clone(),
        status: norm.status,
        observed: norm.observed,
        observed_value,
        rule_text: norm.rule_text.clone(),
        rule: norm.rule,
        decimals: norm.decimals,
        unit,
        message: norm.message.clone(),
    }
}

fn summary_row(block: &crate::model::Block, report: &ReportBlock) -> Option<ReportSummaryRow> {
    let output_id = block.summary_output.as_deref()?;
    let value = report
        .outputs
        .iter()
        .find(|output| output.id == output_id)
        .map_or(ReportValue::Empty, |output| output.value.clone());
    let norms: Vec<ReportNorm> = report
        .norms
        .iter()
        .filter(|norm| norm.output == output_id && norm.status != NormStatus::NotApplicable)
        .cloned()
        .collect();
    let status = if norms.is_empty() {
        None
    } else if norms.iter().any(|norm| norm.status == NormStatus::Fail) {
        Some(NormStatus::Fail)
    } else if norms
        .iter()
        .any(|norm| norm.status == NormStatus::NotChecked)
    {
        Some(NormStatus::NotChecked)
    } else {
        Some(NormStatus::Pass)
    };
    Some(ReportSummaryRow {
        code: block.code.clone(),
        title: block.title.clone(),
        value,
        norms,
        status,
        block_status: report.status,
    })
}

fn source_label(work: &Work, source: &FieldSource) -> Option<String> {
    let FieldSource::BlockOutput { block, output } = source else {
        return None;
    };
    let block = work.block(block)?;
    let output = block.output(output)?;
    Some(format!(
        "из блока {} «{}» · {}",
        block.code, block.title, output.label
    ))
}

fn value_from(field: &Field, value: &Value) -> ReportValue {
    match value {
        Value::Number(number) => ReportValue::number(*number, field.unit.clone(), field.decimals),
        Value::Flag(flag) => ReportValue::text(if *flag { "да" } else { "нет" }),
        Value::Choice(choice) => ReportValue::Choice {
            value: choice.clone(),
            label: field
                .kind
                .options()
                .iter()
                .find(|option| option.value == *choice)
                .map_or_else(|| choice.clone(), |option| option.label.clone()),
        },
        Value::Series(rows) => ReportValue::text(series_text(field, rows)),
    }
}

fn output_value(output: &OutputValue) -> ReportValue {
    output.value.map_or(ReportValue::Empty, |value| {
        ReportValue::number(value, output.unit.clone(), output.precision)
    })
}

fn series_text(field: &Field, rows: &[SeriesRow]) -> String {
    let columns = field.kind.columns();
    rows.iter()
        .enumerate()
        .map(|(index, row)| {
            let cells = columns
                .iter()
                .map(|column| {
                    let value = row.get(&column.id).map_or_else(
                        || "—".to_string(),
                        |value| {
                            let mut text = format_decimal_ru(value, column.decimals as u32);
                            if !column.unit.is_empty() {
                                text.push(' ');
                                text.push_str(&column.unit);
                            }
                            text
                        },
                    );
                    format!("{}: {value}", column.label)
                })
                .collect::<Vec<_>>()
                .join("; ");
            format!("{} — {cells}", index + 1)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn status_ru(status: NormStatus) -> &'static str {
    match status {
        NormStatus::Pass => "в норме",
        NormStatus::Fail => "не соответствует",
        NormStatus::NotApplicable => "не применима",
        NormStatus::NotChecked => "не проверена",
    }
}

fn block_status_ru(status: BlockStatus) -> &'static str {
    match status {
        BlockStatus::Ok => "рассчитан",
        BlockStatus::Warning => "рассчитан с предупреждением",
        BlockStatus::Invalid => "ошибка ввода",
        BlockStatus::Missing => "нет данных",
        BlockStatus::Blocked => "заблокирован",
    }
}

fn field_line(field: &ReportField) -> String {
    let mut line = format!("{}: {}", field.label, field.value.display());
    if field.from_default {
        line.push_str(" (по умолчанию)");
    }
    if let Some(source) = &field.source_label {
        line.push_str(&format!(" [{source}]"));
    }
    line
}

fn step_lookup_lines(step: &Step) -> Vec<String> {
    if step.kind != StepKind::Lookup {
        return Vec::new();
    }
    let Some(x0) = step.x0 else {
        return Vec::new();
    };
    let (Some(y0), Some(x1), Some(y1)) = (step.y0, step.x1, step.y1) else {
        return Vec::new();
    };
    if x0 == x1 {
        vec![format!(
            "Опорная строка: {} → {}",
            format_decimal_ru(x0, 5),
            format_decimal_ru(y0, step.precision as u32)
        )]
    } else {
        vec![format!(
            "Границы: {} → {}; {} → {}",
            format_decimal_ru(x0, 5),
            format_decimal_ru(y0, step.precision as u32),
            format_decimal_ru(x1, 5),
            format_decimal_ru(y1, step.precision as u32)
        )]
    }
}

/// TXT-отчёт: UTF-8, русская запятая, читаемые разделы.
pub fn render_txt(model: &ReportModel) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "Cibaria · лабораторный расчёт");
    let _ = writeln!(out, "Работа {} «{}»", model.work_code, model.work_title);
    let _ = writeln!(out, "Образец: {}", model.sample_name);
    if model.preliminary {
        let _ = writeln!(out, "ПРЕДВАРИТЕЛЬНЫЙ РАСЧЁТ");
        for reason in &model.incomplete {
            let _ = writeln!(out, "  · {reason}");
        }
    }
    let _ = writeln!(out);

    if !model.summary.is_empty() {
        let _ = writeln!(out, "СВОДКА ПО ОБРАЗЦУ");
        for row in &model.summary {
            let _ = writeln!(
                out,
                "  {} {} — {}",
                row.code,
                row.title,
                row.value.display()
            );
            if row.norms.is_empty() {
                let _ = writeln!(out, "    Норма: — · —");
            }
            for norm in &row.norms {
                let _ = writeln!(
                    out,
                    "    Норма: {} · {}",
                    norm.rule_text,
                    status_ru(norm.status)
                );
            }
        }
        let _ = writeln!(out);
    }

    let _ = writeln!(out, "ИСХОДНЫЕ ДАННЫЕ");
    for field in &model.common {
        let _ = writeln!(out, "  {}", field_line(field));
    }
    for block in &model.blocks {
        let _ = writeln!(
            out,
            "  Блок {} «{}» — {}",
            block.code,
            block.title,
            block_status_ru(block.status)
        );
        for field in &block.inputs {
            let _ = writeln!(out, "    {}", field_line(field));
        }
        if block.inputs.is_empty() {
            let _ = writeln!(out, "    —");
        }
    }
    let _ = writeln!(out);

    let _ = writeln!(out, "РЕЗУЛЬТАТЫ");
    for block in &model.blocks {
        let _ = writeln!(
            out,
            "  Блок {} «{}» — {}",
            block.code,
            block.title,
            block_status_ru(block.status)
        );
        for output in &block.outputs {
            let _ = writeln!(out, "    {}: {}", output.label, output.value.display());
        }
        for norm in &block.norms {
            let _ = writeln!(
                out,
                "    Норма «{}»: {} · {} ({})",
                norm.label,
                status_ru(norm.status),
                norm.observed_value.display(),
                norm.rule_text
            );
            if norm.status == NormStatus::Fail {
                let _ = writeln!(out, "      {}", norm.message);
            }
        }
        for issue in &block.issues {
            let _ = writeln!(out, "    ! {issue}");
        }
    }
    if let Some(key) = &model.key {
        let _ = writeln!(out, "  Итог: {} — {}", key.label, key.value.display());
    }
    let _ = writeln!(out);

    let _ = writeln!(out, "ХОД ВЫЧИСЛЕНИЙ");
    for block in &model.blocks {
        if block.steps.is_empty() {
            continue;
        }
        let _ = writeln!(out, "  Блок {} «{}»", block.code, block.title);
        for (index, step) in block.steps.iter().enumerate() {
            let kind = match step.kind {
                StepKind::Formula => "Формула",
                StepKind::Lookup => "Табличный поиск",
                StepKind::Note => "Примечание",
                StepKind::Norm => "Норма",
            };
            let _ = writeln!(out, "    {}. {} [{kind}]", index + 1, step.title);
            if !step.formula.is_empty() {
                let _ = writeln!(out, "       Формула: {}", step.formula);
            }
            if !step.substitution.is_empty() {
                let _ = writeln!(out, "       Подстановка: {}", step.substitution);
            }
            for line in step_lookup_lines(step) {
                let _ = writeln!(out, "       {line}");
            }
            if let Some(value) = step.value {
                let mut text = format_decimal_ru(value, step.precision as u32);
                if !step.unit.is_empty() {
                    text.push(' ');
                    text.push_str(&step.unit);
                }
                let _ = writeln!(out, "       Значение: {text}");
            } else {
                let _ = writeln!(out, "       Значение: —");
            }
        }
    }
    let _ = writeln!(out);

    if !model.issues.is_empty() {
        let _ = writeln!(out, "ПРЕДУПРЕЖДЕНИЯ И ОШИБКИ");
        for issue in &model.issues {
            let _ = writeln!(out, "  · {issue}");
        }
        let _ = writeln!(out);
    }

    let _ = writeln!(out, "ИСТОЧНИКИ");
    for reference in &model.references {
        let _ = writeln!(out, "  {}: {}", reference.title, reference.body);
    }
    out
}

fn esc(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

fn status_class(status: NormStatus) -> &'static str {
    match status {
        NormStatus::Pass => "pass",
        NormStatus::Fail => "fail",
        NormStatus::NotApplicable | NormStatus::NotChecked => "muted",
    }
}

fn svg_scale(norm: &ReportNorm) -> String {
    if !matches!(norm.status, NormStatus::Pass | NormStatus::Fail) {
        return String::new();
    }
    let Some(observed) = norm.observed else {
        return String::new();
    };
    let (low, high, safe_low, safe_high) = match norm.rule {
        NormRule::Range { min, max } => (min, max, min, max),
        NormRule::AtLeast(min) => {
            let high = (min * 1.25).max(min + 1.0);
            (min, high, min, high)
        }
        NormRule::AtMost(max) => (0.0, max, 0.0, max),
    };
    let span = (high - low).max(1e-9);
    let x = 18.0 + ((observed - low) / span).clamp(0.0, 1.0) as f64 * 184.0;
    let safe_left = 18.0 + ((safe_low - low) / span).clamp(0.0, 1.0) as f64 * 184.0;
    let safe_right = 18.0 + ((safe_high - low) / span).clamp(0.0, 1.0) as f64 * 184.0;
    let color = if norm.status == NormStatus::Pass {
        "#1a7f5a"
    } else {
        "#b42318"
    };
    format!(
        r##"<svg class="scale" viewBox="0 0 220 48" role="img" aria-label="{label}: {status}, {value}"><rect x="18" y="16" width="184" height="8" rx="4" fill="#e5e7eb"/><rect x="{sl:.2}" y="16" width="{sw:.2}" height="8" rx="4" fill="#d1fae5"/><circle cx="{x:.2}" cy="20" r="5" fill="{color}" stroke="#fff" stroke-width="2"/><text x="18" y="11" font-size="9" fill="#4b5563">{lo}</text><text x="202" y="11" font-size="9" text-anchor="end" fill="#4b5563">{hi}</text><text x="18" y="40" font-size="10" fill="{color}">{status}</text><text x="202" y="40" font-size="10" text-anchor="end" fill="#111827">{value}</text></svg>"##,
        label = esc(&norm.label),
        status = esc(status_ru(norm.status)),
        value = esc(&norm.observed_value.display()),
        sl = safe_left,
        sw = (safe_right - safe_left).max(0.0),
        x = x,
        lo = esc(&format_decimal_ru(low, norm.decimals as u32)),
        hi = esc(&format_decimal_ru(high, norm.decimals as u32)),
        color = color,
    )
}

fn html_field_row(field: &ReportField) -> String {
    let mut value = esc(&field.value.display());
    if field.from_default {
        value.push_str(" <span class=\"muted\">(по умолчанию)</span>");
    }
    if let Some(source) = &field.source_label {
        value.push_str(&format!(
            " <span class=\"muted\">[{source}]</span>",
            source = esc(source)
        ));
    }
    format!("<tr><th>{}</th><td>{value}</td></tr>", esc(&field.label))
}

fn html_block(block: &ReportBlock) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "<section class=\"card block\"><div class=\"block-head\"><div><span class=\"code\">Блок {}</span><h3>{}</h3></div><span class=\"badge {}\">{}</span></div>",
        esc(&block.code),
        esc(&block.title),
        if matches!(block.status, BlockStatus::Ok | BlockStatus::Warning) {
            "pass"
        } else {
            "fail"
        },
        esc(block_status_ru(block.status))
    );
    if !block.inputs.is_empty() {
        let _ = writeln!(out, "<h4>Исходные данные</h4><table>");
        for field in &block.inputs {
            let _ = writeln!(out, "{}", html_field_row(field));
        }
        let _ = writeln!(out, "</table>");
    }
    let _ = writeln!(out, "<h4>Результаты</h4><table>");
    for output in &block.outputs {
        let _ = writeln!(
            out,
            "<tr><th>{}</th><td>{}</td></tr>",
            esc(&output.label),
            esc(&output.value.display())
        );
    }
    let _ = writeln!(out, "</table>");
    if !block.norms.is_empty() {
        let _ = writeln!(out, "<h4>Нормы</h4>");
        for norm in &block.norms {
            let _ = writeln!(
                out,
                "<div class=\"norm\"><div class=\"norm-head\"><span>{}</span><span class=\"badge {}\">{}</span></div><div class=\"norm-rule\">{} · {}</div>{}<div class=\"muted\">{}</div></div>",
                esc(&norm.label),
                status_class(norm.status),
                esc(status_ru(norm.status)),
                esc(&norm.observed_value.display()),
                esc(&norm.rule_text),
                svg_scale(norm),
                esc(&norm.message)
            );
        }
    }
    if !block.issues.is_empty() {
        let _ = writeln!(out, "<div class=\"issues\">");
        for issue in &block.issues {
            let _ = writeln!(out, "<div>! {}</div>", esc(issue));
        }
        let _ = writeln!(out, "</div>");
    }
    if !block.steps.is_empty() {
        let _ = writeln!(out, "<h4>Ход вычислений</h4>");
        for (index, step) in block.steps.iter().enumerate() {
            let kind = match step.kind {
                StepKind::Formula => "формула",
                StepKind::Lookup => "поиск",
                StepKind::Note => "примечание",
                StepKind::Norm => "норма",
            };
            let _ = writeln!(
                out,
                "<div class=\"step\"><div class=\"step-title\">{} · {} <span class=\"muted\">[{kind}]</span></div>",
                index + 1,
                esc(&step.title)
            );
            if !step.formula.is_empty() {
                let _ = writeln!(out, "<div class=\"formula\">{}</div>", esc(&step.formula));
            }
            if !step.substitution.is_empty() {
                let _ = writeln!(
                    out,
                    "<div class=\"substitution\">{}</div>",
                    esc(&step.substitution)
                );
            }
            for line in step_lookup_lines(step) {
                let _ = writeln!(out, "<div class=\"lookup\">{}</div>", esc(&line));
            }
            if let Some(value) = step.value {
                let mut text = format_decimal_ru(value, step.precision as u32);
                if !step.unit.is_empty() {
                    text.push(' ');
                    text.push_str(&step.unit);
                }
                let _ = writeln!(out, "<div class=\"step-value\">{}</div>", esc(&text));
            } else {
                let _ = writeln!(out, "<div class=\"step-value muted\">—</div>");
            }
            let _ = writeln!(out, "</div>");
        }
    }
    let _ = writeln!(out, "</section>");
    out
}

/// HTML-отчёт: автономный UTF-8, inline CSS/SVG, без скриптов.
pub fn render_html(model: &ReportModel) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "<!doctype html><html lang=\"ru\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>Cibaria · {} · {}</title><style>",
        esc(&model.work_title),
        esc(&model.sample_name)
    );
    out.push_str(
        r#"
:root{color-scheme:light}*{box-sizing:border-box}body{margin:0;background:#f6f7f9;color:#111827;font:14px/1.45 system-ui,-apple-system,"Segoe UI",Roboto,Arial,sans-serif}main{max-width:980px;margin:0 auto;padding:28px 22px 54px}h1{font-size:26px;margin:0 0 4px}h2{font-size:18px;margin:28px 0 10px}h3{font-size:16px;margin:2px 0 0}h4{font-size:12px;text-transform:uppercase;letter-spacing:.06em;color:#4b5563;margin:16px 0 6px}.meta{color:#4b5563;margin:0}.badge{display:inline-block;border-radius:999px;padding:2px 8px;font-size:12px;font-weight:600;white-space:nowrap}.badge.pass{background:#d1fae5;color:#065f46}.badge.fail{background:#fee2e2;color:#991b1b}.badge.muted{background:#e5e7eb;color:#374151}.preliminary{border:1px solid #f59e0b;background:#fffbeb;color:#92400e;padding:10px 12px;border-radius:10px;margin:14px 0}.preliminary ul{margin:6px 0 0 18px;padding:0}.card{background:#fff;border:1px solid #e5e7eb;border-radius:12px;padding:16px 18px;margin:12px 0;box-shadow:0 1px 2px rgba(0,0,0,.04)}.grid{display:grid;grid-template-columns:1fr 1fr;gap:12px}.block-head{display:flex;justify-content:space-between;gap:12px;align-items:flex-start}.code{font-size:12px;color:#6b7280;letter-spacing:.04em;text-transform:uppercase}table{width:100%;border-collapse:collapse;margin:4px 0 8px}th,td{text-align:left;vertical-align:top;padding:5px 8px;border-bottom:1px solid #f0f0f0;overflow-wrap:anywhere}th{width:46%;font-weight:500;color:#374151}td{font-variant-numeric:tabular-nums}.muted{color:#6b7280}.norm{border-top:1px solid #f0f0f0;padding:8px 0}.norm-head{display:flex;justify-content:space-between;gap:10px}.norm-rule{color:#4b5563;font-size:12px;margin-top:2px}.scale{width:100%;max-width:300px;height:48px;margin:4px 0}.summary{font-variant-numeric:tabular-nums}.summary th{width:auto}.summary tr{break-inside:avoid;page-break-inside:avoid}.step{border-left:2px solid #d1d5db;padding:2px 0 2px 12px;margin:10px 0}.step-title{font-weight:600}.formula,.substitution,.lookup{font-family:ui-monospace,SFMono-Regular,Consolas,monospace;font-size:12px;white-space:pre-wrap;overflow-wrap:anywhere;margin-top:3px}.substitution,.lookup{color:#4b5563}.step-value{font-weight:600;margin-top:3px}.issues{background:#fff7ed;border:1px solid #fed7aa;color:#9a3412;border-radius:8px;padding:8px 10px;margin:10px 0}.print-hint{background:#eef2ff;border:1px solid #c7d2fe;color:#3730a3;border-radius:8px;padding:8px 10px;margin:14px 0}footer{margin-top:28px;color:#6b7280;font-size:12px}@page{size:A4;margin:14mm}@media print{body{background:#fff;color:#111}main{max-width:none;padding:0}.print-hint{display:none}.grid{display:block}.card{box-shadow:none;border-color:#ddd;break-inside:auto;page-break-inside:auto;margin:10px 0}.preliminary{break-inside:avoid;page-break-inside:avoid}h2,h3,h4{break-after:avoid;page-break-after:avoid}thead{display:table-header-group}tr,.norm,.step{break-inside:avoid;page-break-inside:avoid}a{color:inherit;text-decoration:none}}
"#,
    );
    out.push_str("</style></head><body><main>");
    let _ = writeln!(
        out,
        "<header><div class=\"meta\">Cibaria · лабораторный расчёт</div><h1>{}</h1><p class=\"meta\">Работа {} · образец: <strong>{}</strong></p></header>",
        esc(&model.work_title),
        esc(&model.work_code),
        esc(&model.sample_name)
    );
    let _ = writeln!(
        out,
        "<div class=\"print-hint\">Печать → Сохранить как PDF. Для A4 выберите масштаб «По размеру страницы».</div>"
    );
    if model.preliminary {
        let _ = writeln!(
            out,
            "<div class=\"preliminary\"><strong>Предварительный расчёт</strong><ul>"
        );
        for reason in &model.incomplete {
            let _ = writeln!(out, "<li>{}</li>", esc(reason));
        }
        let _ = writeln!(out, "</ul></div>");
    }

    if !model.summary.is_empty() {
        let _ = writeln!(
            out,
            "<h2>Сводка по образцу</h2><section class=\"card\"><table class=\"summary\"><thead><tr><th>Показатель</th><th>Значение</th><th>Норма</th><th>Статус</th></tr></thead><tbody>"
        );
        for row in &model.summary {
            let indicator = format!("{} {}", row.code, row.title);
            let value = row.value.display();
            if row.norms.is_empty() {
                let _ = writeln!(
                    out,
                    "<tr><th>{}</th><td>{}</td><td>—</td><td>—</td></tr>",
                    esc(&indicator),
                    esc(&value)
                );
                continue;
            }
            let span = row.norms.len();
            for (index, norm) in row.norms.iter().enumerate() {
                if index == 0 {
                    let _ = writeln!(
                        out,
                        "<tr><th rowspan=\"{span}\">{}</th><td rowspan=\"{span}\">{}</td><td>{}</td><td class=\"{}\">{}</td></tr>",
                        esc(&indicator),
                        esc(&value),
                        esc(&norm.rule_text),
                        status_class(norm.status),
                        esc(status_ru(norm.status))
                    );
                } else {
                    let _ = writeln!(
                        out,
                        "<tr><td>{}</td><td class=\"{}\">{}</td></tr>",
                        esc(&norm.rule_text),
                        status_class(norm.status),
                        esc(status_ru(norm.status))
                    );
                }
            }
        }
        let _ = writeln!(out, "</tbody></table></section>");
    }

    let _ = writeln!(
        out,
        "<h2>Исходные данные</h2><section class=\"card\"><table>"
    );
    for field in &model.common {
        let _ = writeln!(out, "{}", html_field_row(field));
    }
    let _ = writeln!(out, "</table></section>");

    let _ = writeln!(
        out,
        "<h2>Результаты и ход вычислений</h2><div class=\"grid\">"
    );
    for block in &model.blocks {
        let _ = write!(out, "{}", html_block(block));
    }
    let _ = writeln!(out, "</div>");

    if let Some(key) = &model.key {
        let _ = writeln!(
            out,
            "<section class=\"card\"><span class=\"muted\">Итог</span><h3>{} — {}</h3></section>",
            esc(&key.label),
            esc(&key.value.display())
        );
    }

    if !model.issues.is_empty() {
        let _ = writeln!(
            out,
            "<h2>Предупреждения и ошибки</h2><section class=\"card issues\">"
        );
        for issue in &model.issues {
            let _ = writeln!(out, "<div>{}</div>", esc(issue));
        }
        let _ = writeln!(out, "</section>");
    }

    let _ = writeln!(out, "<h2>Источники</h2><section class=\"card\"><table>");
    for reference in &model.references {
        let _ = writeln!(
            out,
            "<tr><th>{}</th><td>{}</td></tr>",
            esc(&reference.title),
            esc(&reference.body)
        );
    }
    let _ = writeln!(out, "</table></section>");
    let _ = writeln!(
        out,
        "<footer>Сформировано Cibaria. Значения хранятся в полной точности, в отчёте — до указанных знаков.</footer></main></body></html>"
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::evaluate;
    use crate::value::SeriesRow;
    use crate::work2;

    fn full_input(method: &str) -> WorkInput {
        let mut input = WorkInput::new();
        input
            .set_common("malt_type", Value::Choice("fermented".into()))
            .set_common("malt_class", Value::Choice("I".into()))
            .set_common("sample_form", Value::Choice("grain".into()))
            .set_common("d_wort", Value::Number(1.01968));
        input.series_row(
            "w2.1",
            "weighings",
            SeriesRow::from_pairs([("m_empty", 20.0), ("m_before", 25.0), ("m_after", 24.5)]),
        );
        input
            .set_block("w2.2", "method", Value::Choice(method.to_string()))
            .set_block("w2.3", "V", Value::Number(1.0))
            .set_block("w2.4", "V1", Value::Number(1.0))
            .set_block("w2.4", "V2", Value::Number(10.0));
        input
    }

    #[test]
    fn full_txt_and_html_contain_scenario() {
        let work = work2::work();
        let input = full_input("cold");
        let result = evaluate(&work, &input);
        let model = ReportModel::build(&work, "Образец 1", &input, &result, None);
        assert!(!model.preliminary);
        let txt = render_txt(&model);
        assert!(txt.contains("Солод ржаной сухой"));
        assert!(txt.contains("Образец 1"));
        assert!(txt.contains("Влага"));
        assert!(txt.contains("Кислотность"));
        assert!(txt.contains("Табличный поиск"));
        assert!(txt.contains("59,1"));
        assert!(txt.contains("ферментированный"));
        assert!(txt.contains("С навеской до сушки"));
        assert!(txt.contains("Опорная строка") || txt.contains("Границы"));

        let html = render_html(&model);
        assert!(html.starts_with("<!doctype html>"));
        assert!(html.contains("@page"));
        assert!(html.contains("@media print"));
        assert!(html.contains("<svg"));
        assert!(html.contains("Печать → Сохранить как PDF"));
        assert!(!html.contains("<script"));
        assert!(!html.contains("http://"));
        assert!(!html.contains("https://"));
    }

    #[test]
    fn html_escapes_user_text() {
        let work = work2::work();
        let input = full_input("cold");
        let result = evaluate(&work, &input);
        let name = "Образец <1> & \"кавычки\"";
        let model = ReportModel::build(&work, name, &input, &result, None);
        let html = render_html(&model);
        assert!(html.contains("Образец &lt;1&gt; &amp; &quot;кавычки&quot;"));
        assert!(!html.contains("Образец <1>"));
    }

    #[test]
    fn preliminary_report_lists_missing_blocks() {
        let work = work2::work();
        let input = WorkInput::new();
        let result = evaluate(&work, &input);
        let model = ReportModel::build(
            &work,
            "Черновик",
            &input,
            &result,
            Some("Ошибка разбора поля V"),
        );
        assert!(model.preliminary);
        assert!(model
            .incomplete
            .iter()
            .any(|reason| reason.contains("Блок 2.1")));
        let txt = render_txt(&model);
        assert!(txt.contains("ПРЕДВАРИТЕЛЬНЫЙ РАСЧЁТ"));
        let html = render_html(&model);
        assert!(html.contains("Предварительный расчёт"));
        assert!(html.contains("Ошибка разбора поля V"));
    }

    #[test]
    fn hot_barley_report_has_two_lookups() {
        let work = work2::work();
        let mut input = full_input("hot_barley");
        input.set_block("w2.2", "d_barley", Value::Number(1.02));
        let result = evaluate(&work, &input);
        let model = ReportModel::build(&work, "Вытяжка", &input, &result, None);
        let txt = render_txt(&model);
        assert!(txt.matches("Табличный поиск").count() >= 2);
        assert!(txt.contains("Экстракт ячменной вытяжки"));
        let html = render_html(&model);
        assert!(html.matches("<svg").count() >= 1);
    }

    #[test]
    fn svg_uses_structured_norm_bounds() {
        let norm = ReportNorm {
            id: "n".into(),
            label: "Показатель".into(),
            output: "M_sv".into(),
            status: NormStatus::Fail,
            observed: Some(15.0),
            observed_value: ReportValue::number(15.0, "%", 1),
            rule_text: "текст правила не для разбора".into(),
            rule: NormRule::Range {
                min: 10.0,
                max: 20.0,
            },
            decimals: 1,
            unit: "%".into(),
            message: "вне нормы".into(),
        };
        let svg = svg_scale(&norm);
        assert!(svg.contains("10,0"));
        assert!(svg.contains("20,0"));
        assert!(!svg.contains("текст правила"));
    }

    #[test]
    fn report_values_display_text_choice_and_empty() {
        assert_eq!(ReportValue::text("да").display(), "да");
        assert_eq!(
            ReportValue::Choice {
                value: "cold".into(),
                label: "холодное".into()
            }
            .display(),
            "холодное"
        );
        assert_eq!(ReportValue::Empty.display(), "—");
        assert_eq!(ReportValue::number(1.25, "%", 1).display(), "1,3 %");
    }

    fn summary_input(second_after: f64) -> WorkInput {
        let mut input = WorkInput::new();
        input
            .set_common("malt_type", Value::Choice("fermented".into()))
            .set_common("malt_class", Value::Choice("I".into()))
            .set_common("sample_form", Value::Choice("grain".into()))
            .set_common("d_wort", Value::Number(1.01968));
        for m_after in [24.610, second_after] {
            input.series_row(
                "w2.1",
                "weighings",
                SeriesRow::from_pairs([
                    ("m_empty", 20.0),
                    ("m_before", 25.0),
                    ("m_after", m_after),
                ]),
            );
        }
        input
            .set_block("w2.2", "method", Value::Choice("cold".into()))
            .set_block("w2.3", "V", Value::Number(0.70))
            .set_block("w2.4", "V1", Value::Number(1.20))
            .set_block("w2.4", "V2", Value::Number(10.00));
        input
    }

    #[test]
    fn summary_has_four_key_indicators_in_block_order() {
        let work = work2::work();
        for block in &work.blocks {
            let output = block
                .summary_output
                .as_deref()
                .expect("у каждого блока должен быть ключевой выход");
            assert!(
                block.output(output).is_some(),
                "блок {}: нет выхода {output}",
                block.code
            );
        }

        let input = summary_input(24.610);
        let result = evaluate(&work, &input);
        let model = ReportModel::build(&work, "Сводка", &input, &result, None);

        assert_eq!(model.summary.len(), 4);
        let codes: Vec<_> = model.summary.iter().map(|row| row.code.as_str()).collect();
        assert_eq!(codes, ["2.1", "2.2", "2.3", "2.4"]);
        let values: Vec<_> = model
            .summary
            .iter()
            .map(|row| row.value.display())
            .collect();
        assert_eq!(values, ["7,8 %", "57,5 %", "39,5 к. ед.", "13,5 ц. ед."]);
        for row in &model.summary {
            assert_eq!(row.status, Some(NormStatus::Pass), "{}", row.code);
            assert_eq!(row.block_status, BlockStatus::Ok, "{}", row.code);
        }
    }

    #[test]
    fn summary_reports_failed_moisture_before_source_data() {
        let work = work2::work();
        let input = summary_input(24.570);
        let result = evaluate(&work, &input);
        let model = ReportModel::build(&work, "Сводка", &input, &result, None);

        let values: Vec<_> = model
            .summary
            .iter()
            .map(|row| row.value.display())
            .collect();
        assert_eq!(values, ["8,2 %", "57,8 %", "39,7 к. ед.", "13,6 ц. ед."]);
        assert_eq!(model.summary[0].status, Some(NormStatus::Fail));
        for row in &model.summary[1..] {
            assert_eq!(row.status, Some(NormStatus::Pass), "{}", row.code);
        }

        let html = render_html(&model);
        let summary_at = html.find("<h2>Сводка по образцу</h2>").unwrap();
        let data_at = html.find("<h2>Исходные данные</h2>").unwrap();
        assert!(summary_at < data_at);
        assert!(html.contains("Показатель"));
        assert!(html.contains("не соответствует"));
        assert!(html.contains(".summary th{width:auto}"));
        assert!(html.contains(".summary tr{break-inside:avoid;page-break-inside:avoid}"));
        assert!(!html.contains("<script"));
        assert!(!html.contains("http"));

        let txt = render_txt(&model);
        let txt_summary_at = txt.find("СВОДКА ПО ОБРАЗЦУ").unwrap();
        let txt_data_at = txt.find("ИСХОДНЫЕ ДАННЫЕ").unwrap();
        assert!(txt_summary_at < txt_data_at);
        assert!(txt.contains("8,2"));
        assert!(txt.contains("не соответствует"));
    }
}
