//! Текстовый отчёт по результатам расчёта: простой plain text, пригодный
//! для файла, буфера обмена и печати.

use crate::derive::derivation;
use crate::model::CalcResult;

/// Формирует текстовый отчёт (все числа с одним знаком после запятой).
pub fn format_report(r: &CalcResult) -> String {
    use std::fmt::Write as _;

    let d = derivation(r);

    let mut s = String::new();
    let _ = writeln!(s, "Расчёт КРАС и БЦ белка сырья");
    let _ = writeln!(s, "==========================================");
    let _ = writeln!(s);
    let _ = writeln!(s, "Сырьё: {}", r.input.name);
    let _ = writeln!(
        s,
        "Содержание белка m_b: {:.1} г/100 г продукта",
        r.input.protein_per_100g
    );
    let _ = writeln!(s);

    let _ = writeln!(
        s,
        "{:<24} {:>14} {:>14} {:>13}",
        "Аминокислота", "A_ni, мг/100 г", "A_ki, мг/г", "AC, %"
    );
    let _ = writeln!(s, "{}", "-".repeat(68));
    for e in &r.entries {
        let mark = if e.limiting { "*" } else { "" };
        let _ = writeln!(
            s,
            "{:<24} {:>14.0} {:>14.1} {:>12.1}{mark}",
            e.acid.name_ru(),
            e.a_ni,
            e.a_ki,
            e.ac
        );
    }
    let _ = writeln!(s);
    let _ = writeln!(s, "* лимитирующая аминокислота");
    let _ = writeln!(
        s,
        "Лимитирующая аминокислота: {} (AC_min = {:.1} %)",
        r.limiting.name_ru(),
        r.ac_min
    );
    let _ = writeln!(s);
    let _ = writeln!(s, "КРАС = Σ(AC_i − AC_min) / n = {:.1} %", r.kras);
    if r.bc_out_of_range() {
        let _ = writeln!(s, "БЦ   = 100 − КРАС          = нет (вне области расчёта)");
        let _ = writeln!(
            s,
            "Проверьте исходные данные: КРАС выше 100 %, БЦ отрицательна."
        );
    } else {
        let _ = writeln!(s, "БЦ   = 100 − КРАС          = {:.1} %", r.bc);
    }
    let _ = writeln!(s);

    let _ = writeln!(s, "Как считается");
    let _ = writeln!(s, "--------------");
    let _ = writeln!(s, "A_ki = A_ni / m_b, мг/г");
    for row in &d.rows {
        let _ = writeln!(
            s,
            "  {:<24} {:.0} / {:.1} = {:.1}",
            row.acid.name_ru(),
            row.a_ni,
            row.protein,
            row.a_ki
        );
    }
    let _ = writeln!(s);
    let _ = writeln!(s, "AC_i = A_ki / A_ks_i * 100, %");
    for row in &d.rows {
        let _ = writeln!(
            s,
            "  {:<24} {:.1} / {:.0} = {:.1}",
            row.acid.name_ru(),
            row.a_ki,
            row.ideal,
            row.ac
        );
    }
    let _ = writeln!(s);
    let _ = writeln!(s, "AC_min = {:.1} % — {}", d.ac_min, d.limiting.name_ru());
    let _ = writeln!(s, "КРАС = (AC_1 - AC_min + ... + AC_8 - AC_min) / 8");
    let deviations: Vec<String> = d
        .rows
        .iter()
        .map(|row| format!("{:.1}", row.deviation))
        .collect();
    let _ = writeln!(s, "  {} = {:.1}", deviations.join(" + "), d.deviation_sum);
    let _ = writeln!(s, "  {:.1} / 8 = {:.1} %", d.deviation_sum, d.kras);
    if d.out_of_range {
        let _ = writeln!(
            s,
            "БЦ = — (вне области методики: проверьте аминокислотный состав)"
        );
    } else {
        let _ = writeln!(s, "БЦ = 100 - {:.1} = {:.1} %", d.kras, d.bc);
    }
    let _ = writeln!(s);

    let _ = writeln!(s, "Заключение. Белок сырья: {}.", r.verdict());
    s
}

/// Имя файла отчёта в стиле референс-проекта: `raschet_<дата>_<время>.txt`.
pub fn default_report_name(now: &str) -> String {
    format!("raschet_{now}.txt")
}
