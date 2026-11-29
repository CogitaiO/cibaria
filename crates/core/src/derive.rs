//! Промежуточные формулы КРАС/БЦ с полной подстановкой чисел.
//!
//! Модуль только читает готовый [`CalcResult`] и раскладывает его на шаги
//! методики: `A_ki = A_ni / m_b`, `AC_i = A_ki / A_кс_i · 100`,
//! отклонения от `AC_min`, КРАС и БЦ. Формулы и округление не меняются:
//! значения берутся из результата [`crate::calculate`].

use crate::calc::acid_index;
use crate::model::{AminoAcid, CalcResult, ALL_AC};

/// Одна строка разбора по аминокислоте.
#[derive(Clone, Copy, Debug)]
pub struct DerivationRow {
    pub acid: AminoAcid,
    /// A_ni — вход, мг/100 г продукта.
    pub a_ni: f64,
    /// m_b — содержание белка, г/100 г продукта.
    pub protein: f64,
    /// A_ki — A_ni / m_b, мг/г белка.
    pub a_ki: f64,
    /// A_кс — эталон ФАО/ВОЗ, мг/г белка.
    pub ideal: f64,
    /// AC_i — A_ki / A_кс · 100, %.
    pub ac: f64,
    /// AC_i − AC_min, процентные пункты.
    pub deviation: f64,
    /// true, если эта позиция задаёт AC_min.
    pub limiting: bool,
}

/// Полный разбор результата на шаги методики.
#[derive(Clone, Copy, Debug)]
pub struct Derivation {
    /// Строки в порядке [`ALL_AC`].
    pub rows: [DerivationRow; 8],
    /// AC_min — скор лимитирующей аминокислоты, %.
    pub ac_min: f64,
    /// Лимитирующая аминокислота.
    pub limiting: AminoAcid,
    /// Σ(AC_i − AC_min) по точным значениям, без округлений.
    pub deviation_sum: f64,
    /// КРАС = deviation_sum / 8, %.
    pub kras: f64,
    /// БЦ = 100 − КРАС, %.
    pub bc: f64,
    /// БЦ отрицательна: данные вне области методики.
    pub out_of_range: bool,
}

/// Раскладывает [`CalcResult`] на промежуточные формулы.
///
/// Значения `a_ki`, `ac`, `ac_min`, `kras` и `bc` берутся из результата
/// расчёта; отклонения и их сумма считаются от точных `ac`, без
/// промежуточных округлений.
pub fn derivation(result: &CalcResult) -> Derivation {
    let rows = ALL_AC.map(|acid| {
        let entry = &result.entries[acid_index(acid)];
        DerivationRow {
            acid,
            a_ni: entry.a_ni,
            protein: result.input.protein_per_100g,
            a_ki: entry.a_ki,
            ideal: acid.ideal_mg_per_g(),
            ac: entry.ac,
            deviation: entry.ac - result.ac_min,
            limiting: entry.limiting,
        }
    });

    let deviation_sum: f64 = rows.iter().map(|row| row.deviation).sum();
    let kras = deviation_sum / rows.len() as f64;
    let bc = 100.0 - kras;

    Derivation {
        rows,
        ac_min: result.ac_min,
        limiting: result.limiting,
        deviation_sum,
        kras,
        bc,
        out_of_range: bc < 0.0,
    }
}
