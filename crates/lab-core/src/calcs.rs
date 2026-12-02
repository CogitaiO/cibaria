//! Вычислители блоков работы 2.

use std::collections::BTreeMap;

use formula_core::{format_decimal_ru, mean, spread};

use crate::engine::{custom_output, declared_output, required_cells, CalcOutcome};
use crate::model::Block;
use crate::result::{BlockError, CalcError, Step};
use crate::value::{SeriesRow, Value};
use crate::work2::{self, FormulaError};

fn number(values: &BTreeMap<String, Value>, id: &str) -> Result<f64, CalcError> {
    values
        .get(id)
        .and_then(Value::as_number)
        .ok_or_else(|| CalcError::new(BlockError::MissingInput, format!("нет значения «{id}»")))
}

fn choice<'a>(values: &'a BTreeMap<String, Value>, id: &str) -> Result<&'a str, CalcError> {
    values
        .get(id)
        .and_then(Value::as_choice)
        .ok_or_else(|| CalcError::new(BlockError::MissingInput, format!("нет выбора «{id}»")))
}

fn series<'a>(values: &'a BTreeMap<String, Value>, id: &str) -> Result<&'a [SeriesRow], CalcError> {
    values
        .get(id)
        .and_then(Value::as_series)
        .ok_or_else(|| CalcError::new(BlockError::MissingInput, format!("нет серии «{id}»")))
}

fn formula_error(error: FormulaError) -> CalcError {
    CalcError::invalid(error.to_string())
}

fn table_error(d: f64) -> CalcError {
    CalcError::table(format!(
        "плотность {d} вне домена табл. 6 ({:.5}…{:.5})",
        work2::TABLE6_MIN_D,
        work2::TABLE6_MAX_D
    ))
}

fn f3(value: f64) -> String {
    format_decimal_ru(value, 3)
}

fn f5(value: f64) -> String {
    format_decimal_ru(value, 5)
}

/// Блок 2.1: влага по 1–2 параллелям.
pub fn moisture(block: &Block, values: &BTreeMap<String, Value>) -> Result<CalcOutcome, CalcError> {
    let rows = series(values, "weighings")?;
    if rows.is_empty() {
        return Err(CalcError::new(
            BlockError::MissingInput,
            "нет ни одной строки взвешивания",
        ));
    }
    let cells = required_cells(rows, &["m_empty", "m_before", "m_after"])?;
    let mut moistures = Vec::with_capacity(cells.len());
    let mut steps = Vec::new();

    for (index, row) in cells.iter().enumerate() {
        let m_empty = row[0];
        let m_before = row[1];
        let m_after = row[2];
        if m_before <= m_empty {
            return Err(CalcError::invalid(format!(
                "параллель {}: масса до сушки должна быть больше пустой бюксы",
                index + 1
            ))
            .field("weighings"));
        }
        if m_after < m_empty {
            return Err(CalcError::invalid(format!(
                "параллель {}: масса после сушки меньше пустой бюксы",
                index + 1
            ))
            .field("weighings"));
        }
        if m_before <= m_after {
            return Err(CalcError::invalid(format!(
                "параллель {}: масса после сушки должна быть меньше массы до сушки",
                index + 1
            ))
            .field("weighings"));
        }
        let sample = m_before - m_empty;
        if !(4.0..=5.0).contains(&sample) {
            return Err(CalcError::invalid(format!(
                "параллель {}: навеска {:.3} г вне 4,0–5,0 г",
                index + 1,
                sample
            ))
            .field("weighings"));
        }
        let w = work2::moisture(m_empty, m_before, m_after).map_err(formula_error)?;
        moistures.push(w);
        steps.push(Step::formula(
            format!("Влага, параллель {}", index + 1),
            "W = (m − m₂)/(m − m₁) · 100",
            format!(
                "({} − {}) / ({} − {}) · 100",
                f3(m_before),
                f3(m_after),
                f3(m_before),
                f3(m_empty)
            ),
            w,
            "%",
            2,
        ));
    }

    let w_mean = mean(&moistures)
        .ok_or_else(|| CalcError::invalid("не удалось вычислить среднюю влажность"))?;
    let spread = spread(&moistures)
        .ok_or_else(|| CalcError::invalid("не удалось вычислить расхождение параллелей"))?;
    let mut warnings = Vec::new();
    if moistures.len() == 1 {
        warnings.push("нет второй параллели: влажность рассчитана по одной строке".to_string());
    }

    steps.push(Step::note(
        "Средняя влажность",
        "W_mean = mean(W_i)",
        format!(
            "mean({}) = {}",
            moistures
                .iter()
                .map(|value| f3(*value))
                .collect::<Vec<_>>()
                .join(", "),
            format_decimal_ru(w_mean, 1)
        ),
        Some(w_mean),
        "%",
        1,
    ));
    steps.push(Step::note(
        "Расхождение параллелей",
        "spread = max(W_i) − min(W_i)",
        format!("spread = {}", format_decimal_ru(spread, 2)),
        Some(spread),
        "п.п.",
        2,
    ));

    let mut outputs = vec![
        declared_output(block, "W_mean", Some(w_mean))?,
        declared_output(block, "spread", Some(spread))?,
    ];
    for (index, value) in moistures.iter().enumerate() {
        outputs.push(custom_output(
            format!("W_{}", index + 1),
            format!("Влага, параллель {}", index + 1),
            *value,
            "%",
            2,
        ));
    }

    Ok(CalcOutcome {
        outputs,
        steps,
        warnings,
    })
}

