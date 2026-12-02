//! Документы расчётов внутри рабочей папки.
//!
//! BreadCalc остаётся в существующем JSON-формате рецептуры, совместимом
//! с Go-версией. Для КРАС/БЦ используется отдельный версионированный JSON.

use std::fs::File;
use std::path::Path;

use amino_core::Input;
use bread_core::Document as BreadDocument;
use serde::{Deserialize, Serialize};

use crate::fsutil::{read_limited, write_atomic};
use crate::lab::LabDocument;
use crate::manifest::DocumentKind;

pub const DOCUMENT_VERSION: u32 = 1;
pub const MAX_DOCUMENT_SIZE: u64 = 4 << 20;

/// Входные данные КРАС/БЦ в формате рабочей папки.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AminoDocument {
    pub version: u32,
    pub name: String,
    pub protein_per_100g: f64,
    pub amounts_mg_per_100g: [f64; 8],
}

impl AminoDocument {
    pub fn from_input(input: &Input) -> Self {
        Self {
            version: DOCUMENT_VERSION,
            name: input.name.clone(),
            protein_per_100g: input.protein_per_100g,
            amounts_mg_per_100g: input.amounts_mg_per_100g,
        }
    }

    pub fn to_input(&self) -> Input {
        Input {
            name: self.name.clone(),
            protein_per_100g: self.protein_per_100g,
            amounts_mg_per_100g: self.amounts_mg_per_100g,
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.version != DOCUMENT_VERSION {
            return Err(format!("неподдерживаемая версия расчёта: {}", self.version));
        }
        if self.name.trim().is_empty() {
            return Err("в расчёте отсутствует название сырья".into());
        }
        if !self.protein_per_100g.is_finite() || self.protein_per_100g <= 0.0 {
            return Err("содержание белка должно быть больше нуля".into());
        }
        if self
            .amounts_mg_per_100g
            .iter()
            .any(|v| !v.is_finite() || *v < 0.0)
        {
            return Err("содержание аминокислот должно быть неотрицательным".into());
        }
        Ok(())
    }

    pub fn read(path: &Path) -> Result<Self, String> {
        let data = read_limited(path, MAX_DOCUMENT_SIZE)?;
        let document: Self = serde_json::from_slice(&data)
            .map_err(|e| format!("не удалось прочитать расчёт «{}»: {e}", path.display()))?;
        document.validate()?;
        Ok(document)
    }

    pub fn write(&self, path: &Path) -> Result<(), String> {
        self.validate()?;
        let data = serde_json::to_vec_pretty(self)
            .map_err(|e| format!("не удалось подготовить расчёт: {e}"))?;
        write_atomic(path, &data)
    }
}

/// Документ любого поддерживаемого режима.
#[derive(Clone, Debug, PartialEq)]
pub enum Calculation {
    Amino(AminoDocument),
    Bread(BreadDocument),
    Lab(LabDocument),
}

impl Calculation {
    pub fn read(kind: DocumentKind, path: &Path) -> Result<Self, String> {
        match kind {
            DocumentKind::Amino => Ok(Self::Amino(AminoDocument::read(path)?)),
            DocumentKind::Bread => {
                let file = File::open(path).map_err(|e| {
                    format!("не удалось открыть рецептуру «{}»: {e}", path.display())
                })?;
                let document = BreadDocument::read(file)?;
                Ok(Self::Bread(document))
            }
            DocumentKind::Lab => Ok(Self::Lab(LabDocument::read(path)?)),
        }
    }

    pub fn write(&self, path: &Path) -> Result<(), String> {
        match self {
            Self::Amino(document) => document.write(path),
            Self::Bread(document) => {
                document.validate()?;
                let mut data = Vec::new();
                document.write(&mut data)?;
                write_atomic(path, &data)
            }
            Self::Lab(document) => document.write(path),
        }
    }

    pub fn title(&self) -> &str {
        match self {
            Self::Amino(document) => &document.name,
            Self::Bread(document) => &document.name,
            Self::Lab(document) => &document.name,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "cibaria-workspace-doc-{tag}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn input() -> Input {
        Input {
            name: "Горох".into(),
            protein_per_100g: 20.5,
            amounts_mg_per_100g: [1010.0, 1090.0, 1650.0, 1550.0, 455.0, 840.0, 260.0, 1700.0],
        }
    }

    #[test]
    fn amino_document_roundtrip() {
        let dir = temp_dir("amino");
        let path = dir.join("amino.json");
        let document = AminoDocument::from_input(&input());
        document.write(&path).unwrap();
        let back = AminoDocument::read(&path).unwrap();
        assert_eq!(back, document);
        assert_eq!(back.to_input(), input());
        assert!(!dir.join("amino.json.bak").exists());
    }

    #[test]
    fn amino_document_rejects_bad_values() {
        let mut document = AminoDocument::from_input(&input());
        document.name.clear();
        assert!(document.validate().is_err());
        document.name = "Горох".into();
        document.protein_per_100g = 0.0;
        assert!(document.validate().is_err());
        document.protein_per_100g = 20.5;
        document.amounts_mg_per_100g[0] = -1.0;
        assert!(document.validate().is_err());
    }

    #[test]
    fn calculation_reads_by_kind() {
        let dir = temp_dir("calc");
        let path = dir.join("amino.json");
        let document = AminoDocument::from_input(&input());
        Calculation::Amino(document.clone()).write(&path).unwrap();
        let back = Calculation::read(DocumentKind::Amino, &path).unwrap();
        assert_eq!(back.title(), "Горох");
        assert!(matches!(back, Calculation::Amino(_)));
        let _ = std::fs::remove_dir_all(dir);
    }
}
