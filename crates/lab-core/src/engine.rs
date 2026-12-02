//! Вычислительный движок: порядок блоков, подстановка источников, нормы.
//!
//! Движок не знает формул: он вызывает вычислитель, объявленный в блоке.
//! Все результаты сохраняются в [`WorkResult`], поэтому отчёт P2.2 собирается
//! без повторного расчёта.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use formula_core::{check_range, format_decimal_ru, round_half_up, ValueError};

use crate::calcs;
use crate::model::{
    ChoiceOption, Condition, Field, FieldKind, FieldSource, NormCheck, NormRule, Output, Work,
};
use crate::registry::evaluation_order;
use crate::result::{
    BlockError, BlockResult, BlockStatus, CalcError, FieldError, InputEcho, Issue, IssueKind,
    KeyValue, NormResult, NormStatus, OutputValue, Step, WorkInput, WorkResult,
};
use crate::value::{SeriesRow, Value};

/// Результат вычислителя блока.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CalcOutcome {
    pub outputs: Vec<OutputValue>,
    pub steps: Vec<Step>,
    pub warnings: Vec<String>,
}

/// Рассчитывает работу по описанию и входным данным.
pub fn evaluate(work: &Work, input: &WorkInput) -> WorkResult {
    let mut work_issues = Vec::new();
    let mut unknown = false;

    for field in input.common.keys() {
        if work.common_field(field).is_none() {
            unknown = true;
            work_issues.push(Issue::field(
                IssueKind::Block(BlockError::InvalidInput),
                field,
                format!("неизвестное общее поле «{field}»"),
            ));
        }
    }
    for block in input.blocks.keys() {
        if work.block(block).is_none() {
            unknown = true;
            work_issues.push(Issue::field(
                IssueKind::Block(BlockError::InvalidInput),
                block,
                format!("неизвестный блок «{block}»"),
            ));
        }
    }

    let order = match evaluation_order(work) {
        Ok(order) => order,
        Err(error) => {
            unknown = true;
            work_issues.push(Issue::new(
                IssueKind::Block(BlockError::Internal),
                error.to_string(),
            ));
            (0..work.blocks.len()).collect()
        }
    };

    let mut common: BTreeMap<String, Value> = input.common.clone();
    let mut defaulted_common = HashSet::new();
    for field in &work.common {
        if common.contains_key(&field.id) {
            continue;
        }
        if !field_visible(field, &common) {
            continue;
        }
        if let Some(value) = field_default(field, &common) {
            common.insert(field.id.clone(), value);
            defaulted_common.insert(field.id.clone());
        }
    }

    let mut blocks = Vec::with_capacity(work.blocks.len());
    for index in order {
        let Some(block) = work.blocks.get(index) else {
            work_issues.push(Issue::new(
                IssueKind::Block(BlockError::Internal),
                "порядок блоков ссылается на несуществующий блок",
            ));
            unknown = true;
            continue;
        };
        blocks.push(evaluate_block(
            work,
            block,
            input,
            &common,
            &defaulted_common,
            &blocks,
        ));
    }

    let key = key_value(work, &blocks);
    let context_complete = normative_context_complete(work, &common);
    let blocks_complete = blocks
        .iter()
        .all(|block| matches!(block.status, BlockStatus::Ok | BlockStatus::Warning));
    let complete = !unknown && context_complete && blocks_complete;

    let mut issues = work_issues;
    for block in &blocks {
        issues.extend(block.issues.iter().cloned());
    }

    WorkResult {
        work: work.id.clone(),
        blocks,
        key,
        complete,
        issues,
    }
}

