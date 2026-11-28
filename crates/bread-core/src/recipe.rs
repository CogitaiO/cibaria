//! Рецептуры BreadCalc: сырьё, документы JSON и готовые пресеты.
//! Порт `recipe/` (ingredient.go, recipe.go, document.go).

use std::collections::HashMap;
use std::io::Read;

use serde::{Deserialize, Serialize};

/// Сырьё рецептуры: наименование, масса (кг) и влажность (%).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ingredient {
    pub name: String,
    pub mass: f64,
    pub moisture: f64,
}

/// Суммарная масса сырья и Σ(масса·влажность).
pub fn aggregates(recipe: &[Ingredient]) -> (f64, f64) {
    let mut mc = 0.0;
    let mut sum_mw = 0.0;
    for ing in recipe {
        mc += ing.mass;
        sum_mw += ing.mass * ing.moisture;
    }
    (mc, sum_mw)
}

/// Готовая рецептура. `overrides` меняют значения параметров модели
/// (по имени), `groups` включают группы формул (например, «Сухарики»).
#[derive(Clone, Debug)]
pub struct Preset {
    pub name: &'static str,
    pub desc: &'static str,
    pub recipe: Vec<Ingredient>,
    pub overrides: HashMap<String, f64>,
    pub groups: HashMap<String, bool>,
}

fn ing(name: &str, mass: f64, moisture: f64) -> Ingredient {
    Ingredient { name: name.to_string(), mass, moisture }
}

/// Все пресеты в порядке вывода в UI.
pub fn presets() -> Vec<Preset> {
    let ov = |wt: f64, wm: f64, razd: f64| {
        HashMap::from([
            ("Wt".to_string(), wt),
            ("Wm".to_string(), wm),
            ("GRazd".to_string(), razd),
        ])
    };
    let suh = || HashMap::from([("Сухарики".to_string(), true)]);
    vec![
        Preset {
            name: "Хлеб «Злаковик новый»",
            desc: "формовой, с расчётом сухариков (контрольный пример, стр. 14)",
            recipe: vec![
                ing("Дрожжи прессованные", 2.0, 75.0),
                ing("Соль пищевая", 1.5, 3.5),
                ing("Мука амарантовая 1 сорта", 6.0, 12.0),
                ing("Сухая клейковина", 4.5, 8.0),
                ing("Масло растительное", 2.0, 0.1),
                ing("Аскорбиновая кислота", 0.5, 0.1),
                ing("Закваска/добавка", 1.0, 5.0),
                ing("Пшеница 3-го класса", 94.0, 12.0),
                ing("Вода/прочее сырьё", 7.5, 5.0),
            ],
            overrides: ov(47.5, 14.5, 0.0),
            groups: suh(),
        },
        Preset {
            name: "Хлеб с томатной пастой",
            desc: "формовой, с расчётом сухариков",
            recipe: vec![
                ing("Пшеница 3-го класса «Памяти Коновалова»", 94.0, 12.0),
                ing("Мука амарантовая", 6.0, 12.0),
                ing("Дрожжи хлебопекарные прессованные", 2.0, 75.0),
                ing("Соль пищевая", 1.5, 3.5),
                ing("Изолят соевого белка", 7.5, 5.0),
                ing("Сухая пшеничная клейковина", 4.5, 8.0),
                ing("Аскорбиновая кислота", 0.5, 0.1),
                ing("Томатная паста", 15.0, 75.0),
                ing("Чеснок сушёный", 2.0, 8.0),
                ing("Базилик сушёный", 1.0, 12.0),
            ],
            overrides: ov(47.5, 14.5, 0.0),
            groups: suh(),
        },
        Preset {
            name: "Лепёшка «Майская»",
            desc: "подовая, вариант 1 (таблица 8)",
            recipe: vec![
                ing("Мука пшеничная хлебопекарная в/с", 100.0, 13.0),
                ing("Дрожжи хлебопекарные прессованные", 3.0, 75.0),
                ing("Соль пищевая", 1.8, 3.5),
                ing("Масло сливочное несоленое", 18.0, 16.0),
                ing("Сметана сухая", 2.37, 3.0),
            ],
            overrides: ov(36.5, 13.0, 0.6),
            groups: HashMap::new(),
        },
        Preset {
            name: "Лепёшка «Зерновая»",
            desc: "подовая, вариант 2 (таблица 8)",
            recipe: vec![
                ing("Мука пшеничная хлебопекарная в/с", 40.0, 13.0),
                ing("Сухое измельчённое биоактивированное зерно пшеницы", 60.0, 12.0),
                ing("Дрожжи хлебопекарные прессованные", 3.0, 75.0),
                ing("Соль пищевая", 1.8, 3.5),
                ing("Масло сливочное несоленое", 18.0, 16.0),
                ing("Сметана сухая", 2.37, 3.0),
            ],
            overrides: ov(37.5, 13.0, 0.6),
            groups: HashMap::new(),
        },
        Preset {
            name: "Лепёшка «Облепиховая»",
            desc: "подовая, вариант 3 (таблица 8)",
            recipe: vec![
                ing("Мука пшеничная хлебопекарная в/с", 100.0, 13.0),
                ing("Порошок из облепихи", 3.0, 4.0),
                ing("Дрожжи хлебопекарные прессованные", 3.0, 75.0),
                ing("Соль пищевая", 1.8, 3.5),
                ing("Масло сливочное несоленое", 18.0, 16.0),
                ing("Сметана сухая", 2.37, 3.0),
            ],
            overrides: ov(36.5, 13.0, 0.6),
            groups: HashMap::new(),
        },
    ]
}