/// Блок 2.2: экстракт.
pub fn extract(block: &Block, values: &BTreeMap<String, Value>) -> Result<CalcOutcome, CalcError> {
    let method = choice(values, "method")?;
    let w = number(values, "W")?;
    let d_wort = number(values, "d_wort")?;
    let (m_f, span) = work2::table6()
        .lookup_span(d_wort)
        .map_err(|_| table_error(d_wort).field("d_wort"))?;

    let mut steps = vec![Step::note(
        "Метод экстрагирования",
        "",
        method_label(method).to_string(),
        None,
        "",
        0,
    )];
    steps.push(Step::lookup(
        "Экстракт фильтрата M_ф",
        "M_ф = табл. 6(d)",
        format!("d = {} → M_ф = {}", f5(d_wort), f3(m_f)),
        m_f,
        "%",
        3,
        span,
    ));

    let mut outputs = vec![declared_output(block, "M_f", Some(m_f))?];
    let m_vsv = match method {
        "cold" => {
            let value = work2::extract_cold(m_f, w).map_err(formula_error)?;
            steps.push(Step::formula(
                "Экстракт водорастворимых веществ",
                "M_всв = M_ф·(W + 1000)/(100 − M_ф)",
                format!(
                    "{} · ({} + 1000) / (100 − {})",
                    f3(m_f),
                    format_decimal_ru(w, 1),
                    f3(m_f)
                ),
                value,
                "%",
                2,
            ));
            value
        }
        "hot" => {
            let value = work2::extract_hot(m_f, w).map_err(formula_error)?;
            steps.push(Step::formula(
                "Экстракт водорастворимых веществ",
                "M_всв = M_ф·(W + 800)/(100 − M_ф)",
                format!(
                    "{} · ({} + 800) / (100 − {})",
                    f3(m_f),
                    format_decimal_ru(w, 1),
                    f3(m_f)
                ),
                value,
                "%",
                2,
            ));
            value
        }
        "hot_barley" => {
            let d_barley = number(values, "d_barley")?;
            let (m_ext, barley_span) = work2::table6()
                .lookup_span(d_barley)
                .map_err(|_| table_error(d_barley).field("d_barley"))?;
            steps.push(Step::lookup(
                "Экстракт ячменной вытяжки",
                "M_ext = табл. 6(d_barley)",
                format!("d = {} → M_ext = {}", f5(d_barley), f3(m_ext)),
                m_ext,
                "%",
                3,
                barley_span,
            ));
            let w_barley = work2::barley_weight(d_barley, m_ext).map_err(formula_error)?;
            outputs.push(declared_output(block, "M_ext_barley", Some(m_ext))?);
            outputs.push(declared_output(block, "w_barley", Some(w_barley))?);
            steps.push(Step::formula(
                "Масса ячменной вытяжки",
                "w = d_barley · M_ext_barley",
                format!("w = {} · {} = {}", f5(d_barley), f3(m_ext), f3(w_barley)),
                w_barley,
                "",
                4,
            ));
            let value =
                work2::extract_hot_barley(m_f, w, d_barley, m_ext).map_err(formula_error)?;
            steps.push(Step::formula(
                "Экстракт водорастворимых веществ",
                "M_всв = [M_ф·(1699,55 + W) − 500·w + 45]/(100 − M_ф)",
                format!(
                    "[{} · (1699,55 + {}) − 500 · {} + 45] / (100 − {})",
                    f3(m_f),
                    format_decimal_ru(w, 1),
                    f3(w_barley),
                    f3(m_f)
                ),
                value,
                "%",
                2,
            ));
            value
        }
        other => {
            return Err(
                CalcError::invalid(format!("неизвестный метод экстрагирования «{other}»"))
                    .field("method"),
            );
        }
    };

    let m_sv = work2::dry_matter(m_vsv, w).map_err(formula_error)?;
    steps.push(Step::formula(
        "Экстракт в сухом веществе",
        "M_св = M_всв·100/(100 − W)",
        format!(
            "{} · 100 / (100 − {})",
            format_decimal_ru(m_vsv, 2),
            format_decimal_ru(w, 1)
        ),
        m_sv,
        "%",
        2,
    ));
    outputs.push(declared_output(block, "M_vsv", Some(m_vsv))?);
    outputs.push(declared_output(block, "M_sv", Some(m_sv))?);

    let saccharification = values
        .get("saccharification_min")
        .and_then(Value::as_number);
    outputs.push(declared_output(
        block,
        "saccharification_min",
        saccharification,
    )?);

    Ok(CalcOutcome {
        outputs,
        steps,
        warnings: Vec::new(),
    })
}

