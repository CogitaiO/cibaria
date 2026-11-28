//! Тесты расчёта — сверка с методикой Работы 16 (см. SPEC.md, «Золотой тест»).

use amino_core::{calculate, model::CalcError, presets::presets, report, AminoAcid, CalcResult, Input, ALL_AC};

fn pea() -> Input {
    presets().into_iter().find(|p| p.name == "Горох").unwrap().input
}

fn approx(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn golden_pea_result() {
    // Табл. 38: m_b = 20.5, контроль по учебному примеру.
    let r = calculate(&pea()).expect("ввод гороха корректен");

    // Лимитирующая — метионин + цистин, AC_min = 63.4 %.
    assert_eq!(r.limiting, AminoAcid::MethionineCystine);
    assert!(approx(r.ac_min, 63.4, 0.25), "ac_min = {}", r.ac_min);

    // КРАС = 50.9 %, БЦ = 49.1 % — точный расчёт в f64.
    assert!(approx(r.kras, 50.9, 0.1), "kras = {}", r.kras);
    assert!(approx(r.bc, 49.1, 0.1), "bc = {}", r.bc);
}

#[test]
fn golden_pea_table() {
    // Сверка каждого значения табл. 38: A_ki ±0.1, AC ±0.25 (учебник
    // округляет промежуточные значения, см. SPEC.md «Округление»).
    let r = calculate(&pea()).unwrap();
    let expect: [(AminoAcid, f64, f64, f64); 8] = [
        (AminoAcid::Valine, 1010.0, 49.3, 98.6),
        (AminoAcid::Isoleucine, 1090.0, 53.2, 133.0),
        (AminoAcid::Leucine, 1650.0, 80.5, 115.0),
        (AminoAcid::Lysine, 1550.0, 75.6, 137.5),
        (AminoAcid::MethionineCystine, 455.0, 22.2, 63.4),
        (AminoAcid::Threonine, 840.0, 40.9, 102.3),
        (AminoAcid::Tryptophan, 260.0, 12.7, 127.0),
        (AminoAcid::PhenylalanineTyrosine, 1700.0, 82.9, 138.2),
    ];
    for (acid, a_ni, a_ki, ac) in expect {
        let e = r.entries.iter().find(|e| e.acid == acid).unwrap();
        assert_eq!(e.a_ni, a_ni, "{acid}: A_ni");
        assert!(approx(e.a_ki, a_ki, 0.1), "{acid}: A_ki {} ≠ {a_ki}", e.a_ki);
        assert!(approx(e.ac, ac, 0.25), "{acid}: AC {} ≠ {ac}", e.ac);
        assert_eq!(e.limiting, acid == AminoAcid::MethionineCystine, "{acid}: лимитирующая");
    }
}

#[test]
fn ideal_protein_is_fao_who() {
    // Таблица идеального белка ФАО/ВОЗ из методички.
    let ideal: [(AminoAcid, f64); 8] = [
        (AminoAcid::Valine, 50.0),
        (AminoAcid::Isoleucine, 40.0),
        (AminoAcid::Leucine, 70.0),
        (AminoAcid::Lysine, 55.0),
        (AminoAcid::MethionineCystine, 35.0),
        (AminoAcid::Threonine, 40.0),
        (AminoAcid::Tryptophan, 10.0),
        (AminoAcid::PhenylalanineTyrosine, 60.0),
    ];
    for (acid, v) in ideal {
        assert_eq!(acid.ideal_mg_per_g(), v, "{acid}");
    }
}

#[test]
fn perfect_match_gives_zero_kras_full_bc() {
    // Белок, повторяющий идеальный состав при m_b = 1: все AC = 100,
    // AC_min = 100, КРАС = 0, БЦ = 100.
    let input = Input {
        name: "Эталон".into(),
        protein_per_100g: 1.0,
        amounts_mg_per_100g: ALL_AC.map(|a| a.ideal_mg_per_g()),
    };
    let r = calculate(&input).unwrap();
    assert!(approx(r.kras, 0.0, 1e-9));
    assert!(approx(r.bc, 100.0, 1e-9));
    assert_eq!(r.verdict(), "высокоценный белок, близкий к идеальному");
}

#[test]
fn limiting_tie_takes_first_in_table_order() {
    // Две кислоты с одинаковым минимальным скором: лимитирующей считается
    // первая по табл. 38 (валин идёт раньше изолейцина).
    let mut input = Input::blank();
    input.protein_per_100g = 1.0;
    input.amounts_mg_per_100g = [25.0, 20.0, 35.0, 27.5, 17.5, 20.0, 5.0, 30.0];
    let r = calculate(&input).unwrap();
    assert_eq!(r.limiting, AminoAcid::Valine); // AC = 50
    assert!(approx(r.ac_min, 50.0, 1e-9));
}

#[test]
fn validation_errors() {
    // m_b = 0 и отрицательные количества — ошибка ввода.
    let zero = Input::blank();
    assert_eq!(
        calculate(&zero).unwrap_err(),
        CalcError::ProteinMustBePositive
    );

    let mut neg = pea();
    neg.amounts_mg_per_100g[3] = -1.0;
    assert_eq!(
        calculate(&neg).unwrap_err(),
        CalcError::NegativeAmount(AminoAcid::Lysine)
    );
}

#[test]
fn verdict_thresholds() {
    // Классификация по БЦ (шкала — SPEC.md). Поле bc публично, поэтому
    // берём результат на горохе и подменяем БЦ для проверки границ.
    let verdict_at = |bc: f64| {
        let mut fake: CalcResult = calculate(&pea()).unwrap();
        fake.kras = 100.0 - bc;
        fake.bc = bc;
        fake.verdict()
    };
    assert_eq!(verdict_at(80.0), "высокоценный белок, близкий к идеальному");
    assert_eq!(verdict_at(79.9), "хорошая биологическая ценность");
    assert_eq!(verdict_at(60.0), "хорошая биологическая ценность");
    assert_eq!(
        verdict_at(59.9),
        "средняя биологическая ценность, характерна для растительного сырья"
    );
    assert_eq!(verdict_at(39.9), "низкая биологическая ценность");
}

#[test]
fn out_of_range_bc_is_not_shown_as_negative() {
    // Лишний ноль в валине: КРАС > 100 %, БЦ по формуле (11) отрицательна.
    let mut input = pea();
    input.amounts_mg_per_100g[0] = 10_100.0;
    let r = calculate(&input).expect("формально число корректно");

    assert!(r.bc < 0.0, "bc = {}", r.bc);
    assert!(r.bc_out_of_range());
    assert!(r.verdict().contains("вне области методики"));

    let text = report::format_report(&r);
    assert!(text.contains("вне области методики"));
    assert!(
        !text.contains("-61.8"),
        "отрицательная БЦ не должна попадать в отчёт: {text}"
    );
}

#[test]
fn report_contains_key_results() {
    let r = calculate(&pea()).unwrap();
    let text = report::format_report(&r);
    assert!(text.contains("Горох"));
    assert!(text.contains("КРАС"));
    assert!(text.contains("50.9"));
    assert!(text.contains("49.1"));
    assert!(text.contains("Метионин+цистин"));
    assert!(text.contains("лимитирующая"));
}
