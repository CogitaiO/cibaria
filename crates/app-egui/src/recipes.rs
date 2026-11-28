//! Пользовательские рецептуры Cibaria.
//!
//! Встроенные примеры остаются в ядрах; здесь хранятся только рецептуры,
//! созданные пользователем. Файл `recipes.json` лежит в каталоге настроек
//! Cibaria и сохраняется атомарно.

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use amino_core::Input;
use bread_core::Ingredient;
use serde::{Deserialize, Serialize};

const FILE_NAME: &str = "recipes.json";
const VERSION: u32 = 1;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AminoRecipe {
    pub name: String,
    pub note: String,
    pub protein_per_100g: f64,
    pub amounts_mg_per_100g: [f64; 8],
}

impl AminoRecipe {
    pub fn from_input(name: String, note: String, input: &Input) -> Self {
        Self {
            name,
            note,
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
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BreadRecipe {
    pub name: String,
    pub desc: String,
    pub ingredients: Vec<Ingredient>,
    pub overrides: HashMap<String, f64>,
    pub groups: HashMap<String, bool>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UserRecipes {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub amino: Vec<AminoRecipe>,
    #[serde(default)]
    pub bread: Vec<BreadRecipe>,
}

impl Default for UserRecipes {
    fn default() -> Self {
        Self {
            version: VERSION,
            amino: Vec::new(),
            bread: Vec::new(),
        }
    }
}

impl UserRecipes {
    pub fn load() -> Self {
        let Some(path) = path() else {
            return Self::default();
        };
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Self::default();
            }
            Err(error) => {
                eprintln!("Cibaria: не удалось прочитать {}: {error}", path.display());
                return Self::default();
            }
        };
        match serde_json::from_str::<Self>(&text) {
            Ok(mut recipes) => {
                if recipes.version == 0 {
                    recipes.version = VERSION;
                }
                recipes
            }
            Err(error) => {
                eprintln!("Cibaria: не удалось разобрать {}: {error}", path.display());
                Self::default()
            }
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let path = path().ok_or_else(|| "Не найден каталог настроек".to_string())?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("Не удалось создать {}: {error}", parent.display()))?;
        }
        if let Ok(old) = fs::read(&path) {
            let _ = fs::write(format!("{}.bak", path.display()), old);
        }
        let data = serde_json::to_vec_pretty(self)
            .map_err(|error| format!("Не удалось подготовить рецептуры: {error}"))?;
        let tmp = format!("{}.tmp", path.display());
        fs::write(&tmp, data)
            .map_err(|error| format!("Не удалось записать {}: {error}", path.display()))?;
        fs::rename(&tmp, &path)
            .map_err(|error| format!("Не удалось сохранить {}: {error}", path.display()))
    }

    pub fn add_amino(&mut self, recipe: AminoRecipe) -> Result<(), String> {
        self.amino.push(recipe);
        self.save()
    }

    pub fn add_bread(&mut self, recipe: BreadRecipe) -> Result<(), String> {
        self.bread.push(recipe);
        self.save()
    }

    pub fn remove_amino(&mut self, index: usize) -> Result<(), String> {
        if index < self.amino.len() {
            self.amino.remove(index);
        }
        self.save()
    }

    pub fn remove_bread(&mut self, index: usize) -> Result<(), String> {
        if index < self.bread.len() {
            self.bread.remove(index);
        }
        self.save()
    }
}

fn path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    Some(base.join("cibaria").join(FILE_NAME))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recipes_roundtrip_through_json() {
        let recipes = UserRecipes {
            version: VERSION,
            amino: vec![AminoRecipe {
                name: "Горох".into(),
                note: "пример".into(),
                protein_per_100g: 20.5,
                amounts_mg_per_100g: [1010.0, 1090.0, 1650.0, 1550.0, 455.0, 840.0, 260.0, 1700.0],
            }],
            bread: vec![BreadRecipe {
                name: "Мой хлеб".into(),
                desc: "моя рецептура".into(),
                ingredients: vec![Ingredient {
                    name: "Мука".into(),
                    mass: 100.0,
                    moisture: 13.0,
                }],
                overrides: HashMap::from([("Wt".into(), 47.5)]),
                groups: HashMap::new(),
            }],
        };
        let text = serde_json::to_string(&recipes).expect("сериализация");
        let back: UserRecipes = serde_json::from_str(&text).expect("разбор");
        assert_eq!(back.amino.len(), 1);
        assert_eq!(back.bread.len(), 1);
        assert_eq!(back.amino[0].name, "Горох");
        assert_eq!(back.bread[0].name, "Мой хлеб");
    }
}
