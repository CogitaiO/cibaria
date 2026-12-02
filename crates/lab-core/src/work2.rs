//! Работа 2 «Солод ржаной сухой»: описание, таблица 6 и чистые формулы.

use std::fmt;
use std::sync::OnceLock;

use formula_core::Table1D;

use crate::model::{
    Block, BlockCalc, ChoiceOption, Condition, DefaultRule, Field, KeyOutput, NormCheck, NormRule,
    Output, ReferenceSection, SeriesColumn, ValueRange, Work,
};
use crate::value::Value;

/// Таблица 6 ГОСТ Р 52061-2003: 26 сверенных опорных точек.
pub const TABLE6_POINTS: [(f64, f64); 26] = [
    (1.01100, 2.814),
    (1.01200, 3.067),
    (1.01300, 3.321),
    (1.01400, 3.573),
    (1.01500, 3.826),
    (1.01600, 4.077),
    (1.01700, 4.329),
    (1.01800, 4.580),
    (1.01900, 4.830),
    (1.02000, 5.080),
    (1.02100, 5.330),
    (1.02200, 5.580),
    (1.02300, 5.828),
    (1.02400, 6.077),
    (1.02500, 6.325),
    (1.02600, 6.572),
    (1.02700, 6.819),
    (1.02800, 7.066),
    (1.02900, 7.312),
    (1.03000, 7.558),
    (1.03100, 7.803),
    (1.03200, 8.048),
    (1.03300, 8.293),
    (1.03400, 8.537),
    (1.03500, 8.781),
    (1.03595, 9.012),
];

pub const TABLE6_MIN_D: f64 = 1.01100;
pub const TABLE6_MAX_D: f64 = 1.03595;
pub const TABLE6_SOURCE: &str = "ГОСТ Р 52061-2003, приложение А, табл. 6 (26 опорных точек)";

/// Таблица 6 с линейной интерполяцией. Полные 501 строки — P2.0/P2.1 fallback,
/// в этом пакете не транскрибируются.
pub fn table6() -> &'static Table1D {
    static TABLE: OnceLock<Table1D> = OnceLock::new();
    TABLE.get_or_init(|| {
        let x = TABLE6_POINTS.iter().map(|(d, _)| *d).collect();
        let y = TABLE6_POINTS.iter().map(|(_, m)| *m).collect();
        Table1D::new(x, y, TABLE6_SOURCE).expect("таблица 6 проверена при объявлении")
    })
}

/// Ошибка чистой формулы работы 2.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormulaError {
    NonFinite,
    DivisionByZero,
    InvalidDomain(&'static str),
}

impl fmt::Display for FormulaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFinite => f.write_str("формула получила нечисловое значение"),
            Self::DivisionByZero => f.write_str("деление на ноль"),
            Self::InvalidDomain(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for FormulaError {}

fn finite(value: f64) -> Result<f64, FormulaError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(FormulaError::NonFinite)
    }
}

fn extract_domain(m_f: f64, w: f64) -> Result<(), FormulaError> {
    if !m_f.is_finite() || !w.is_finite() {
        return Err(FormulaError::NonFinite);
    }
    if m_f < 0.0 {
        return Err(FormulaError::InvalidDomain(
            "экстракт фильтрата не может быть отрицательным",
        ));
    }
    if m_f >= 100.0 {
        return Err(FormulaError::InvalidDomain(
            "экстракт фильтрата должен быть меньше 100 %",
        ));
    }
    if w < 0.0 {
        return Err(FormulaError::InvalidDomain(
            "влажность не может быть отрицательной",
        ));
    }
    if w >= 100.0 {
        return Err(FormulaError::InvalidDomain(
            "влажность должна быть меньше 100 %",
        ));
    }
    Ok(())
}

/// W = (m − m₂)/(m − m₁)·100.
pub fn moisture(m_empty: f64, m_before: f64, m_after: f64) -> Result<f64, FormulaError> {
    if !m_empty.is_finite() || !m_before.is_finite() || !m_after.is_finite() {
        return Err(FormulaError::NonFinite);
    }
    let sample = m_before - m_empty;
    if sample <= 0.0 {
        return Err(FormulaError::InvalidDomain(
            "масса навески должна быть больше нуля",
        ));
    }
    if m_before <= m_after {
        return Err(FormulaError::InvalidDomain(
            "масса после сушки должна быть меньше массы до сушки",
        ));
    }
    if m_after < m_empty {
        return Err(FormulaError::InvalidDomain(
            "масса после сушки не может быть меньше пустой бюксы",
        ));
    }
    finite((m_before - m_after) / sample * 100.0)
}

