//! # amino-core
//!
//! Расчёт коэффициента различия аминокислотного скора (КРАС) и
//! биологической ценности (БЦ) сырья — Работа 16.
//!
//! Библиотека не зависит от GUI: [`model`] описывает данные, [`calc`]
//! реализует формулы (8)–(11), [`presets`] даёт готовые наборы сырья,
//! [`report`] формирует текстовый отчёт. Формулы и проверка — в SPEC.md
//! репозитория.

pub mod calc;
pub mod model;
pub mod presets;
pub mod report;

pub use calc::calculate;
pub use model::{AcEntry, AminoAcid, CalcError, CalcResult, Input, ALL_AC};
pub use presets::{presets, Preset};
pub use report::format_report;
