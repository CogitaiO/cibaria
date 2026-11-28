//! Текстовый отчёт BreadCalc. Порт `gui/report.go::plainReport` — без
//! оформления, пригоден для файла, буфера обмена и печати.

use crate::expr::format_number;
use crate::model::{CalcResult, Inputs, Model};
use crate::recipe::Ingredient;

fn with_unit(value: String, unit: &str) -> String {
    if unit.is_empty() {
        value
    } else {
        format!("{value} {unit}")
    }
}

/// Подробный пошаговый отчёт (все формулы с подстановкой чисел и итогами).
pub fn plain_report(
    name: &str,
    items: &[Ingredient],
    model: &Model,
    inputs: &Inputs,
    result: &CalcResult,
) -> String {
    let rule = "─".repeat(72);
    let mut b = String::new();
    b.push_str(&format!(
        "ПОДРОБНЫЙ ПОШАГОВЫЙ РАСЧЁТ\n{rule}\n\nИзделие: {name}\n\nРецептура\n"
    ));
    for (i, ing) in items.iter().enumerate() {
        b.push_str(&format!(
            "  {:2}. {} — {:.2} кг, {:.2} %\n",
            i + 1,
            ing.name,
            ing.mass,
            ing.moisture
        ));
    }
    b.push_str(&format!(
        "      Σ масса m_c = {},  Σ(масса·влажность) = {}\n\nПараметры расчёта\n",
        format_number(inputs.mc),
        format_number(inputs.sum_mw)
    ));
    for p in &model.params {
        let v = inputs.params.get(&p.id).copied().unwrap_or(p.value);
        b.push_str(&format!(
            "  {}: {}\n",
            p.title,
            with_unit(format_number(v), &p.unit)
        ));
    }
    for g in model.groups() {
        let state = if inputs.groups.get(&g).copied().unwrap_or(false) {
            "да"
        } else {
            "нет"
        };
        b.push_str(&format!("  {:<40} {}\n", format!("Считать: {g}"), state));
    }
    b.push_str(&format!("\n{rule}\n\n"));

    for s in &result.steps {
        let head = if s.formula.reference.is_empty() {
            "Формула".to_string()
        } else {
            format!("Формула {}", s.formula.reference)
        };
        b.push_str(&format!(
            "{head}: {}\n   {} = {}\n   = {}\n   → {} = {}\n\n",
            s.formula.title,
            s.formula.id,
            s.formula.expr,
            s.expanded,
            s.formula.id,
            with_unit(format_number(s.value), &s.formula.unit)
        ));
    }
    b.push_str(&rule);
    b.push('\n');
    for s in &result.steps {
        if s.formula.is_final {
            b.push_str(&format!(
                "\n{}\n{} = {}\n",
                s.formula.title.to_uppercase(),
                s.formula.id,
                with_unit(format!("{:.2}", s.value), &s.formula.unit)
            ));
        }
    }
    b
}

/// HTML-версия отчёта: открывается в браузере, печатается или сохраняется в PDF.
pub fn printable_html(report: &str) -> String {
    let mut escaped = String::with_capacity(report.len());
    for c in report.chars() {
        match c {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            other => escaped.push(other),
        }
    }
    format!(
        "<!doctype html>\n<html lang=\"ru\"><head><meta charset=\"utf-8\">\
         <title>Расчёт BreadCalc</title><style>body{{font-family:sans-serif;margin:2em}}\
         pre{{white-space:pre-wrap;overflow-wrap:anywhere;font-size:11pt}}\
         @media print{{body{{margin:0}}}}</style></head><body><pre>{escaped}</pre></body></html>\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{recipe::aggregates, store};

    fn run(preset_idx: usize) -> String {
        let model = store::default_model();
        let preset = &crate::recipe::presets()[preset_idx];
        let (mc, sum_mw) = aggregates(&preset.recipe);
        let inputs = Inputs {
            mc,
            sum_mw,
            cnt: preset.recipe.len(),
            params: preset.overrides.clone(),
            groups: preset.groups.clone(),
        };
        let res = model.calculate(&inputs).unwrap();
        plain_report(preset.name, &preset.recipe, &model, &inputs, &res)
    }

    #[test]
    fn report_mentions_key_numbers() {
        let text = run(0);
        assert!(text.contains("ПОДРОБНЫЙ ПОШАГОВЫЙ РАСЧЁТ"));
        assert!(text.contains("Изделие: Хлеб «Злаковик новый»"));
        assert!(text.contains("Σ масса m_c = 119"));
        assert!(text.contains("Формула (5)"));
        assert!(text.contains("ИТОГОВЫЙ ВЫХОД ИЗДЕЛИЯ"));
        // итог контрольного примера — 168.14 кг (см. ui_test.go/gui_test.go)
        assert!(text.contains("168.14 кг"), "{text}");
        assert!(text.contains("Считать: Сухарики"));
    }

    #[test]
    fn html_escapes_report() {
        let html = printable_html("<тег> & \"кавычки\"");
        assert!(html.contains("&lt;тег&gt; &amp; &quot;кавычки&quot;"));
    }
}
