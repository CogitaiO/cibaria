//! Чистые числовые примитивы для лабораторных расчётов.
//!
//! Крейт ничего не знает о работах, полях и документах: только округление,
//! форматирование, проверки и одномерные таблицы с линейной интерполяцией.
//! Только `std`.

use std::fmt;

/// Округление половины вверх: первая отбрасываемая цифра ≥ 5 увеличивает
/// сохраняемую цифру. Отрицательные значения округляются от нуля.
pub fn round_half_up(value: f64, decimals: u32) -> f64 {
    if !value.is_finite() || decimals > 300 {
        return value;
    }
    let factor = 10f64.powi(decimals as i32);
    if !factor.is_finite() || factor == 0.0 {
        return value;
    }
    let scaled = value * factor;
    if !scaled.is_finite() {
        return value;
    }
    let eps = 4.0 * f64::EPSILON * scaled.abs().max(1.0);
    let rounded = if scaled >= 0.0 {
        let floor = scaled.floor();
        let frac = scaled - floor;
        if frac >= 0.5 - eps {
            floor + 1.0
        } else {
            floor
        }
    } else {
        let ceil = scaled.ceil();
        let frac = ceil - scaled;
        if frac >= 0.5 - eps {
            ceil - 1.0
        } else {
            ceil
        }
    };
    let out = rounded / factor;
    if out == 0.0 {
        0.0
    } else {
        out
    }
}

/// Банковское округление (half-to-even). Понадобится для работы 1.2.
pub fn round_half_even(value: f64, decimals: u32) -> f64 {
    if !value.is_finite() || decimals > 300 {
        return value;
    }
    let factor = 10f64.powi(decimals as i32);
    if !factor.is_finite() || factor == 0.0 {
        return value;
    }
    let scaled = value * factor;
    if !scaled.is_finite() {
        return value;
    }
    let eps = 4.0 * f64::EPSILON * scaled.abs().max(1.0);
    let rounded = if scaled >= 0.0 {
        let floor = scaled.floor();
        let frac = scaled - floor;
        if frac > 0.5 + eps {
            floor + 1.0
        } else if frac < 0.5 - eps || floor % 2.0 == 0.0 {
            floor
        } else {
            floor + 1.0
        }
    } else {
        let ceil = scaled.ceil();
        let frac = ceil - scaled;
        if frac > 0.5 + eps {
            ceil - 1.0
        } else if frac < 0.5 - eps || ceil % 2.0 == 0.0 {
            ceil
        } else {
            ceil - 1.0
        }
    };
    let out = rounded / factor;
    if out == 0.0 {
        0.0
    } else {
        out
    }
}

/// Среднее арифметическое. Пустой срез или нечисловые значения — `None`.
pub fn mean(values: &[f64]) -> Option<f64> {
    if values.is_empty() || values.iter().any(|value| !value.is_finite()) {
        return None;
    }
    let sum: f64 = values.iter().sum();
    if sum.is_finite() {
        Some(sum / values.len() as f64)
    } else {
        None
    }
}

/// Размах max − min. Пустой срез или нечисловые значения — `None`.
pub fn spread(values: &[f64]) -> Option<f64> {
    if values.is_empty() || values.iter().any(|value| !value.is_finite()) {
        return None;
    }
    let mut min = values[0];
    let mut max = values[0];
    for value in &values[1..] {
        if *value < min {
            min = *value;
        }
        if *value > max {
            max = *value;
        }
    }
    Some(max - min)
}

/// Форматирование с фиксированным числом знаков и русской запятой.
///
/// Округление выполняется [`round_half_up`], а не средствами `format!`.
pub fn format_decimal_ru(value: f64, decimals: u32) -> String {
    if !value.is_finite() {
        return "—".to_string();
    }
    let decimals = decimals.min(300);
    let rounded = round_half_up(value, decimals);
    let text = format!("{:.*}", decimals as usize, rounded);
    let text = if rounded == 0.0 {
        text.strip_prefix('-').unwrap_or(&text).to_string()
    } else {
        text
    };
    text.replace('.', ",")
}

/// Форматирование с заданным числом значащих цифр и русской запятой.
pub fn format_significant(value: f64, digits: u32) -> String {
    if !value.is_finite() {
        return "—".to_string();
    }
    if value == 0.0 {
        return "0".to_string();
    }
    let digits = digits.clamp(1, 15) as i32;
    let exponent = value.abs().log10().floor() as i32;
    let decimals = digits - 1 - exponent;
    if decimals >= 0 {
        format_decimal_ru(value, decimals as u32)
    } else {
        let factor = 10f64.powi(-decimals);
        let rounded = round_half_up(value / factor, 0) * factor;
        format_decimal_ru(rounded, 0)
    }
}

