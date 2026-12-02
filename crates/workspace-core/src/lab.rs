//! Лабораторный документ рабочей папки: только входы, без результатов.
//!
//! Формат — `serde`-зеркало [`lab_core::Value`]. Нормы, шаги и отчёты
//! пересчитываются движком и в файл не попадают.

use std::collections::BTreeMap;
use std::path::Path;

use lab_core::{default_registry, Field, FieldKind, FieldSource, SeriesRow, Value, WorkInput};
use serde::{Deserialize, Serialize};

use crate::document::{DOCUMENT_VERSION, MAX_DOCUMENT_SIZE};
use crate::fsutil::{read_limited, write_atomic};

/// Строка серии в JSON: объект «колонка → число».
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct LabSeriesRow(pub BTreeMap<String, f64>);

impl LabSeriesRow {
    pub fn from_row(row: &SeriesRow) -> Self {
        Self(row.cells.clone())
    }

    pub fn to_row(&self) -> SeriesRow {
        SeriesRow {
            cells: self.0.clone(),
        }
    }
}

/// Значение лабораторного поля.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LabValue {
    Number(f64),
    Flag(bool),
    Choice(String),
    Series(Vec<LabSeriesRow>),
}

impl LabValue {
    pub fn from_value(value: &Value) -> Self {
        match value {
            Value::Number(value) => Self::Number(*value),
            Value::Flag(value) => Self::Flag(*value),
            Value::Choice(value) => Self::Choice(value.clone()),
            Value::Series(rows) => Self::Series(rows.iter().map(LabSeriesRow::from_row).collect()),
        }
    }

    pub fn to_value(&self) -> Value {
        match self {
            Self::Number(value) => Value::Number(*value),
            Self::Flag(value) => Value::Flag(*value),
            Self::Choice(value) => Value::Choice(value.clone()),
            Self::Series(rows) => Value::Series(rows.iter().map(LabSeriesRow::to_row).collect()),
        }
    }
}

/// Документ лабораторной работы.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LabDocument {
    pub version: u32,
    pub work: String,
    pub name: String,
    #[serde(default)]
    pub common: BTreeMap<String, LabValue>,
    #[serde(default)]
    pub blocks: BTreeMap<String, BTreeMap<String, LabValue>>,
}

