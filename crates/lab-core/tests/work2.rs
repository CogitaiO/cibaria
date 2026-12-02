//! Синтетические проверки работы 2 из LABSPEC §6 и P2.1.

use lab_core::{
    acidity, color, evaluate, norm_passes, work2, BlockStatus, NormRule, NormStatus, SeriesRow,
    Value, WorkInput,
};

const D_MF5: f64 = 1.01968; // линейная интерполяция табл. 6 даёт M_ф = 5,000

fn assert_close(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "получено {actual}, ожидалось {expected} (допуск {tolerance})"
    );
}

fn context(malt_type: &str, class: &str, form: &str) -> WorkInput {
    let mut input = WorkInput::new();
    input
        .set_common("malt_type", Value::Choice(malt_type.to_string()))
        .set_common("malt_class", Value::Choice(class.to_string()))
        .set_common("sample_form", Value::Choice(form.to_string()))
        .set_common("d_wort", Value::Number(D_MF5));
    input
}

fn moisture_row(input: &mut WorkInput, m_empty: f64, m_before: f64, m_after: f64) {
    input.series_row(
        "w2.1",
        "weighings",
        SeriesRow::from_pairs([
            ("m_empty", m_empty),
            ("m_before", m_before),
            ("m_after", m_after),
        ]),
    );
}

fn full_input(malt_type: &str, class: &str, form: &str, method: &str) -> WorkInput {
    let mut input = context(malt_type, class, form);
    moisture_row(&mut input, 20.0, 25.0, 24.5);
    input
        .set_block("w2.2", "method", Value::Choice(method.to_string()))
        .set_block("w2.3", "V", Value::Number(1.0))
        .set_block("w2.4", "V1", Value::Number(1.0))
        .set_block("w2.4", "V2", Value::Number(10.0));
    input
}

#[test]
fn moisture_synthetic() {
    let work = work2();
    let mut input = WorkInput::new();
    moisture_row(&mut input, 20.0, 25.0, 24.5);
    input.set_common("sample_form", Value::Choice("grain".into()));

    let result = evaluate(&work, &input);
    let block = result.block("w2.1").unwrap();
    assert_eq!(block.status, BlockStatus::Warning);
    assert_close(block.output_value("W_mean").unwrap(), 10.0, 1e-12);
    assert_close(block.output_value("spread").unwrap(), 0.0, 1e-12);
    assert!(block
        .issues
        .iter()
        .any(|issue| issue.message.contains("второй параллели")));

    let norm = block
        .norms
        .iter()
        .find(|norm| norm.id == "w2.1.wm.grain")
        .unwrap();
    assert_eq!(norm.status, NormStatus::Fail);
    assert_close(norm.observed.unwrap(), 10.0, 1e-12);

    input.set_common("sample_form", Value::Choice("milled".into()));
    let result = evaluate(&work, &input);
    let norm = result
        .block("w2.1")
        .unwrap()
        .norms
        .iter()
        .find(|norm| norm.id == "w2.1.wm.milled")
        .unwrap();
    assert_eq!(norm.status, NormStatus::Pass);
}

#[test]
fn moisture_two_parallels_are_ok() {
    let work = work2();
    let mut input = WorkInput::new();
    moisture_row(&mut input, 20.0, 25.0, 24.5);
    moisture_row(&mut input, 20.0, 25.0, 24.6);

    let result = evaluate(&work, &input);
    let block = result.block("w2.1").unwrap();
    assert_eq!(block.status, BlockStatus::Ok);
    assert_close(block.output_value("W_mean").unwrap(), 9.0, 1e-12);
    assert_close(block.output_value("spread").unwrap(), 2.0, 1e-12);
    assert!(
        block.norms.is_empty()
            || block
                .norms
                .iter()
                .all(|norm| norm.status == NormStatus::NotApplicable)
    );
}