/// Холодное экстрагирование: M_всв = M_ф·(W + 1000)/(100 − M_ф).
pub fn extract_cold(m_f: f64, w: f64) -> Result<f64, FormulaError> {
    extract_domain(m_f, w)?;
    finite(m_f * (w + 1000.0) / (100.0 - m_f))
}

/// Горячее экстрагирование: M_всв = M_ф·(W + 800)/(100 − M_ф).
pub fn extract_hot(m_f: f64, w: f64) -> Result<f64, FormulaError> {
    extract_domain(m_f, w)?;
    finite(m_f * (w + 800.0) / (100.0 - m_f))
}

/// Горячее экстрагирование с ячменной вытяжкой.
///
/// `w = d_barley·M_ext_barley`;
/// `M_всв = [M_ф·(1699,55 + W) − 500·w + 45]/(100 − M_ф)`.
pub fn extract_hot_barley(
    m_f: f64,
    w: f64,
    d_barley: f64,
    m_ext_barley: f64,
) -> Result<f64, FormulaError> {
    extract_domain(m_f, w)?;
    if !d_barley.is_finite() || !m_ext_barley.is_finite() {
        return Err(FormulaError::NonFinite);
    }
    if d_barley <= 0.0 {
        return Err(FormulaError::InvalidDomain(
            "плотность ячменной вытяжки должна быть больше нуля",
        ));
    }
    if m_ext_barley < 0.0 {
        return Err(FormulaError::InvalidDomain(
            "экстракт ячменной вытяжки не может быть отрицательным",
        ));
    }
    let w_barley = d_barley * m_ext_barley;
    finite((m_f * (1699.55 + w) - 500.0 * w_barley + 45.0) / (100.0 - m_f))
}

/// Масса вытяжки w = d_barley·M_ext_barley.
pub fn barley_weight(d_barley: f64, m_ext_barley: f64) -> Result<f64, FormulaError> {
    if !d_barley.is_finite() || !m_ext_barley.is_finite() {
        return Err(FormulaError::NonFinite);
    }
    if d_barley <= 0.0 || m_ext_barley < 0.0 {
        return Err(FormulaError::InvalidDomain(
            "плотность и экстракт вытяжки вне области расчёта",
        ));
    }
    finite(d_barley * m_ext_barley)
}

/// M_св = M_всв·100/(100 − W).
pub fn dry_matter(m_vsv: f64, w: f64) -> Result<f64, FormulaError> {
    if !m_vsv.is_finite() || !w.is_finite() {
        return Err(FormulaError::NonFinite);
    }
    if m_vsv < 0.0 {
        return Err(FormulaError::InvalidDomain(
            "экстракт водорастворимых веществ не может быть отрицательным",
        ));
    }
    if w < 0.0 || w >= 100.0 {
        return Err(FormulaError::InvalidDomain(
            "влажность должна быть в диапазоне 0…100 %",
        ));
    }
    finite(m_vsv * 100.0 / (100.0 - w))
}

/// K = 50·V·M_всв·100 / [d·M_с·10·(100 − W)].
pub fn acidity(v: f64, m_vsv: f64, d: f64, m_s: f64, w: f64) -> Result<f64, FormulaError> {
    if !v.is_finite() || !m_vsv.is_finite() || !d.is_finite() || !m_s.is_finite() || !w.is_finite()
    {
        return Err(FormulaError::NonFinite);
    }
    if v < 0.0 {
        return Err(FormulaError::InvalidDomain(
            "объём щёлочи не может быть отрицательным",
        ));
    }
    if d <= 0.0 {
        return Err(FormulaError::InvalidDomain(
            "относительная плотность должна быть больше нуля",
        ));
    }
    if m_s <= 0.0 {
        return Err(FormulaError::InvalidDomain(
            "экстракт сусла должен быть больше нуля",
        ));
    }
    if w < 0.0 || w >= 100.0 {
        return Err(FormulaError::InvalidDomain(
            "влажность должна быть в диапазоне 0…100 %",
        ));
    }
    finite(50.0 * v * m_vsv * 100.0 / (d * m_s * 10.0 * (100.0 - w)))
}