impl LabDocument {
    pub fn new(work: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            version: DOCUMENT_VERSION,
            work: work.into(),
            name: name.into(),
            common: BTreeMap::new(),
            blocks: BTreeMap::new(),
        }
    }

    /// Схемная проверка: версия, работа, блоки, поля, типы и конечность чисел.
    /// Диапазоны и домены проверяет движок: черновик должен сохраняться.
    pub fn validate(&self) -> Result<(), String> {
        if self.version != DOCUMENT_VERSION {
            return Err(format!(
                "неподдерживаемая версия лабораторного расчёта: {}",
                self.version
            ));
        }
        if self.name.trim().is_empty() {
            return Err("в лабораторном расчёте отсутствует название образца".into());
        }
        let registry = default_registry();
        let work = registry
            .work(&self.work)
            .ok_or_else(|| format!("неизвестная лабораторная работа «{}»", self.work))?;

        for (field_id, value) in &self.common {
            let field = work
                .common_field(field_id)
                .ok_or_else(|| format!("неизвестное общее поле «{field_id}»"))?;
            if !matches!(field.source, FieldSource::Manual) {
                return Err(format!("общее поле «{field_id}» не является ручным вводом"));
            }
            validate_value(field, value)?;
        }

        for (block_id, fields) in &self.blocks {
            let block = work
                .block(block_id)
                .ok_or_else(|| format!("неизвестный блок «{block_id}»"))?;
            for (field_id, value) in fields {
                let field = block
                    .field(field_id)
                    .ok_or_else(|| format!("неизвестное поле «{field_id}» в блоке «{block_id}»"))?;
                if !matches!(field.source, FieldSource::Manual) {
                    return Err(format!(
                        "поле «{field_id}» блока «{block_id}» вычисляется и не может быть сохранено как вход"
                    ));
                }
                validate_value(field, value)?;
            }
        }
        Ok(())
    }

    pub fn to_work_input(&self) -> Result<WorkInput, String> {
        self.validate()?;
        let mut input = WorkInput::new();
        for (field, value) in &self.common {
            input.common.insert(field.clone(), value.to_value());
        }
        for (block, fields) in &self.blocks {
            let mut map = BTreeMap::new();
            for (field, value) in fields {
                map.insert(field.clone(), value.to_value());
            }
            input.blocks.insert(block.clone(), map);
        }
        Ok(input)
    }

    pub fn from_work_input(
        work: impl Into<String>,
        name: impl Into<String>,
        input: &WorkInput,
    ) -> Self {
        let mut document = Self::new(work, name);
        for (field, value) in &input.common {
            document
                .common
                .insert(field.clone(), LabValue::from_value(value));
        }
        for (block, fields) in &input.blocks {
            let map = fields
                .iter()
                .map(|(field, value)| (field.clone(), LabValue::from_value(value)))
                .collect();
            document.blocks.insert(block.clone(), map);
        }
        document
    }

    pub fn read(path: &Path) -> Result<Self, String> {
        let data = read_limited(path, MAX_DOCUMENT_SIZE)?;
        let document: Self = serde_json::from_slice(&data).map_err(|e| {
            format!(
                "не удалось прочитать лабораторный расчёт «{}»: {e}",
                path.display()
            )
        })?;
        document.validate()?;
        Ok(document)
    }

    pub fn write(&self, path: &Path) -> Result<(), String> {
        self.validate()?;
        let data = serde_json::to_vec_pretty(self)
            .map_err(|e| format!("не удалось подготовить лабораторный расчёт: {e}"))?;
        write_atomic(path, &data)
    }
}