#[test]
fn extract_cold_synthetic() {
    let work = work2();
    let input = full_input("fermented", "I", "grain", "cold");
    let result = evaluate(&work, &input);
    let block = result.block("w2.2").unwrap();

    assert_eq!(block.status, BlockStatus::Ok);
    assert_close(block.output_value("M_f").unwrap(), 5.0, 1e-12);
    assert_close(block.output_value("M_vsv").unwrap(), 53.1578947368, 1e-9);
    assert_close(block.output_value("M_sv").unwrap(), 59.0643274854, 1e-9);

    let lookup = block
        .steps
        .iter()
        .find(|step| step.kind == lab_core::StepKind::Lookup && step.title.contains("M_ф"))
        .unwrap();
    let span = lookup.lookup.unwrap();
    assert_eq!(span.x0, 1.019);
    assert_eq!(span.y0, 4.830);
    assert_eq!(span.x1, 1.020);
    assert_eq!(span.y1, 5.080);
    assert_close(lookup.value.unwrap(), 5.0, 1e-12);

    assert_close(result.key.as_ref().unwrap().value, 59.0643274854, 1e-9);
    assert_eq!(result.key.as_ref().unwrap().output, "M_sv");
}

#[test]
fn extract_hot_synthetic() {
    let work = work2();
    let input = full_input("unfermented", "I", "grain", "hot");
    let result = evaluate(&work, &input);
    let block = result.block("w2.2").unwrap();

    assert_eq!(block.status, BlockStatus::Ok);
    assert_close(block.output_value("M_vsv").unwrap(), 42.6315789474, 1e-9);
    assert_close(block.output_value("M_sv").unwrap(), 47.3684210526, 1e-9);
}

#[test]
fn extract_hot_barley_synthetic() {
    let work = work2();
    let mut input = full_input("fermented", "I", "grain", "hot_barley");
    input.set_block("w2.2", "d_barley", Value::Number(1.02));

    let result = evaluate(&work, &input);
    let block = result.block("w2.2").unwrap();

    assert_eq!(block.status, BlockStatus::Ok);
    assert_close(block.output_value("M_ext_barley").unwrap(), 5.080, 1e-12);
    assert_close(block.output_value("w_barley").unwrap(), 5.1816, 1e-12);
    assert_close(block.output_value("M_vsv").unwrap(), 63.1784210526, 1e-9);
    assert_close(block.output_value("M_sv").unwrap(), 70.1982456140, 1e-9);

    let lookups: Vec<_> = block
        .steps
        .iter()
        .filter(|step| step.kind == lab_core::StepKind::Lookup)
        .collect();
    assert_eq!(lookups.len(), 2);
    let barley = lookups
        .iter()
        .find(|step| step.title.contains("ячменной"))
        .unwrap();
    assert_eq!(barley.lookup.unwrap().x0, 1.02);
    assert_eq!(barley.lookup.unwrap().x1, 1.02);
}

#[test]
fn acidity_formula_synthetic() {
    let value = acidity(1.0, 50.0, 1.02, 5.0, 10.0).unwrap();
    assert_close(value, 54.4662309368, 1e-9);
}

#[test]
fn color_formula_synthetic() {
    // LABSPEC: C = V₁·M_всв·100·100/[d·M_с·10·V₂·(100−W)].
    // При V₂ = 10 получается 10,893246…; ожидание 1,0893246 из брифа
    // соответствовало бы V₂ = 100. Формула LABSPEC — источник истины.
    let value = color(1.0, 10.0, 50.0, 1.02, 5.0, 10.0).unwrap();
    assert_close(value, 10.8932461874, 1e-9);
    assert_close(value / 10.0, 1.0893246187, 1e-9);
}

#[test]
fn engine_acidity_and_color() {
    let work = work2();
    let input = full_input("fermented", "I", "grain", "cold");
    let result = evaluate(&work, &input);

    let k = result.block_value("w2.3", "K").unwrap();
    assert_close(k, 57.9243757702, 1e-6);

    let c = result.block_value("w2.4", "C").unwrap();
    assert_close(c, 11.5848751540, 1e-6);
}

#[test]
fn color_warns_when_v1_is_large_and_v2_is_ten() {
    let work = work2();
    let mut input = full_input("fermented", "I", "grain", "cold");
    input.set_block("w2.4", "V1", Value::Number(3.5));

    let result = evaluate(&work, &input);
    let block = result.block("w2.4").unwrap();
    assert_eq!(block.status, BlockStatus::Warning);
    assert!(block
        .issues
        .iter()
        .any(|issue| issue.message.contains("V1 > 3,0")));
}