/// C = V₁·M_всв·100·100 / [d·M_с·10·V₂·(100 − W)].
pub fn color(v1: f64, v2: f64, m_vsv: f64, d: f64, m_s: f64, w: f64) -> Result<f64, FormulaError> {
    if !v1.is_finite()
        || !v2.is_finite()
        || !m_vsv.is_finite()
        || !d.is_finite()
        || !m_s.is_finite()
        || !w.is_finite()
    {
        return Err(FormulaError::NonFinite);
    }
    if v1 < 0.0 || v2 < 0.0 {
        return Err(FormulaError::InvalidDomain(
            "объёмы не могут быть отрицательными",
        ));
    }
    if v2 <= 0.0 {
        return Err(FormulaError::DivisionByZero);
    }
    if d <= 0.0 {
        return Err(FormulaError::InvalidDomain(
            "относительная плотность должна быть больше нуля",
        ));
    }
    if m_s <= 0.0 {
        return Err(FormulaError::InvalidDomain(
            "экстракт сусла должен быть больше нуля",
        ));
    }
    if w < 0.0 || w >= 100.0 {
        return Err(FormulaError::InvalidDomain(
            "влажность должна быть в диапазоне 0…100 %",
        ));
    }
    finite(v1 * m_vsv * 100.0 * 100.0 / (d * m_s * 10.0 * v2 * (100.0 - w)))
}

fn opt(value: &str, label: &str) -> ChoiceOption {
    ChoiceOption::new(value, label)
}

fn table_range() -> ValueRange {
    ValueRange::new(TABLE6_MIN_D, TABLE6_MAX_D)
}

fn non_negative() -> ValueRange {
    ValueRange::new(0.0, f64::MAX)
}

fn when(field: &str, values: &[&str]) -> Condition {
    Condition::choice(field, values)
}

fn choice_field(id: &str, label: &str, options: Vec<ChoiceOption>, required: bool) -> Field {
    Field::choice(id, label, options, required)
}

/// Описание работы 2.
pub fn work() -> Work {
    Work {
        id: "w2".to_string(),
        code: "2".to_string(),
        title: "Солод ржаной сухой".to_string(),
        common: vec![
            choice_field(
                "malt_type",
                "Тип солода",
                vec![
                    opt("fermented", "ферментированный"),
                    opt("unfermented", "неферментированный"),
                ],
                false,
            )
            .with_help("Нужен для выбора норм; расчёт без него возможен."),
            choice_field(
                "malt_class",
                "Класс солода",
                vec![opt("I", "I"), opt("II", "II")],
                false,
            )
            .with_help("Нужен для выбора норм; расчёт без него возможен."),
            choice_field(
                "sample_form",
                "Форма образца",
                vec![opt("grain", "зерно"), opt("milled", "размолотый")],
                false,
            )
            .with_help("Определяет норму влаги по табл. 5."),
            Field::number(
                "d_wort",
                "Относительная плотность сусла d",
                "",
                5,
                true,
                Some(table_range()),
            )
            .with_help("Одно число — среднее параллелей; диапазон табл. 6."),
        ],
        blocks: vec![
            moisture_block(),
            extract_block(),
            acidity_block(),
            color_block(),
        ],
        key: KeyOutput {
            block: "w2.2".to_string(),
            output: "M_sv".to_string(),
            fallback: Some(("w2.1".to_string(), "W_mean".to_string())),
        },
        reference: vec![
            ReferenceSection::new(
                "Методика",
                "ГОСТ Р 52061-2003, с. 21–27; приложение А, табл. 5–6.",
            ),
            ReferenceSection::new(
                "Лабораторный эталон",
                "лабораторный эталон не задан; проверяются синтетические арифметические примеры.",
            ),
        ],
    }
}