/// Блок 2.3: кислотность.
pub fn acidity(block: &Block, values: &BTreeMap<String, Value>) -> Result<CalcOutcome, CalcError> {
    let v = number(values, "V")?;
    let m_vsv = number(values, "M_vsv")?;
    let d = number(values, "d_wort")?;
    let m_s = number(values, "M_s")?;
    let w = number(values, "W")?;
    let k = work2::acidity(v, m_vsv, d, m_s, w).map_err(formula_error)?;
    let step = Step::formula(
        "Кислотность",
        "K = 50·V·M_всв·100 / [d·M_с·10·(100 − W)]",
        format!(
            "50 · {} · {} · 100 / [{} · {} · 10 · (100 − {})]",
            format_decimal_ru(v, 2),
            format_decimal_ru(m_vsv, 2),
            f5(d),
            f3(m_s),
            format_decimal_ru(w, 1)
        ),
        k,
        "к. ед.",
        1,
    );
    Ok(CalcOutcome {
        outputs: vec![declared_output(block, "K", Some(k))?],
        steps: vec![step],
        warnings: Vec::new(),
    })
}

/// Блок 2.4: цвет.
pub fn color(block: &Block, values: &BTreeMap<String, Value>) -> Result<CalcOutcome, CalcError> {
    let v1 = number(values, "V1")?;
    let v2 = number(values, "V2")?;
    let m_vsv = number(values, "M_vsv")?;
    let d = number(values, "d_wort")?;
    let m_s = number(values, "M_s")?;
    let w = number(values, "W")?;
    let c = work2::color(v1, v2, m_vsv, d, m_s, w).map_err(formula_error)?;
    let step = Step::formula(
        "Цвет",
        "C = V₁·M_всв·100·100 / [d·M_с·10·V₂·(100 − W)]",
        format!(
            "{} · {} · 100 · 100 / [{} · {} · 10 · {} · (100 − {})]",
            format_decimal_ru(v1, 2),
            format_decimal_ru(m_vsv, 2),
            f5(d),
            f3(m_s),
            format_decimal_ru(v2, 2),
            format_decimal_ru(w, 1)
        ),
        c,
        "ц. ед.",
        1,
    );
    let mut warnings = Vec::new();
    if v1 > 3.0 && v2 >= 10.0 {
        warnings.push("по методике при V1 > 3,0 объём сусла меньше 10,0 см³".to_string());
    }
    Ok(CalcOutcome {
        outputs: vec![declared_output(block, "C", Some(c))?],
        steps: vec![step],
        warnings,
    })
}

fn method_label(method: &str) -> &'static str {
    match method {
        "cold" => "холодное экстрагирование",
        "hot" => "горячее экстрагирование",
        "hot_barley" => "горячее экстрагирование с ячменной вытяжкой",
        _ => "неизвестный метод",
    }
}