#[test]
fn norm_rounding_boundaries() {
    assert!(norm_passes(NormRule::AtMost(8.0), 8.04, 1));
    assert!(!norm_passes(NormRule::AtMost(8.0), 8.05, 1));

    assert!(norm_passes(NormRule::AtMost(10.0), 10.04, 1));
    assert!(!norm_passes(NormRule::AtMost(10.0), 10.05, 1));

    assert!(!norm_passes(NormRule::AtLeast(84.0), 83.94, 1));
    assert!(norm_passes(NormRule::AtLeast(84.0), 83.95, 1));

    assert!(norm_passes(
        NormRule::Range {
            min: 25.0,
            max: 34.9
        },
        34.94,
        1
    ));
    assert!(!norm_passes(
        NormRule::Range {
            min: 25.0,
            max: 34.9
        },
        34.95,
        1
    ));

    assert!(norm_passes(NormRule::Range { min: 7.0, max: 9.9 }, 9.94, 1));
    assert!(!norm_passes(
        NormRule::Range { min: 7.0, max: 9.9 },
        9.95,
        1
    ));
}

#[test]
fn norm_matrix_applies_only_to_valid_type_and_method() {
    let work = work2();

    let cases = [
        ("fermented", "I", "cold", "w2.2.msv.fermented.cold.i"),
        ("fermented", "II", "cold", "w2.2.msv.fermented.cold.ii"),
        (
            "fermented",
            "I",
            "hot_barley",
            "w2.2.msv.fermented.hot_barley.i",
        ),
        (
            "fermented",
            "II",
            "hot_barley",
            "w2.2.msv.fermented.hot_barley.ii",
        ),
        ("unfermented", "I", "hot", "w2.2.msv.unfermented.hot.i"),
        ("unfermented", "II", "hot", "w2.2.msv.unfermented.hot.ii"),
    ];

    for (malt_type, class, method, id) in cases {
        let mut input = full_input(malt_type, class, "grain", method);
        if method == "hot_barley" {
            input.set_block("w2.2", "d_barley", Value::Number(1.02));
        }
        let result = evaluate(&work, &input);
        let norm = result
            .block("w2.2")
            .unwrap()
            .norms
            .iter()
            .find(|norm| norm.id == id)
            .unwrap();
        assert!(
            matches!(norm.status, NormStatus::Pass | NormStatus::Fail),
            "норма {id} должна применяться, получено {:?}",
            norm.status
        );
    }

    // Импортированный метод вне матрицы: расчёт разрешён, норма NotApplicable.
    let input = full_input("fermented", "I", "grain", "hot");
    let result = evaluate(&work, &input);
    let block = result.block("w2.2").unwrap();
    assert_eq!(block.status, BlockStatus::Ok);
    for norm in block.norms.iter().filter(|norm| norm.output == "M_sv") {
        assert_eq!(norm.status, NormStatus::NotApplicable, "{}", norm.id);
    }
}

#[test]
fn saccharification_is_not_checked_when_empty() {
    let work = work2();
    let input = full_input("unfermented", "I", "grain", "hot");
    let result = evaluate(&work, &input);
    let norm = result
        .block("w2.2")
        .unwrap()
        .norms
        .iter()
        .find(|norm| norm.id == "w2.2.saccharification.i")
        .unwrap();
    assert_eq!(norm.status, NormStatus::NotChecked);
    assert_eq!(norm.observed, None);
}