fn moisture_block() -> Block {
    let weighings = Field::series(
        "weighings",
        "Параллельные взвешивания",
        vec![
            SeriesColumn::new("m_empty", "Пустая бюкса m₁", "г", 3),
            SeriesColumn::new("m_before", "С навеской до сушки m", "г", 3),
            SeriesColumn::new("m_after", "После сушки m₂", "г", 3),
        ],
        1,
        2,
        true,
    )
    .with_help("1–2 строки; навеска 4,0–5,0 г.");

    Block {
        id: "w2.1".to_string(),
        code: "2.1".to_string(),
        title: "Влага".to_string(),
        fields: vec![weighings],
        outputs: vec![
            Output::new("W_mean", "Средняя влажность W", "%", 1).with_short_label("W"),
            Output::new("spread", "Расхождение параллелей", "п.п.", 2),
        ],
        norms: vec![
            NormCheck::new(
                "w2.1.wm.grain",
                "Влага зернового солода",
                "W_mean",
                vec![when("sample_form", &["grain"])],
                NormRule::AtMost(8.0),
                "влажность зернового солода выше 8,0 %",
            ),
            NormCheck::new(
                "w2.1.wm.milled",
                "Влага размолотого солода",
                "W_mean",
                vec![when("sample_form", &["milled"])],
                NormRule::AtMost(10.0),
                "влажность размолотого солода выше 10,0 %",
            ),
        ],
        summary_output: Some("W_mean".to_string()),
        common_inputs: vec![],
        calc: BlockCalc::Work2Moisture,
    }
}

fn extract_block() -> Block {
    let method = Field::choice(
        "method",
        "Метод экстрагирования",
        vec![
            opt("cold", "холодное").with_available_when(when("malt_type", &["fermented"])),
            opt("hot", "горячее").with_available_when(when("malt_type", &["unfermented"])),
            opt("hot_barley", "горячее с ячменной вытяжкой")
                .with_available_when(when("malt_type", &["fermented"])),
        ],
        true,
    )
    .with_default(DefaultRule::ByChoice {
        field: "malt_type".to_string(),
        values: vec![
            ("fermented".to_string(), Value::Choice("cold".to_string())),
            ("unfermented".to_string(), Value::Choice("hot".to_string())),
        ],
    })
    .with_help("По умолчанию: cold для ферментированного, hot для неферментированного.");

    let d_barley = Field::number(
        "d_barley",
        "Плотность ячменной вытяжки d",
        "",
        5,
        true,
        Some(table_range()),
    )
    .with_visible_when(when("method", &["hot_barley"]))
    .with_help("Только для hot_barley; lookup по табл. 6.");

    let saccharification = Field::number(
        "saccharification_min",
        "Продолжительность осахаривания",
        "мин",
        0,
        false,
        Some(non_negative()),
    )
    .with_visible_when(when("malt_type", &["unfermented"]));

    let w =
        Field::number("W", "Влажность солода W", "%", 1, true, None).with_source("w2.1", "W_mean");

    Block {
        id: "w2.2".to_string(),
        code: "2.2".to_string(),
        title: "Экстракт".to_string(),
        fields: vec![method, d_barley, saccharification, w],
        outputs: vec![
            Output::new("M_f", "Экстракт фильтрата M_ф", "%", 3),
            Output::new("M_ext_barley", "Экстракт ячменной вытяжки", "%", 3),
            Output::new("w_barley", "Масса вытяжки w", "", 4),
            Output::new("M_vsv", "Экстракт водорастворимых веществ M_всв", "%", 2),
            Output::new("M_sv", "Экстракт в сухом веществе M_св", "%", 1).with_short_label("M_св"),
            Output::new(
                "saccharification_min",
                "Продолжительность осахаривания",
                "мин",
                0,
            ),
        ],
        norms: vec![
            NormCheck::new(
                "w2.2.msv.fermented.hot_barley.i",
                "Экстракт ферментированного солода I класса",
                "M_sv",
                vec![
                    when("malt_type", &["fermented"]),
                    when("malt_class", &["I"]),
                    when("method", &["hot_barley"]),
                ],
                NormRule::AtLeast(84.0),
                "экстракт ферментированного солода I класса ниже 84,0 %",
            ),
            NormCheck::new(
                "w2.2.msv.fermented.hot_barley.ii",
                "Экстракт ферментированного солода II класса",
                "M_sv",
                vec![
                    when("malt_type", &["fermented"]),
                    when("malt_class", &["II"]),
                    when("method", &["hot_barley"]),
                ],
                NormRule::AtLeast(80.0),
                "экстракт ферментированного солода II класса ниже 80,0 %",
            ),
            NormCheck::new(
                "w2.2.msv.fermented.cold.i",
                "Экстракт ферментированного солода I класса (холодное)",
                "M_sv",
                vec![
                    when("malt_type", &["fermented"]),
                    when("malt_class", &["I"]),
                    when("method", &["cold"]),
                ],
                NormRule::AtLeast(42.0),
                "экстракт ферментированного солода I класса ниже 42,0 %",
            ),
            NormCheck::new(
                "w2.2.msv.fermented.cold.ii",
                "Экстракт ферментированного солода II класса (холодное)",
                "M_sv",
                vec![
                    when("malt_type", &["fermented"]),
                    when("malt_class", &["II"]),
                    when("method", &["cold"]),
                ],
                NormRule::AtLeast(40.0),
                "экстракт ферментированного солода II класса ниже 40,0 %",
            ),
            NormCheck::new(
                "w2.2.msv.unfermented.hot.i",
                "Экстракт неферментированного солода I класса",
                "M_sv",
                vec![
                    when("malt_type", &["unfermented"]),
                    when("malt_class", &["I"]),
                    when("method", &["hot"]),
                ],
                NormRule::AtLeast(80.0),
                "экстракт неферментированного солода I класса ниже 80,0 %",
            ),
            NormCheck::new(
                "w2.2.msv.unfermented.hot.ii",
                "Экстракт неферментированного солода II класса",
                "M_sv",
                vec![
                    when("malt_type", &["unfermented"]),
                    when("malt_class", &["II"]),
                    when("method", &["hot"]),
                ],
                NormRule::AtLeast(78.0),
                "экстракт неферментированного солода II класса ниже 78,0 %",
            ),
            NormCheck::new(
                "w2.2.saccharification.i",
                "Осахаривание неферментированного солода I класса",
                "saccharification_min",
                vec![
                    when("malt_type", &["unfermented"]),
                    when("malt_class", &["I"]),
                ],
                NormRule::AtMost(25.0),
                "продолжительность осахаривания больше 25 мин",
            ),
            NormCheck::new(
                "w2.2.saccharification.ii",
                "Осахаривание неферментированного солода II класса",
                "saccharification_min",
                vec![
                    when("malt_type", &["unfermented"]),
                    when("malt_class", &["II"]),
                ],
                NormRule::AtMost(30.0),
                "продолжительность осахаривания больше 30 мин",
            ),
        ],
        summary_output: Some("M_sv".to_string()),
        common_inputs: vec!["d_wort".to_string()],
        calc: BlockCalc::Work2Extract,
    }
}