/// Ошибка числовой проверки входа.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValueError {
    NotFinite,
    InvalidRange,
    OutOfRange,
    NotPositive,
}

impl fmt::Display for ValueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFinite => f.write_str("значение должно быть конечным числом"),
            Self::InvalidRange => f.write_str("нижняя граница больше верхней"),
            Self::OutOfRange => f.write_str("значение вне допустимого диапазона"),
            Self::NotPositive => f.write_str("значение должно быть больше нуля"),
        }
    }
}

impl std::error::Error for ValueError {}

/// Проверка попадания в включительный диапазон `[min, max]`.
pub fn check_range(value: f64, min: f64, max: f64) -> Result<f64, ValueError> {
    if !value.is_finite() || !min.is_finite() || !max.is_finite() {
        return Err(ValueError::NotFinite);
    }
    if min > max {
        return Err(ValueError::InvalidRange);
    }
    if value < min || value > max {
        return Err(ValueError::OutOfRange);
    }
    Ok(value)
}

/// Проверка строгой положительности.
pub fn check_positive(value: f64) -> Result<f64, ValueError> {
    if !value.is_finite() {
        return Err(ValueError::NotFinite);
    }
    if value <= 0.0 {
        return Err(ValueError::NotPositive);
    }
    Ok(value)
}

/// Ошибка построения или поиска в таблице.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableError {
    Empty,
    LengthMismatch,
    NotFinite,
    NotMonotonic,
    OutOfRange,
}

impl fmt::Display for TableError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("таблица пуста"),
            Self::LengthMismatch => f.write_str("число узлов x и y не совпадает"),
            Self::NotFinite => f.write_str("таблица содержит нечисловое значение"),
            Self::NotMonotonic => f.write_str("узлы x должны строго возрастать"),
            Self::OutOfRange => f.write_str("значение вне диапазона таблицы"),
        }
    }
}

impl std::error::Error for TableError {}

/// Интервал таблицы, использованный при поиске.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LookupSpan {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

/// Одномерная таблица с линейной интерполяцией без экстраполяции.
#[derive(Clone, Debug, PartialEq)]
pub struct Table1D {
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub source: String,
}

impl Table1D {
    pub fn new(x: Vec<f64>, y: Vec<f64>, source: impl Into<String>) -> Result<Self, TableError> {
        let table = Self {
            x,
            y,
            source: source.into(),
        };
        table.validate()?;
        Ok(table)
    }

    /// Проверяет длины, конечность значений и строгую монотонность x.
    pub fn validate(&self) -> Result<(), TableError> {
        if self.x.is_empty() || self.y.is_empty() {
            return Err(TableError::Empty);
        }
        if self.x.len() != self.y.len() {
            return Err(TableError::LengthMismatch);
        }
        if self.x.iter().chain(&self.y).any(|value| !value.is_finite()) {
            return Err(TableError::NotFinite);
        }
        for pair in self.x.windows(2) {
            if pair[1] <= pair[0] {
                return Err(TableError::NotMonotonic);
            }
        }
        Ok(())
    }

    /// Точное попадание возвращает y без интерполяции; вне домена — ошибка.
    pub fn lookup(&self, x: f64) -> Result<f64, TableError> {
        self.lookup_span(x).map(|(value, _)| value)
    }