#[test]
fn saccharification_checks_only_unfermented() {
    let work = work2();

    let mut input = full_input("unfermented", "I", "grain", "hot");
    input.set_block("w2.2", "saccharification_min", Value::Number(20.0));
    let result = evaluate(&work, &input);
    let norm = result
        .block("w2.2")
        .unwrap()
        .norms
        .iter()
        .find(|norm| norm.id == "w2.2.saccharification.i")
        .unwrap();
    assert_eq!(norm.status, NormStatus::Pass);

    input.set_block("w2.2", "saccharification_min", Value::Number(26.0));
    let result = evaluate(&work, &input);
    let norm = result
        .block("w2.2")
        .unwrap()
        .norms
        .iter()
        .find(|norm| norm.id == "w2.2.saccharification.i")
        .unwrap();
    assert_eq!(norm.status, NormStatus::Fail);

    let input = full_input("fermented", "I", "grain", "cold");
    let result = evaluate(&work, &input);
    let norm = result
        .block("w2.2")
        .unwrap()
        .norms
        .iter()
        .find(|norm| norm.id == "w2.2.saccharification.i")
        .unwrap();
    assert_eq!(norm.status, NormStatus::NotApplicable);
}

#[test]
fn default_method_is_cold_for_fermented() {
    let work = work2();
    let mut input = full_input("fermented", "I", "grain", "cold");
    input.blocks.get_mut("w2.2").unwrap().remove("method");

    let result = evaluate(&work, &input);
    let block = result.block("w2.2").unwrap();
    assert_eq!(block.status, BlockStatus::Ok);
    assert_close(block.output_value("M_sv").unwrap(), 59.0643274854, 1e-9);
    let method = block
        .input_echo
        .iter()
        .find(|echo| echo.field == "method")
        .unwrap();
    assert!(method.from_default);
    assert_eq!(method.value.as_choice(), Some("cold"));
}

#[test]
fn saved_method_is_not_switched() {
    let work = work2();
    let input = full_input("fermented", "I", "grain", "hot");
    let result = evaluate(&work, &input);
    let block = result.block("w2.2").unwrap();
    assert_eq!(block.status, BlockStatus::Ok);
    let method = block
        .input_echo
        .iter()
        .find(|echo| echo.field == "method")
        .unwrap();
    assert!(!method.from_default);
    assert_eq!(method.value.as_choice(), Some("hot"));
}

#[test]
fn status_table_when_blocks_are_missing() {
    let work = work2();

    // 2.1 отсутствует → 2.2/2.3/2.4 Blocked.
    let mut input = context("fermented", "I", "grain");
    input
        .set_block("w2.2", "method", Value::Choice("cold".into()))
        .set_block("w2.3", "V", Value::Number(1.0))
        .set_block("w2.4", "V1", Value::Number(1.0))
        .set_block("w2.4", "V2", Value::Number(10.0));
    let result = evaluate(&work, &input);
    assert_eq!(result.block("w2.1").unwrap().status, BlockStatus::Missing);
    for block in ["w2.2", "w2.3", "w2.4"] {
        assert_eq!(
            result.block(block).unwrap().status,
            BlockStatus::Blocked,
            "{block}"
        );
        assert!(result
            .block(block)
            .unwrap()
            .outputs
            .iter()
            .all(|output| output.value.is_none()));
    }

    // 2.2 отсутствует → 2.3/2.4 Blocked.
    let mut input = WorkInput::new();
    moisture_row(&mut input, 20.0, 25.0, 24.5);
    input
        .set_common("sample_form", Value::Choice("grain".into()))
        .set_common("d_wort", Value::Number(D_MF5))
        .set_block("w2.3", "V", Value::Number(1.0))
        .set_block("w2.4", "V1", Value::Number(1.0))
        .set_block("w2.4", "V2", Value::Number(10.0));
    let result = evaluate(&work, &input);
    assert_eq!(result.block("w2.2").unwrap().status, BlockStatus::Missing);
    assert_eq!(result.block("w2.3").unwrap().status, BlockStatus::Blocked);
    assert_eq!(result.block("w2.4").unwrap().status, BlockStatus::Blocked);

    // 2.3 отсутствует → 2.4 может быть Ok.
    let input = full_input("fermented", "I", "grain", "cold");
    let mut input = input;
    input.blocks.get_mut("w2.3").unwrap().remove("V");
    let result = evaluate(&work, &input);
    assert_eq!(result.block("w2.3").unwrap().status, BlockStatus::Missing);
    assert_eq!(result.block("w2.4").unwrap().status, BlockStatus::Ok);

    // 2.4 отсутствует → остальные Ok/Warning.
    let input = full_input("fermented", "I", "grain", "cold");
    let mut input = input;
    input.blocks.get_mut("w2.4").unwrap().remove("V1");
    input.blocks.get_mut("w2.4").unwrap().remove("V2");
    let result = evaluate(&work, &input);
    assert_eq!(result.block("w2.4").unwrap().status, BlockStatus::Missing);
    assert!(matches!(
        result.block("w2.2").unwrap().status,
        BlockStatus::Ok | BlockStatus::Warning
    ));
}