fn evaluate_block(
    work: &Work,
    block: &crate::model::Block,
    input: &WorkInput,
    common: &BTreeMap<String, Value>,
    defaulted_common: &HashSet<String>,
    previous: &[BlockResult],
) -> BlockResult {
    let mut issues = Vec::new();
    let mut echoes = Vec::new();
    let mut values = BTreeMap::new();
    let mut missing = false;
    let mut invalid = false;
    let mut blocked = false;

    // Общие поля, которые явно нужны блоку.
    for field_id in &block.common_inputs {
        let Some(field) = work.common_field(field_id) else {
            invalid = true;
            issues.push(Issue::field(
                IssueKind::Block(BlockError::Internal),
                field_id,
                format!("блок ссылается на неизвестное общее поле «{field_id}»"),
            ));
            continue;
        };
        if !field_visible(field, common) {
            continue;
        }
        let Some(value) = common.get(field_id) else {
            if field.required {
                missing = true;
                issues.push(Issue::field(
                    IssueKind::Field(FieldError::Missing),
                    field_id,
                    format!("не заполнено поле «{}»", field.label),
                ));
            }
            continue;
        };
        match validate_value(field, value) {
            Ok(()) => {
                values.insert(field_id.clone(), value.clone());
                echoes.push(echo(
                    field,
                    value,
                    FieldSource::Manual,
                    defaulted_common.contains(field_id),
                ));
            }
            Err((kind, message)) => {
                invalid = true;
                issues.push(Issue::field(
                    IssueKind::Field(kind),
                    field_id,
                    format!("{}: {message}", field.label),
                ));
            }
        }
    }

    // Ручные поля блока.
    let empty = BTreeMap::new();
    let block_input = input.blocks.get(&block.id).unwrap_or(&empty);
    for key in block_input.keys() {
        if block.field(key).is_none() {
            invalid = true;
            issues.push(Issue::field(
                IssueKind::Block(BlockError::InvalidInput),
                key,
                format!("неизвестное поле «{key}» в блоке «{}»", block.id),
            ));
        }
    }

    for field in &block.fields {
        if !matches!(field.source, FieldSource::Manual) {
            continue;
        }
        let visible = field_visible(field, &merged(common, &values));
        if !visible {
            continue;
        }
        let raw = block_input.get(&field.id).cloned();
        let value = match raw {
            Some(value) => Some((value, false)),
            None => field_default(field, &merged(common, &values)).map(|value| (value, true)),
        };
        match value {
            Some((value, from_default)) => match validate_value(field, &value) {
                Ok(()) => {
                    values.insert(field.id.clone(), value.clone());
                    echoes.push(echo(field, &value, FieldSource::Manual, from_default));
                }
                Err((kind, message)) => {
                    invalid = true;
                    issues.push(Issue::field(
                        IssueKind::Field(kind),
                        &field.id,
                        format!("{}: {message}", field.label),
                    ));
                }
            },
            None => {
                if field.required {
                    missing = true;
                    issues.push(Issue::field(
                        IssueKind::Field(FieldError::Missing),
                        &field.id,
                        format!("не заполнено поле «{}»", field.label),
                    ));
                }
            }
        }
    }

    // Поля — выходы более ранних блоков.
    for field in &block.fields {
        let FieldSource::BlockOutput {
            block: source_block,
            output: source_output,
        } = &field.source
        else {
            continue;
        };
        if !field_visible(field, &merged(common, &values)) {
            continue;
        }
        let Some(source) = previous.iter().find(|result| result.id == *source_block) else {
            blocked = true;
            issues.push(Issue::field(
                IssueKind::Block(BlockError::Upstream),
                &field.id,
                format!(
                    "поле «{}» зависит от нерассчитанного блока «{source_block}»",
                    field.label
                ),
            ));
            continue;
        };
        if !matches!(source.status, BlockStatus::Ok | BlockStatus::Warning) {
            blocked = true;
            issues.push(Issue::field(
                IssueKind::Block(BlockError::Upstream),
                &field.id,
                format!(
                    "поле «{}» зависит от блока «{source_block}» со статусом «{}»",
                    field.label, source.status
                ),
            ));
            continue;
        }
        let Some(value) = source.output_value(source_output) else {
            blocked = true;
            issues.push(Issue::field(
                IssueKind::Block(BlockError::Upstream),
                &field.id,
                format!(
                    "у блока «{source_block}» нет значения «{source_output}» для поля «{}»",
                    field.label
                ),
            ));
            continue;
        };
        let value = Value::Number(value);
        values.insert(field.id.clone(), value.clone());
        echoes.push(echo(field, &value, field.source.clone(), false));
    }

    let status = if invalid {
        BlockStatus::Invalid
    } else if missing {
        BlockStatus::Missing
    } else if blocked {
        BlockStatus::Blocked
    } else {
        BlockStatus::Ok
    };

    if status != BlockStatus::Ok {
        return BlockResult {
            id: block.id.clone(),
            status,
            outputs: empty_outputs(block),
            norms: Vec::new(),
            steps: Vec::new(),
            issues,
            input_echo: echoes,
        };
    }

    let outcome = match block.calc {
        crate::model::BlockCalc::Work2Moisture => calcs::moisture(block, &values),
        crate::model::BlockCalc::Work2Extract => calcs::extract(block, &values),
        crate::model::BlockCalc::Work2Acidity => calcs::acidity(block, &values),
        crate::model::BlockCalc::Work2Color => calcs::color(block, &values),
    };

    let outcome = match outcome {
        Ok(outcome) => outcome,
        Err(error) => {
            issues.push(Issue {
                kind: IssueKind::Block(error.kind),
                field: error.field,
                message: error.message,
            });
            let status = if error.kind == BlockError::MissingInput {
                BlockStatus::Missing
            } else {
                BlockStatus::Invalid
            };
            return BlockResult {
                id: block.id.clone(),
                status,
                outputs: empty_outputs(block),
                norms: Vec::new(),
                steps: Vec::new(),
                issues,
                input_echo: echoes,
            };
        }
    };

    let mut outputs = Vec::with_capacity(block.outputs.len() + outcome.outputs.len());
    for definition in &block.outputs {
        if let Some(value) = outcome
            .outputs
            .iter()
            .find(|value| value.id == definition.id)
        {
            outputs.push(value.clone());
        } else {
            outputs.push(output_value(definition, None));
        }
    }
    for value in &outcome.outputs {
        if !block
            .outputs
            .iter()
            .any(|definition| definition.id == value.id)
        {
            outputs.push(value.clone());
        }
    }

    let status = if outcome.warnings.is_empty() {
        BlockStatus::Ok
    } else {
        for warning in &outcome.warnings {
            issues.push(Issue::new(IssueKind::Warning, warning.clone()));
        }
        BlockStatus::Warning
    };

    let norms = evaluate_norms(block, &merged(common, &values), &outputs);

    BlockResult {
        id: block.id.clone(),
        status,
        outputs,
        norms,
        steps: outcome.steps,
        issues,
        input_echo: echoes,
    }
}

