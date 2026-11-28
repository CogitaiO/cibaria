//! Расчёт по методике Работы 16: формулы (8)–(11).
//! Промежуточных округлений не делаем — только в оформлении (см. SPEC.md).

use crate::model::{AcEntry, AminoAcid, CalcError, CalcResult, Input, ALL_AC};

/// Рассчитывает A_ki, AC, лимитирующую аминокислоту, КРАС и БЦ.
///
/// Формула (9): `A_ki = A_ni / m_b`.
/// Формула (8): `AC_i = A_ki / A_кс_i · 100`.
/// Формула (10): `КРАС = Σ (AC_i − AC_min) / n`, n = 8.
/// Формула (11): `БЦ = 100 − КРАС`.
pub fn calculate(input: &Input) -> Result<CalcResult, CalcError> {
    if input.protein_per_100g.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
        return Err(CalcError::ProteinMustBePositive);
    }
    for (acid, a_ni) in ALL_AC.iter().zip(&input.amounts_mg_per_100g) {
        if *a_ni < 0.0 {
            return Err(CalcError::NegativeAmount(*acid));
        }
    }

    let mut entries = ALL_AC.map(|acid| {
        let a_ni = input.amounts_mg_per_100g[acid_index(acid)];
        let a_ki = a_ni / input.protein_per_100g;
        let ac = a_ki / acid.ideal_mg_per_g() * 100.0;
        AcEntry {
            acid,
            a_ni,
            a_ki,
            ac,
            limiting: false,
        }
    });

    // Лимитирующая — минимальный скор; при равенстве берём первую по табл. 38.
    let mut min_idx = 0;
    for i in 1..entries.len() {
        if entries[i].ac < entries[min_idx].ac {
            min_idx = i;
        }
    }
    let ac_min = entries[min_idx].ac;
    entries[min_idx].limiting = true;

    let sum_excess: f64 = entries.iter().map(|e| e.ac - ac_min).sum();
    let kras = sum_excess / entries.len() as f64;
    let bc = 100.0 - kras;

    Ok(CalcResult {
        input: input.clone(),
        entries,
        ac_min,
        limiting: entries[min_idx].acid,
        kras,
        bc,
    })
}

/// Индекс аминокислоты в массиве ввода (порядок [`ALL_AC`]).
pub fn acid_index(acid: AminoAcid) -> usize {
    ALL_AC.iter().position(|a| *a == acid).expect("acid in ALL_AC")
}