fn acidity_block() -> Block {
    let v = Field::number(
        "V",
        "Объём 0,1 М NaOH",
        "см³",
        2,
        true,
        Some(non_negative()),
    )
    .with_help("Среднее параллелей.");

    let w =
        Field::number("W", "Влажность солода W", "%", 1, true, None).with_source("w2.1", "W_mean");
    let m_vsv = Field::number(
        "M_vsv",
        "Экстракт водорастворимых веществ M_всв",
        "%",
        2,
        true,
        None,
    )
    .with_source("w2.2", "M_vsv");
    let m_s =
        Field::number("M_s", "Экстракт сусла M_с", "%", 3, true, None).with_source("w2.2", "M_f");

    Block {
        id: "w2.3".to_string(),
        code: "2.3".to_string(),
        title: "Кислотность".to_string(),
        fields: vec![v, w, m_vsv, m_s],
        outputs: vec![Output::new("K", "Кислотность K", "к. ед.", 1)],
        norms: vec![
            NormCheck::new(
                "w2.3.k.fermented.i",
                "Кислотность ферментированного солода I класса",
                "K",
                vec![
                    when("malt_type", &["fermented"]),
                    when("malt_class", &["I"]),
                ],
                NormRule::Range {
                    min: 35.0,
                    max: 50.0,
                },
                "кислотность ферментированного солода I класса вне 35,0–50,0 к. ед.",
            ),
            NormCheck::new(
                "w2.3.k.fermented.ii",
                "Кислотность ферментированного солода II класса",
                "K",
                vec![
                    when("malt_type", &["fermented"]),
                    when("malt_class", &["II"]),
                ],
                NormRule::Range {
                    min: 25.0,
                    max: 34.9,
                },
                "кислотность ферментированного солода II класса вне 25,0–34,9 к. ед.",
            ),
            NormCheck::new(
                "w2.3.k.unfermented.i",
                "Кислотность неферментированного солода I класса",
                "K",
                vec![
                    when("malt_type", &["unfermented"]),
                    when("malt_class", &["I"]),
                ],
                NormRule::AtMost(15.0),
                "кислотность неферментированного солода I класса выше 15,0 к. ед.",
            ),
            NormCheck::new(
                "w2.3.k.unfermented.ii",
                "Кислотность неферментированного солода II класса",
                "K",
                vec![
                    when("malt_type", &["unfermented"]),
                    when("malt_class", &["II"]),
                ],
                NormRule::AtMost(17.0),
                "кислотность неферментированного солода II класса выше 17,0 к. ед.",
            ),
        ],
        summary_output: Some("K".to_string()),
        common_inputs: vec!["d_wort".to_string()],
        calc: BlockCalc::Work2Acidity,
    }
}

