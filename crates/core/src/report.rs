//! Текстовый отчёт по результатам расчёта — аналог report.go из
//! референс-проекта bread_calc: простой plain text, пригодный для вставки
//! в отчёт по лабораторной работе.

use crate::model::CalcResult;

/// Формирует текстовый отчёт (все числа — 1 знак после запятой, как в табл. 38).
pub fn format_report(r: &CalcResult) -> String {
    use std::fmt::Write as _;

    let mut s = String::new();
    let _ = writeln!(s, "Расчёт КРАС и БЦ белка сырья — Работа 16");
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
        let _ = writeln!(s, "БЦ   = 100 − КРАС          = — (вне области методики)");
        let _ = writeln!(
            s,
            "Проверьте исходные данные: КРАС > 100 %, БЦ по формуле (11) отрицательна."
        );
    } else {
        let _ = writeln!(s, "БЦ   = 100 − КРАС          = {:.1} %", r.bc);
    }
    let _ = writeln!(s);
    let _ = writeln!(s, "Заключение: белок сырья — {}.", r.verdict());
    s
}

/// Имя файла отчёта в стиле референс-проекта: `raschet_<дата>_<время>.txt`.
pub fn default_report_name(now: &str) -> String {
    format!("raschet_{now}.txt")
}
