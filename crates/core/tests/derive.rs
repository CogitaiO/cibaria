//! Тесты разбора результата на промежуточные формулы КРАС/БЦ.

use amino_core::{calculate, derivation, presets, report, AminoAcid, Input, ALL_AC};

fn pea() -> Input {
    presets()
        .into_iter()
        .find(|preset| preset.name == "Горох")
        .unwrap()
        .input
}

fn approx(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn derivation_peas_golden() {
    // Табл. 38 SPEC.md: подстановки по гороху и точный итог.
    let result = calculate(&pea()).expect("ввод гороха корректен");
    let d = derivation(&result);

    let valine = d.rows[0];
    assert_eq!(valine.acid, AminoAcid::Valine);
    assert!(approx(valine.a_ni, 1010.0, 1e-9));
    assert!(approx(valine.protein, 20.5, 1e-9));
    assert!(approx(valine.a_ki, 49.2683, 1e-4), "A_ki = {}", valine.a_ki);
    assert!(approx(valine.ac, 98.5366, 1e-4), "AC = {}", valine.ac);
    assert!(
        approx(valine.deviation, 35.1220, 1e-4),
        "отклонение = {}",
        valine.deviation
    );
    assert_eq!(valine.ideal, 50.0);

    assert_eq!(d.rows[4].acid, AminoAcid::MethionineCystine);
    assert!(d.rows[4].limiting, "лимитирующая — метионин+цистин");
    assert!(!valine.limiting);

    assert_eq!(d.limiting, AminoAcid::MethionineCystine);
    assert!(approx(d.ac_min, 63.4146, 1e-4), "AC_min = {}", d.ac_min);
    assert!(
        approx(d.deviation_sum, 407.4955, 1e-4),
        "сумма = {}",
        d.deviation_sum
    );
    assert!(approx(d.kras, 50.9369, 1e-4), "КРАС = {}", d.kras);
    assert!(approx(d.bc, 49.0631, 1e-4), "БЦ = {}", d.bc);
    assert!(!d.out_of_range);
}

#[test]
fn derivation_tie_keeps_first_acid() {
    // Все скоры равны 50 %: при равенстве лимитирующая — первая по ALL_AC.
    let input = Input {
        name: "Ничья".into(),
        protein_per_100g: 1.0,
        amounts_mg_per_100g: [25.0, 20.0, 35.0, 27.5, 17.5, 20.0, 5.0, 30.0],
    };
    let d = derivation(&calculate(&input).unwrap());
    assert_eq!(d.limiting, AminoAcid::Valine);
    assert!(d.rows[0].limiting);
    assert!(!d.rows[1].limiting);
    assert!(approx(d.ac_min, 50.0, 1e-9));
    assert!(approx(d.deviation_sum, 0.0, 1e-9));
    assert!(approx(d.kras, 0.0, 1e-9));
    assert!(approx(d.bc, 100.0, 1e-9));
    let acids: Vec<AminoAcid> = d.rows.iter().map(|row| row.acid).collect();
    assert_eq!(acids, ALL_AC.to_vec());
}

#[test]
fn derivation_out_of_range() {
    // Лишний ноль в валине: КРАС > 100 %, БЦ отрицательна.
    let mut input = pea();
    input.amounts_mg_per_100g[0] = 10_100.0;
    let result = calculate(&input).expect("формально число корректно");
    let d = derivation(&result);

    assert!(d.out_of_range);
    assert!(d.bc < 0.0, "БЦ = {}", d.bc);
    assert!(d.kras > 100.0);
}

#[test]
fn derivation_matches_calc_result() {
    let result = calculate(&pea()).unwrap();
    let d = derivation(&result);

    assert!(approx(d.kras, result.kras, 1e-9));
    assert!(approx(d.bc, result.bc, 1e-9));
    assert!(approx(d.ac_min, result.ac_min, 1e-9));
    assert_eq!(d.limiting, result.limiting);
    assert_eq!(d.out_of_range, result.bc_out_of_range());
    for (row, entry) in d.rows.iter().zip(&result.entries) {
        assert_eq!(row.acid, entry.acid);
        assert_eq!(row.a_ki, entry.a_ki);
        assert_eq!(row.ac, entry.ac);
        assert_eq!(row.limiting, entry.limiting);
    }
}

#[test]
fn report_contains_derivation() {
    let result = calculate(&pea()).unwrap();
    let text = report::format_report(&result);

    assert!(text.contains("Как считается"));
    assert!(text.contains("A_ki"));
    assert!(text.contains("AC_i"));
    assert!(text.contains("1010 / 20.5 = 49.3"));
    assert!(text.contains("49.3 / 50 = 98.5"));
    assert!(text.contains("407.5"));
    assert!(text.contains("50.9"));
    assert!(text.contains("49.1"));
    assert!(text.contains("63.4"));
}
