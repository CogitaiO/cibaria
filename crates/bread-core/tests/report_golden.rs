//! Сверка отчётов с эталонными файлами Cibaria.
//!
//! Эталоны в `golden/` сгенерированы на пяти примерах рецептур.

use bread_core::{aggregates, default_model, plain_report, presets, Inputs};

fn rust_report(idx: usize) -> String {
    let model = default_model();
    let preset = &presets()[idx];
    let (mc, sum_mw) = aggregates(&preset.recipe);
    let inputs = Inputs {
        mc,
        sum_mw,
        cnt: preset.recipe.len(),
        params: preset.overrides.clone(),
        groups: preset.groups.clone(),
    };
    let res = model.calculate(&inputs).expect("пресет считается без ошибок");
    plain_report(preset.name, &preset.recipe, &model, &inputs, &res)
}

#[test]
fn reports_match_goldens() {
    let goldens = [
        include_str!("golden/report_0.txt"),
        include_str!("golden/report_1.txt"),
        include_str!("golden/report_2.txt"),
        include_str!("golden/report_3.txt"),
        include_str!("golden/report_4.txt"),
    ];
    for (i, golden) in goldens.iter().enumerate() {
        let got = rust_report(i);
        assert_eq!(
            &got, golden,
            "отчёт {i} расходится с эталоном"

        );
    }
}
