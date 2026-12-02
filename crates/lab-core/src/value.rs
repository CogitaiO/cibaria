//! Значения полей и строки серий.

use std::collections::BTreeMap;

/// Строка серии: именованные числовые колонки.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SeriesRow {
    pub cells: BTreeMap<String, f64>,
}

impl SeriesRow {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_pairs(pairs: impl IntoIterator<Item = (impl Into<String>, f64)>) -> Self {
        let mut row = Self::new();
        for (id, value) in pairs {
            row.cells.insert(id.into(), value);
        }
        row
    }

    pub fn insert(&mut self, id: impl Into<String>, value: f64) {
        self.cells.insert(id.into(), value);
    }

    pub fn get(&self, id: &str) -> Option<f64> {
        self.cells.get(id).copied()
    }
}

/// Значение поля.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Number(f64),
    Flag(bool),
    Choice(String),
    Series(Vec<SeriesRow>),
}

impl Value {
    pub fn as_number(&self) -> Option<f64> {
        match self {
            Self::Number(value) => Some(*value),
            _ => None,
        }
    }

    pub fn as_flag(&self) -> Option<bool> {
        match self {
            Self::Flag(value) => Some(*value),
            _ => None,
        }
    }

    pub fn as_choice(&self) -> Option<&str> {
        match self {
            Self::Choice(value) => Some(value),
            _ => None,
        }
    }

    pub fn as_series(&self) -> Option<&[SeriesRow]> {
        match self {
            Self::Series(rows) => Some(rows),
            _ => None,
        }
    }

    pub fn kind_name(&self) -> &'static str {
        match self {
            Self::Number(_) => "число",
            Self::Flag(_) => "признак",
            Self::Choice(_) => "выбор",
            Self::Series(_) => "серия",
        }
    }
}