    /// То же, что [`Table1D::lookup`], но возвращает использованный интервал.
    pub fn lookup_span(&self, x: f64) -> Result<(f64, LookupSpan), TableError> {
        self.validate()?;
        if !x.is_finite() {
            return Err(TableError::OutOfRange);
        }
        let last = self.x.len() - 1;
        if x < self.x[0] || x > self.x[last] {
            return Err(TableError::OutOfRange);
        }
        let index = self.x.partition_point(|node| *node < x);
        if index < self.x.len() && self.x[index] == x {
            let y = self.y[index];
            return Ok((
                y,
                LookupSpan {
                    x0: x,
                    y0: y,
                    x1: x,
                    y1: y,
                },
            ));
        }
        if index == 0 {
            let y = self.y[0];
            return Ok((
                y,
                LookupSpan {
                    x0: self.x[0],
                    y0: y,
                    x1: self.x[0],
                    y1: y,
                },
            ));
        }
        if index > last {
            let y = self.y[last];
            return Ok((
                y,
                LookupSpan {
                    x0: self.x[last],
                    y0: y,
                    x1: self.x[last],
                    y1: y,
                },
            ));
        }
        let x0 = self.x[index - 1];
        let y0 = self.y[index - 1];
        let x1 = self.x[index];
        let y1 = self.y[index];
        let t = (x - x0) / (x1 - x0);
        let y = y0 + (y1 - y0) * t;
        if !y.is_finite() {
            return Err(TableError::NotFinite);
        }
        Ok((y, LookupSpan { x0, y0, x1, y1 }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_up_rounds_ties_up() {
        assert_eq!(round_half_up(2.5, 0), 3.0);
        assert_eq!(round_half_up(3.5, 0), 4.0);
        assert_eq!(round_half_up(2.675, 2), 2.68);
        assert_eq!(round_half_up(-2.5, 0), -3.0);
        assert_eq!(round_half_up(-2.4, 0), -2.0);
        assert!(round_half_up(f64::NAN, 2).is_nan());
    }

    #[test]
    fn half_even_rounds_ties_to_even() {
        assert_eq!(round_half_even(2.5, 0), 2.0);
        assert_eq!(round_half_even(3.5, 0), 4.0);
        assert_eq!(round_half_even(-2.5, 0), -2.0);
        assert_eq!(round_half_even(-3.5, 0), -4.0);
        assert_eq!(round_half_even(2.675, 2), 2.68);
    }

    #[test]
    fn mean_and_spread() {
        assert_eq!(mean(&[1.0, 2.0, 3.0]), Some(2.0));
        assert_eq!(mean(&[]), None);
        assert_eq!(spread(&[1.0, 4.0, 2.0]), Some(3.0));
        assert_eq!(spread(&[]), None);
        assert_eq!(mean(&[1.0, f64::NAN]), None);
    }

    #[test]
    fn formats_russian_decimals() {
        assert_eq!(format_decimal_ru(2.5, 0), "3");
        assert_eq!(format_decimal_ru(2.675, 2), "2,68");
        assert_eq!(format_decimal_ru(1.0, 2), "1,00");
        assert_eq!(format_decimal_ru(-0.04, 1), "0,0");
        assert_eq!(format_decimal_ru(f64::NAN, 1), "—");
    }

    #[test]
    fn formats_significant_digits() {
        assert_eq!(format_significant(12345.0, 3), "12300");
        assert_eq!(format_significant(1.2, 3), "1,20");
        assert_eq!(format_significant(0.0012345, 3), "0,00123");
        assert_eq!(format_significant(0.0, 3), "0");
    }

    #[test]
    fn range_checks_are_inclusive() {
        assert_eq!(check_range(0.0, 0.0, 1.0), Ok(0.0));
        assert_eq!(check_range(1.0, 0.0, 1.0), Ok(1.0));
        assert_eq!(check_range(1.1, 0.0, 1.0), Err(ValueError::OutOfRange));
        assert_eq!(check_range(1.0, 2.0, 1.0), Err(ValueError::InvalidRange));
        assert_eq!(check_positive(0.0), Err(ValueError::NotPositive));
        assert_eq!(check_positive(1.0), Ok(1.0));
    }

    fn table() -> Table1D {
        Table1D {
            x: vec![1.0, 2.0, 3.0],
            y: vec![10.0, 20.0, 40.0],
            source: "тест".into(),
        }
    }

    #[test]
    fn table_exact_midpoint_and_edges() {
        let table = table();
        assert_eq!(table.lookup(1.0), Ok(10.0));
        assert_eq!(table.lookup(2.0), Ok(20.0));
        assert_eq!(table.lookup(3.0), Ok(40.0));
        assert_eq!(table.lookup(1.5), Ok(15.0));
        assert_eq!(table.lookup(2.5), Ok(30.0));
        let (value, span) = table.lookup_span(2.5).unwrap();
        assert_eq!(value, 30.0);
        assert_eq!(span.x0, 2.0);
        assert_eq!(span.y0, 20.0);
        assert_eq!(span.x1, 3.0);
        assert_eq!(span.y1, 40.0);
    }

    #[test]
    fn table_out_of_range_and_bad_shapes() {
        let table = table();
        assert_eq!(table.lookup(0.999), Err(TableError::OutOfRange));
        assert_eq!(table.lookup(3.001), Err(TableError::OutOfRange));
        assert_eq!(table.lookup(f64::NAN), Err(TableError::OutOfRange));

        let empty = Table1D {
            x: vec![],
            y: vec![],
            source: String::new(),
        };
        assert_eq!(empty.lookup(1.0), Err(TableError::Empty));

        let mismatch = Table1D {
            x: vec![1.0, 2.0],
            y: vec![1.0],
            source: String::new(),
        };
        assert_eq!(mismatch.lookup(1.0), Err(TableError::LengthMismatch));

        let flat = Table1D {
            x: vec![1.0, 1.0],
            y: vec![1.0, 2.0],
            source: String::new(),
        };
        assert_eq!(flat.lookup(1.0), Err(TableError::NotMonotonic));

        let decreasing = Table1D {
            x: vec![2.0, 1.0],
            y: vec![1.0, 2.0],
            source: String::new(),
        };
        assert_eq!(decreasing.lookup(1.5), Err(TableError::NotMonotonic));
    }
}