/// Документ рецептуры: исходные данные расчёта; формулы хранятся отдельно.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Document {
    pub version: i32,
    pub name: String,
    pub ingredients: Vec<Ingredient>,
    pub parameters: HashMap<String, f64>,
    pub groups: HashMap<String, bool>,
}

pub const DOCUMENT_VERSION: i32 = 1;
const MAX_DOCUMENT_SIZE: u64 = 4 << 20;

impl Document {
    pub fn validate(&self) -> Result<(), String> {
        if self.version != DOCUMENT_VERSION {
            return Err(format!("неподдерживаемая версия рецептуры: {}", self.version));
        }
        if self.name.trim().is_empty() {
            return Err("в рецептуре отсутствуют обязательные данные".into());
        }
        for (i, item) in self.ingredients.iter().enumerate() {
            if item.name.trim().is_empty()
                || !item.mass.is_finite()
                || item.mass < 0.0
                || !item.moisture.is_finite()
                || item.moisture < 0.0
                || item.moisture > 100.0
            {
                return Err(format!("некорректное сырьё в строке {}", i + 1));
            }
        }
        for (id, value) in &self.parameters {
            if id.trim().is_empty() || !value.is_finite() {
                return Err(format!("некорректный параметр {id:?}"));
            }
        }
        for id in self.groups.keys() {
            if id.trim().is_empty() {
                return Err("некорректное имя группы".into());
            }
        }
        Ok(())
    }

    /// Читает рецептуру из JSON с проверкой размера, лишних полей и хвоста.
    pub fn read<R: Read>(mut r: R) -> Result<Document, String> {
        let mut data = Vec::new();
        r.by_ref()
            .take(MAX_DOCUMENT_SIZE + 1)
            .read_to_end(&mut data)
            .map_err(|e| format!("не удалось прочитать рецептуру: {e}"))?;
        if data.len() as u64 > MAX_DOCUMENT_SIZE {
            return Err("файл рецептуры слишком велик".into());
        }
        let doc: Document = serde_json::from_slice(&data)
            .map_err(|e| format!("не удалось прочитать рецептуру: {e}"))?;
        doc.validate()?;
        Ok(doc)
    }

    pub fn write<W: std::io::Write>(&self, mut w: W) -> Result<(), String> {
        self.validate()?;
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        if text.len() as u64 > MAX_DOCUMENT_SIZE {
            return Err("файл рецептуры слишком велик".into());
        }
        w.write_all(text.as_bytes())
            .map_err(|e| format!("не удалось записать рецептуру: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_aggregates_match_go_goldens() {
        let expect = [
            (119.0, 1434.0, 9),
            (134.0, 2581.8, 10),
            (125.17, 1826.41, 5),
            (125.17, 1766.41, 6),
            (128.17, 1838.41, 6),
        ];
        let ps = presets();
        assert_eq!(ps.len(), expect.len());
        for (p, (mc, sum, cnt)) in ps.iter().zip(expect) {
            let (a, b) = aggregates(&p.recipe);
            assert!((a - mc).abs() < 1e-9, "{}: m_c", p.name);
            assert!((b - sum).abs() < 1e-6, "{}: ΣmW", p.name);
            assert_eq!(p.recipe.len(), cnt, "{}: строк", p.name);
        }
    }

    #[test]
    fn document_roundtrip() {
        let d = Document {
            version: DOCUMENT_VERSION,
            name: "Хлеб".into(),
            ingredients: vec![Ingredient { name: "Мука".into(), mass: 2.5, moisture: 14.0 }],
            parameters: HashMap::from([("Wt".to_string(), 47.5)]),
            groups: HashMap::from([("Сухарики".to_string(), true)]),
        };
        let mut buf = Vec::new();
        d.write(&mut buf).unwrap();
        let got = Document::read(&buf[..]).unwrap();
        assert_eq!(got, d);
    }

    #[test]
    fn document_rejects_invalid() {
        let cases: &[&str] = &[
            "{}",
            r#"{"version":2,"name":"x","ingredients":[],"parameters":{},"groups":{}}"#,
            r#"{"version":1,"name":"x","ingredients":[{"name":"","mass":1,"moisture":0}],"parameters":{},"groups":{}}"#,
            r#"{"version":1,"name":"x","ingredients":[],"parameters":{},"groups":{},"extra":0}"#,
            r#"{"version":1,"name":"x","ingredients":[],"parameters":{},"groups":{}} {}"#,
        ];
        for data in cases {
            assert!(
                Document::read(data.as_bytes()).is_err(),
                "приняты некорректные данные: {data}"
            );
        }
    }
}
