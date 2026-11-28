//! Пользовательские настройки Cibaria.
//!
//! Пока здесь только тема оформления. Файл лежит рядом с рецептурами и
//! списком недавних папок и сохраняется атомарно.

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::theme::Theme;

const FILE_NAME: &str = "settings.json";
const VERSION: u32 = 1;

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Settings {
    #[serde(default)]
    version: u32,
    #[serde(default)]
    theme: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: VERSION,
            theme: Theme::SoftDark.slug().to_string(),
        }
    }
}

pub fn load_theme() -> Theme {
    let Some(path) = path() else {
        return Theme::SoftDark;
    };
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Theme::SoftDark;
        }
        Err(error) => {
            eprintln!("Cibaria: не удалось прочитать {}: {error}", path.display());
            return Theme::SoftDark;
        }
    };
    let settings = serde_json::from_str::<Settings>(&text).unwrap_or_default();
    Theme::from_slug(&settings.theme).unwrap_or(Theme::SoftDark)
}

pub fn save_theme(theme: Theme) {
    let Some(path) = path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        if let Err(error) = fs::create_dir_all(parent) {
            eprintln!("Cibaria: не удалось создать {}: {error}", parent.display());
            return;
        }
    }
    let settings = Settings {
        version: VERSION,
        theme: theme.slug().to_string(),
    };
    let data = match serde_json::to_vec_pretty(&settings) {
        Ok(data) => data,
        Err(error) => {
            eprintln!("Cibaria: не удалось подготовить настройки: {error}");
            return;
        }
    };
    let tmp = format!("{}.tmp", path.display());
    if let Err(error) = fs::write(&tmp, data) {
        eprintln!("Cibaria: не удалось записать {}: {error}", path.display());
        return;
    }
    #[cfg(windows)]
    if path.exists() {
        let _ = fs::remove_file(&path);
    }
    if let Err(error) = fs::rename(&tmp, &path) {
        eprintln!("Cibaria: не удалось сохранить {}: {error}", path.display());
    }
}

fn path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    Some(base.join("cibaria").join(FILE_NAME))
}