fn evaluate_norms(
    block: &crate::model::Block,
    context: &BTreeMap<String, Value>,
    outputs: &[OutputValue],
) -> Vec<NormResult> {
    block
        .norms
        .iter()
        .map(|norm| evaluate_norm(norm, context, outputs))
        .collect()
}

fn evaluate_norm(
    norm: &NormCheck,
    context: &BTreeMap<String, Value>,
    outputs: &[OutputValue],
) -> NormResult {
    let applicable = norm
        .when
        .iter()
        .all(|condition| condition_matches(condition, context) == Some(true));
    let rule_text = rule_text(
        &norm.rule,
        norm.decimals,
        output_unit(outputs, &norm.output),
    );
    let observed = outputs
        .iter()
        .find(|output| output.id == norm.output)
        .and_then(|output| output.value);

    if !applicable {
        return NormResult {
            id: norm.id.clone(),
            output: norm.output.clone(),
            label: norm.label.clone(),
            status: NormStatus::NotApplicable,
            observed,
            rule_text,
            message: "норма не применима к выбранному типу, классу или методу".to_string(),
            rule: norm.rule,
            decimals: norm.decimals,
        };
    }

    let Some(observed) = observed else {
        return NormResult {
            id: norm.id.clone(),
            output: norm.output.clone(),
            label: norm.label.clone(),
            status: NormStatus::NotChecked,
            observed: None,
            rule_text,
            message: "не проверено: значение не заполнено".to_string(),
            rule: norm.rule,
            decimals: norm.decimals,
        };
    };

    let pass = norm_passes(norm.rule, observed, norm.decimals);

    NormResult {
        id: norm.id.clone(),
        output: norm.output.clone(),
        label: norm.label.clone(),
        status: if pass {
            NormStatus::Pass
        } else {
            NormStatus::Fail
        },
        observed: Some(observed),
        rule_text,
        rule: norm.rule,
        decimals: norm.decimals,
        message: if pass {
            "в норме".to_string()
        } else if norm.message.is_empty() {
            "не соответствует норме".to_string()
        } else {
            norm.message.clone()
        },
    }
}

/// Проверка правила после half-up округления; границы включительные.
pub fn norm_passes(rule: NormRule, observed: f64, decimals: u8) -> bool {
    let rounded = round_half_up(observed, decimals as u32);
    match rule {
        NormRule::Range { min, max } => rounded >= min && rounded <= max,
        NormRule::AtLeast(min) => rounded >= min,
        NormRule::AtMost(max) => rounded <= max,
    }
}

fn rule_text(rule: &NormRule, decimals: u8, unit: &str) -> String {
    let unit = if unit.is_empty() {
        String::new()
    } else {
        format!(" {unit}")
    };
    match *rule {
        NormRule::Range { min, max } => format!(
            "{}–{}{unit}",
            format_decimal_ru(min, decimals as u32),
            format_decimal_ru(max, decimals as u32)
        ),
        NormRule::AtLeast(min) => {
            format!("не менее {}{unit}", format_decimal_ru(min, decimals as u32))
        }
        NormRule::AtMost(max) => {
            format!("не более {}{unit}", format_decimal_ru(max, decimals as u32))
        }
    }
}

