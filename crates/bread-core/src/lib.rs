//! # bread-core
//!
//! Расчётное ядро BreadCalc — порт Go-проекта `bread_calc`:
//! выражение-движок ([`expr`]), модель параметров и формул ([`model`]),
//! текстовый формат модели ([`store`]), рецептуры ([`recipe`]) и отчёт
//! ([`report`]). GUI не требуется.

pub mod expr;
pub mod model;
pub mod recipe;
pub mod report;
pub mod store;

pub use expr::{format_number, Expr, SyntaxError};
pub use model::{CalcResult, Formula, Inputs, Model, Param, Problem, Step};
pub use recipe::{aggregates, presets, Document, Ingredient, Preset};
pub use report::{plain_report, printable_html};
pub use store::{default_model, load_or_create, model_path, save};