#[test]
fn missing_d_wort_and_hot_barley_dependencies() {
    let work = work2();

    let mut input = WorkInput::new();
    moisture_row(&mut input, 20.0, 25.0, 24.5);
    input
        .set_common("sample_form", Value::Choice("grain".into()))
        .set_block("w2.2", "method", Value::Choice("cold".into()));
    let result = evaluate(&work, &input);
    assert_eq!(result.block("w2.1").unwrap().status, BlockStatus::Warning);
    for block in ["w2.2", "w2.3", "w2.4"] {
        assert_eq!(result.block(block).unwrap().status, BlockStatus::Missing);
    }

    let mut input = context("fermented", "I", "grain");
    moisture_row(&mut input, 20.0, 25.0, 24.5);
    input
        .set_block("w2.2", "method", Value::Choice("hot_barley".into()))
        .set_block("w2.3", "V", Value::Number(1.0))
        .set_block("w2.4", "V1", Value::Number(1.0))
        .set_block("w2.4", "V2", Value::Number(10.0));
    let result = evaluate(&work, &input);
    assert_eq!(result.block("w2.2").unwrap().status, BlockStatus::Missing);
    assert_eq!(result.block("w2.3").unwrap().status, BlockStatus::Blocked);
    assert_eq!(result.block("w2.4").unwrap().status, BlockStatus::Blocked);
}

#[test]
fn complete_requires_all_blocks_and_normative_context() {
    let work = work2();

    let input = full_input("fermented", "I", "grain", "cold");
    let result = evaluate(&work, &input);
    assert!(result.complete);
    assert!(result.norms().any(|norm| norm.status == NormStatus::Fail));

    let input = full_input("fermented", "I", "grain", "cold");
    let mut input = input;
    input.blocks.get_mut("w2.2").unwrap().remove("method");
    // Без malt_type метод не получает значение по умолчанию.
    input.common.remove("malt_type");
    let result = evaluate(&work, &input);
    assert!(!result.complete);
}

#[test]
fn key_falls_back_to_moisture() {
    let work = work2();
    let mut input = WorkInput::new();
    moisture_row(&mut input, 20.0, 25.0, 24.5);
    let result = evaluate(&work, &input);
    let key = result.key.as_ref().unwrap();
    assert_eq!(key.block, "w2.1");
    assert_eq!(key.output, "W_mean");
    assert_close(key.value, 10.0, 1e-12);
}

#[test]
fn method_options_follow_malt_type_metadata() {
    use std::collections::BTreeMap;

    let work = work2();
    let method = work.block("w2.2").unwrap().field("method").unwrap();
    let options = method.kind.options();

    let empty = BTreeMap::new();
    assert!(!options
        .iter()
        .any(|option| lab_core::choice_available(option, &empty)));

    let mut fermented = BTreeMap::new();
    fermented.insert("malt_type".to_string(), Value::Choice("fermented".into()));
    let available: Vec<_> = options
        .iter()
        .filter(|option| lab_core::choice_available(option, &fermented))
        .map(|option| option.value.as_str())
        .collect();
    assert_eq!(available, ["cold", "hot_barley"]);

    let mut unfermented = BTreeMap::new();
    unfermented.insert("malt_type".to_string(), Value::Choice("unfermented".into()));
    let available: Vec<_> = options
        .iter()
        .filter(|option| lab_core::choice_available(option, &unfermented))
        .map(|option| option.value.as_str())
        .collect();
    assert_eq!(available, ["hot"]);

    let hot = options.iter().find(|option| option.value == "hot").unwrap();
    assert!(!lab_core::choice_available(hot, &fermented));

    let default = lab_core::field_default(method, &fermented).unwrap();
    assert_eq!(default.as_choice(), Some("cold"));
}