fn output_unit<'a>(outputs: &'a [OutputValue], id: &str) -> &'a str {
    outputs
        .iter()
        .find(|output| output.id == id)
        .map_or("", |output| output.unit.as_str())
}

fn merged(
    common: &BTreeMap<String, Value>,
    block: &BTreeMap<String, Value>,
) -> BTreeMap<String, Value> {
    let mut values = common.clone();
    values.extend(
        block
            .iter()
            .map(|(key, value)| (key.clone(), value.clone())),
    );
    values
}

/// Общая проверка условия. `None` — поле ещё не заполнено.
pub fn condition_matches(condition: &Condition, values: &BTreeMap<String, Value>) -> Option<bool> {
    match condition {
        Condition::Choice {
            field,
            values: allowed,
        } => {
            let value = values.get(field)?;
            let choice = value.as_choice()?;
            Some(allowed.iter().any(|allowed| allowed == choice))
        }
        Condition::Flag { field, value } => {
            let actual = values.get(field)?;
            Some(actual.as_flag()? == *value)
        }
    }
}

/// Видимость поля по общему механизму условий.
pub fn field_visible(field: &Field, values: &BTreeMap<String, Value>) -> bool {
    match &field.visible_when {
        None => true,
        Some(condition) => condition_matches(condition, values) == Some(true),
    }
}

/// Значение по умолчанию, если поле ещё не заполнено.
pub fn field_default(field: &Field, values: &BTreeMap<String, Value>) -> Option<Value> {
    match &field.default {
        None => None,
        Some(crate::model::DefaultRule::Fixed(value)) => Some(value.clone()),
        Some(crate::model::DefaultRule::ByChoice {
            field: source,
            values: rules,
        }) => {
            let choice = values.get(source)?.as_choice()?;
            rules
                .iter()
                .find(|(value, _)| value == choice)
                .map(|(_, value)| value.clone())
        }
    }
}

/// Доступность варианта выбора по его условию.
pub fn choice_available(option: &ChoiceOption, values: &BTreeMap<String, Value>) -> bool {
    match &option.available_when {
        None => true,
        Some(condition) => condition_matches(condition, values) == Some(true),
    }
}

fn validate_value(field: &Field, value: &Value) -> Result<(), (FieldError, String)> {
    match (&field.kind, value) {
        (FieldKind::Number, Value::Number(number)) => {
            if !number.is_finite() {
                return Err((FieldError::Domain, "число должно быть конечным".into()));
            }
            if let Some(range) = field.range {
                if let Err(error) = check_range(*number, range.min, range.max) {
                    let message = match error {
                        ValueError::OutOfRange => format!(
                            "допустимо {}–{}",
                            format_decimal_ru(range.min, field.decimals as u32),
                            format_decimal_ru(range.max, field.decimals as u32)
                        ),
                        other => other.to_string(),
                    };
                    return Err((FieldError::Range, message));
                }
            }
            Ok(())
        }
        (FieldKind::Flag, Value::Flag(_)) => Ok(()),
        (FieldKind::Choice { options }, Value::Choice(choice)) => {
            if options.iter().any(|option| option.value == *choice) {
                Ok(())
            } else {
                Err((
                    FieldError::Domain,
                    format!("недопустимый вариант «{choice}»"),
                ))
            }
        }
        (
            FieldKind::Series {
                columns, max_rows, ..
            },
            Value::Series(rows),
        ) => {
            if rows.len() > *max_rows {
                return Err((
                    FieldError::Range,
                    format!("допустимо не больше {max_rows} строк"),
                ));
            }
            for row in rows {
                for (id, value) in &row.cells {
                    if !columns.iter().any(|column| column.id == *id) {
                        return Err((FieldError::Domain, format!("неизвестная колонка «{id}»")));
                    }
                    if !value.is_finite() {
                        return Err((
                            FieldError::Domain,
                            format!("колонка «{id}» должна быть конечным числом"),
                        ));
                    }
                }
            }
            Ok(())
        }
        (kind, value) => Err((
            FieldError::Domain,
            format!(
                "ожидалось поле «{}», получено «{}»",
                kind.name(),
                value.kind_name()
            ),
        )),
    }
}

