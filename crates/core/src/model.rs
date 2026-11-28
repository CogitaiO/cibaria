//! Модель данных Работы 16: аминокислоты, идеальный белок, ввод и
//! результат расчёта. Порядок аминокислот фиксирован по табл. 38.

use std::fmt;

/// Восемь позиций незаменимых аминокислот (мет+цис и фен+тир — комплексами,
/// как в методике). Порядок совпадает с табл. 38 учебника.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AminoAcid {
    Valine,
    Isoleucine,
    Leucine,
    Lysine,
    MethionineCystine,
    Threonine,
    Tryptophan,
    PhenylalanineTyrosine,
}

pub const ALL_AC: [AminoAcid; 8] = [
    AminoAcid::Valine,
    AminoAcid::Isoleucine,
    AminoAcid::Leucine,
    AminoAcid::Lysine,
    AminoAcid::MethionineCystine,
    AminoAcid::Threonine,
    AminoAcid::Tryptophan,
    AminoAcid::PhenylalanineTyrosine,
];

impl AminoAcid {
    /// Русское наименование для интерфейса и отчётов.
    pub fn name_ru(self) -> &'static str {
        match self {
            AminoAcid::Valine => "Валин",
            AminoAcid::Isoleucine => "Изолейцин",
            AminoAcid::Leucine => "Лейцин",
            AminoAcid::Lysine => "Лизин",
            AminoAcid::MethionineCystine => "Метионин+цистин",
            AminoAcid::Threonine => "Треонин",
            AminoAcid::Tryptophan => "Триптофан",
            AminoAcid::PhenylalanineTyrosine => "Фенилаланин+тирозин",
        }
    }

    /// Содержание этой аминокислоты в 1 г «идеального белка» ФАО/ВОЗ, мг
    /// (таблица идеального белка, Работа 16).
    pub fn ideal_mg_per_g(self) -> f64 {
        match self {
            AminoAcid::Valine => 50.0,
            AminoAcid::Isoleucine => 40.0,
            AminoAcid::Leucine => 70.0,
            AminoAcid::Lysine => 55.0,
            AminoAcid::MethionineCystine => 35.0,
            AminoAcid::Threonine => 40.0,
            AminoAcid::Tryptophan => 10.0,
            AminoAcid::PhenylalanineTyrosine => 60.0,
        }
    }
}

impl fmt::Display for AminoAcid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name_ru())
    }
}

/// Исходные данные: сырьё, белок и содержание аминокислот.
#[derive(Clone, Debug, PartialEq)]
pub struct Input {
    /// Наименование сырья, например «Горох».
    pub name: String,
    /// m_b — содержание белка в 100 г продукта, г (формула (9)).
    pub protein_per_100g: f64,
    /// A_ni — содержание аминокислот в 100 г продукта, мг, в порядке
    /// [`ALL_AC`] (валин, изолейцин, ..., фенилаланин+тирозин).
    pub amounts_mg_per_100g: [f64; 8],
}

impl Input {
    /// Пустой ввод для нового расчёта.
    pub fn blank() -> Self {
        Self {
            name: String::new(),
            protein_per_100g: 0.0,
            amounts_mg_per_100g: [0.0; 8],
        }
    }
}

/// Строка результата по одной аминокислоте.
#[derive(Clone, Copy, Debug)]
pub struct AcEntry {
    pub acid: AminoAcid,
    /// A_ni, мг/100 г продукта (вход).
    pub a_ni: f64,
    /// A_ki, мг/1 г белка — формула (9).
    pub a_ki: f64,
    /// AC_i, % — формула (8).
    pub ac: f64,
    /// true, если эта позиция — лимитирующая (AC_min).
    pub limiting: bool,
}

/// Полный результат расчёта.
#[derive(Clone, Debug)]
pub struct CalcResult {
    pub input: Input,
    pub entries: [AcEntry; 8],
    /// Аминокислотный скор лимитирующей аминокислоты, %.
    pub ac_min: f64,
    pub limiting: AminoAcid,
    /// КРАС, % — формула (10).
    pub kras: f64,
    /// БЦ, % — формула (11).
    pub bc: f64,
}

impl CalcResult {
    /// БЦ по формуле (11) отрицательна: данные вне области методики.
    ///
    /// Биологическая ценность не может быть меньше нуля; такой результат
    /// означает, что КРАС > 100 %, то есть аминокислотный состав или
    /// содержание белка заданы неправдоподобно.
    pub fn bc_out_of_range(&self) -> bool {
        self.bc < 0.0
    }

    /// Качественное заключение по БЦ (шкала — SPEC.md).
    pub fn verdict(&self) -> &'static str {
        if self.bc_out_of_range() {
            "вне области методики — проверьте аминокислотный состав"
        } else if self.bc >= 80.0 {
            "высокоценный белок, близкий к идеальному"
        } else if self.bc >= 60.0 {
            "хорошая биологическая ценность"
        } else if self.bc >= 40.0 {
            "средняя биологическая ценность, характерна для растительного сырья"
        } else {
            "низкая биологическая ценность"
        }
    }
}

/// Ошибки некорректного ввода.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CalcError {
    /// m_b должно быть строго положительным.
    ProteinMustBePositive,
    /// Отрицательное содержание аминокислоты недопустимо.
    NegativeAmount(AminoAcid),
}

impl fmt::Display for CalcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CalcError::ProteinMustBePositive => {
                f.write_str("содержание белка m_b должно быть больше 0")
            }
            CalcError::NegativeAmount(ac) => {
                write!(f, "содержание «{ac}» не может быть отрицательным")
            }
        }
    }
}

impl std::error::Error for CalcError {}