fn color_block() -> Block {
    let v1 = Field::number(
        "V1",
        "Объём 0,1 М йода V₁",
        "см³",
        2,
        true,
        Some(non_negative()),
    )
    .with_help("Среднее параллелей.");
    let v2 = Field::number("V2", "Объём сусла V₂", "см³", 2, true, Some(non_negative()))
        .with_help("Обычно 10,0; при V₁ > 3,0 — меньше.");

    let w =
        Field::number("W", "Влажность солода W", "%", 1, true, None).with_source("w2.1", "W_mean");
    let m_vsv = Field::number(
        "M_vsv",
        "Экстракт водорастворимых веществ M_всв",
        "%",
        2,
        true,
        None,
    )
    .with_source("w2.2", "M_vsv");
    let m_s =
        Field::number("M_s", "Экстракт сусла M_с", "%", 3, true, None).with_source("w2.2", "M_f");

    Block {
        id: "w2.4".to_string(),
        code: "2.4".to_string(),
        title: "Цвет".to_string(),
        fields: vec![v1, v2, w, m_vsv, m_s],
        outputs: vec![Output::new("C", "Цвет C", "ц. ед.", 1)],
        norms: vec![
            NormCheck::new(
                "w2.4.c.fermented.i",
                "Цвет ферментированного солода I класса",
                "C",
                vec![
                    when("malt_type", &["fermented"]),
                    when("malt_class", &["I"]),
                ],
                NormRule::Range {
                    min: 10.0,
                    max: 20.0,
                },
                "цвет ферментированного солода I класса вне 10,0–20,0 ц. ед.",
            ),
            NormCheck::new(
                "w2.4.c.fermented.ii",
                "Цвет ферментированного солода II класса",
                "C",
                vec![
                    when("malt_type", &["fermented"]),
                    when("malt_class", &["II"]),
                ],
                NormRule::Range { min: 7.0, max: 9.9 },
                "цвет ферментированного солода II класса вне 7,0–9,9 ц. ед.",
            ),
            NormCheck::new(
                "w2.4.c.unfermented.i",
                "Цвет неферментированного солода I класса",
                "C",
                vec![
                    when("malt_type", &["unfermented"]),
                    when("malt_class", &["I"]),
                ],
                NormRule::AtMost(3.0),
                "цвет неферментированного солода I класса выше 3,0 ц. ед.",
            ),
            NormCheck::new(
                "w2.4.c.unfermented.ii",
                "Цвет неферментированного солода II класса",
                "C",
                vec![
                    when("malt_type", &["unfermented"]),
                    when("malt_class", &["II"]),
                ],
                NormRule::AtMost(5.0),
                "цвет неферментированного солода II класса выше 5,0 ц. ед.",
            ),
        ],
        summary_output: Some("C".to_string()),
        common_inputs: vec!["d_wort".to_string()],
        calc: BlockCalc::Work2Color,
    }
}

/// Реестр по умолчанию.
pub fn registry() -> crate::registry::Registry {
    crate::registry::Registry::new(vec![work()])
}