fn echo(field: &Field, value: &Value, source: FieldSource, from_default: bool) -> InputEcho {
    InputEcho {
        field: field.id.clone(),
        label: field.label.clone(),
        value: value.clone(),
        display: display_value(field, value),
        unit: field.unit.clone(),
        source,
        from_default,
    }
}

fn display_value(field: &Field, value: &Value) -> String {
    match value {
        Value::Number(number) => format_decimal_ru(*number, field.decimals as u32),
        Value::Flag(flag) => {
            if *flag {
                "да".to_string()
            } else {
                "нет".to_string()
            }
        }
        Value::Choice(choice) => field
            .kind
            .options()
            .iter()
            .find(|option| option.value == *choice)
            .map_or_else(|| choice.clone(), |option| option.label.clone()),
        Value::Series(rows) => rows
            .iter()
            .enumerate()
            .map(|(index, row)| {
                let cells = field
                    .kind
                    .columns()
                    .iter()
                    .map(|column| {
                        let value = row.get(&column.id).map_or_else(
                            || "—".to_string(),
                            |value| format_decimal_ru(value, column.decimals as u32),
                        );
                        format!("{} {value}", column.label)
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("{}: {cells}", index + 1)
            })
            .collect::<Vec<_>>()
            .join("; "),
    }
}

fn output_value(output: &Output, value: Option<f64>) -> OutputValue {
    OutputValue {
        id: output.id.clone(),
        label: output.label.clone(),
        value,
        unit: output.unit.clone(),
        precision: output.precision,
    }
}

pub(crate) fn declared_output(
    block: &crate::model::Block,
    id: &str,
    value: Option<f64>,
) -> Result<OutputValue, CalcError> {
    let output = block
        .output(id)
        .ok_or_else(|| CalcError::internal(format!("выход «{id}» не объявлен")))?;
    Ok(output_value(output, value))
}

pub(crate) fn custom_output(
    id: impl Into<String>,
    label: impl Into<String>,
    value: f64,
    unit: impl Into<String>,
    precision: u8,
) -> OutputValue {
    OutputValue {
        id: id.into(),
        label: label.into(),
        value: Some(value),
        unit: unit.into(),
        precision,
    }
}

fn empty_outputs(block: &crate::model::Block) -> Vec<OutputValue> {
    block
        .outputs
        .iter()
        .map(|output| output_value(output, None))
        .collect()
}

fn normative_context_complete(work: &Work, common: &BTreeMap<String, Value>) -> bool {
    let mut required = BTreeSet::new();
    for block in &work.blocks {
        for norm in &block.norms {
            for condition in &norm.when {
                if work.common_field(condition.field()).is_some() {
                    required.insert(condition.field().to_string());
                }
            }
        }
    }
    required.iter().all(|field| {
        let Some(raw) = common.get(field) else {
            return false;
        };
        let Some(definition) = work.common_field(field) else {
            return false;
        };
        validate_value(definition, raw).is_ok()
    })
}

fn key_value(work: &Work, blocks: &[BlockResult]) -> Option<KeyValue> {
    if let Some(value) = key_from(work, blocks, &work.key.block, &work.key.output) {
        return Some(value);
    }
    let (block, output) = work.key.fallback.as_ref()?;
    key_from(work, blocks, block, output)
}

fn key_from(
    work: &Work,
    blocks: &[BlockResult],
    block_id: &str,
    output_id: &str,
) -> Option<KeyValue> {
    let block = work.block(block_id)?;
    let output = block.output(output_id)?;
    let value = blocks
        .iter()
        .find(|result| result.id == block_id)
        .and_then(|result| result.output_value(output_id))?;
    if !value.is_finite() {
        return None;
    }
    Some(KeyValue {
        block: block_id.to_string(),
        output: output_id.to_string(),
        label: output.label.clone(),
        short_label: output.short_label.clone(),
        value,
        unit: output.unit.clone(),
        precision: output.precision,
    })
}

/// Серия с обязательными колонками; отсутствующая колонка — ошибка ввода.
pub(crate) fn required_cells(
    rows: &[SeriesRow],
    columns: &[&str],
) -> Result<Vec<Vec<f64>>, CalcError> {
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let mut values = Vec::with_capacity(columns.len());
        for column in columns {
            let Some(value) = row.get(column) else {
                return Err(CalcError::new(
                    BlockError::MissingInput,
                    format!("в строке серии нет колонки «{column}»"),
                ));
            };
            values.push(value);
        }
        out.push(values);
    }
    Ok(out)
}
