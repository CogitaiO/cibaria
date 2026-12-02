//! Формат рабочей папки Cibaria.
//!
//! Папка — обычный каталог с манифестом и отдельными файлами расчётов.
//! Здесь нет UI и расчётной логики: только схема, проверки и аккуратная
//! запись на диск.

mod document;
mod fsutil;
mod lab;
mod manifest;

pub use document::{AminoDocument, Calculation, DOCUMENT_VERSION, MAX_DOCUMENT_SIZE};
pub use lab::{LabDocument, LabSeriesRow, LabValue};
pub use manifest::{
    dir_is_empty, has_manifest, safe_join, DocumentEntry, DocumentKind, Manifest, Workspace,
    CALCULATIONS_DIR, MANIFEST_FILE, MANIFEST_VERSION, MIN_MANIFEST_VERSION, MODELS_DIR,
    REPORTS_DIR, WORKSPACE_FORMAT,
};