fn validate_value(field: &Field, value: &LabValue) -> Result<(), String> {
    match (&field.kind, value) {
        (FieldKind::Number, LabValue::Number(number)) => {
            if !number.is_finite() {
                return Err(format!("поле «{}» должно быть конечным числом", field.id));
            }
            Ok(())
        }
        (FieldKind::Flag, LabValue::Flag(_)) => Ok(()),
        (FieldKind::Choice { options }, LabValue::Choice(choice)) => {
            if options.iter().any(|option| option.value == *choice) {
                Ok(())
            } else {
                Err(format!(
                    "поле «{}»: недопустимый вариант «{choice}»",
                    field.id
                ))
            }
        }
        (
            FieldKind::Series {
                columns, max_rows, ..
            },
            LabValue::Series(rows),
        ) => {
            if rows.len() > *max_rows {
                return Err(format!(
                    "поле «{}»: допустимо не больше {max_rows} строк",
                    field.id
                ));
            }
            for row in rows {
                for (column, value) in &row.0 {
                    if !columns.iter().any(|definition| definition.id == *column) {
                        return Err(format!(
                            "поле «{}»: неизвестная колонка «{column}»",
                            field.id
                        ));
                    }
                    if !value.is_finite() {
                        return Err(format!(
                            "поле «{}», колонка «{column}»: число должно быть конечным",
                            field.id
                        ));
                    }
                }
            }
            Ok(())
        }
        (kind, value) => Err(format!(
            "поле «{}»: ожидался тип «{}», получено «{}»",
            field.id,
            kind.name(),
            match value {
                LabValue::Number(_) => "число",
                LabValue::Flag(_) => "признак",
                LabValue::Choice(_) => "выбор",
                LabValue::Series(_) => "серия",
            }
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::DocumentKind;
    use crate::Calculation;
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "cibaria-workspace-lab-{tag}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn sample() -> LabDocument {
        let mut document = LabDocument::new("w2", "Образец 1");
        document
            .common
            .insert("d_wort".into(), LabValue::Number(1.02));
        document
            .common
            .insert("malt_type".into(), LabValue::Choice("fermented".into()));
        let mut row = BTreeMap::new();
        row.insert("m_empty".to_string(), 20.0);
        row.insert("m_before".to_string(), 25.0);
        row.insert("m_after".to_string(), 24.5);
        document.blocks.entry("w2.1".into()).or_default().insert(
            "weighings".into(),
            LabValue::Series(vec![LabSeriesRow(row)]),
        );
        document
            .blocks
            .entry("w2.2".into())
            .or_default()
            .insert("method".into(), LabValue::Choice("cold".into()));
        document
            .blocks
            .entry("w2.3".into())
            .or_default()
            .insert("V".into(), LabValue::Number(1.0));
        document
            .blocks
            .entry("w2.4".into())
            .or_default()
            .insert("V1".into(), LabValue::Number(1.0));
        document
            .blocks
            .entry("w2.4".into())
            .or_default()
            .insert("V2".into(), LabValue::Number(10.0));
        document
    }

    #[test]
    fn lab_document_roundtrip_keeps_only_inputs() {
        let dir = temp_dir("roundtrip");
        let path = dir.join("lab.json");
        let document = sample();
        document.write(&path).unwrap();
        let back = LabDocument::read(&path).unwrap();
        assert_eq!(back, document);

        let json = std::fs::read_to_string(&path).unwrap();
        assert!(json.contains("\"w2.1\""));
        assert!(json.contains("\"series\""));
        assert!(!json.contains("results"));
        assert!(!json.contains("norms"));
        assert!(!json.contains("steps"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn lab_document_rejects_unknown_work_block_and_field() {
        let mut document = sample();
        document.work = "w9".into();
        assert!(document.validate().is_err());

        let mut document = sample();
        document
            .blocks
            .entry("nope".into())
            .or_default()
            .insert("V".into(), LabValue::Number(1.0));
        assert!(document.validate().is_err());

        let mut document = sample();
        document
            .blocks
            .entry("w2.3".into())
            .or_default()
            .insert("nope".into(), LabValue::Number(1.0));
        assert!(document.validate().is_err());

        let mut document = sample();
        document.common.insert("nope".into(), LabValue::Number(1.0));
        assert!(document.validate().is_err());
    }

    #[test]
    fn lab_document_rejects_empty_name_and_bad_types() {
        let mut document = sample();
        document.name.clear();
        assert!(document.validate().is_err());

        let mut document = sample();
        document
            .common
            .insert("d_wort".into(), LabValue::Choice("1.02".into()));
        assert!(document.validate().is_err());

        let mut document = sample();
        document
            .common
            .insert("d_wort".into(), LabValue::Number(f64::NAN));
        assert!(document.validate().is_err());

        let mut document = sample();
        document
            .blocks
            .entry("w2.2".into())
            .or_default()
            .insert("W".into(), LabValue::Number(10.0));
        assert!(document.validate().is_err());
    }

    #[test]
    fn lab_document_converts_to_work_input() {
        let document = sample();
        let input = document.to_work_input().unwrap();
        assert_eq!(input.common.get("d_wort"), Some(&Value::Number(1.02)));
        assert_eq!(
            input.blocks.get("w2.2").unwrap().get("method"),
            Some(&Value::Choice("cold".into()))
        );
        let rows = input
            .blocks
            .get("w2.1")
            .unwrap()
            .get("weighings")
            .unwrap()
            .as_series()
            .unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].get("m_before"), Some(25.0));

        let back = LabDocument::from_work_input("w2", "Образец 1", &input);
        assert_eq!(back, document);
    }

    #[test]
    fn calculation_reads_lab_document() {
        let dir = temp_dir("calculation");
        let path = dir.join("lab.json");
        let document = sample();
        Calculation::Lab(document.clone()).write(&path).unwrap();
        let back = Calculation::read(DocumentKind::Lab, &path).unwrap();
        assert_eq!(back.title(), "Образец 1");
        assert!(matches!(back, Calculation::Lab(_)));
        let _ = std::fs::remove_dir_all(dir);
    }
}
