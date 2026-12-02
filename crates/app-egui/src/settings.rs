//! Пользовательские настройки Cibaria.
//!
//! Файл лежит рядом с рецептурами и списком недавних папок и сохраняется
//! атомарно. Новые поля получают `serde(default)`, поэтому старые настройки
//! читаются без миграции, а сохранение темы не затирает остальные параметры.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::theme::Theme;

const FILE_NAME: &str = "settings.json";
const VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default = "default_theme")]
    pub theme: String,
    /// Отключить декоративные переходы; спиннеры занятости остаются.
    #[serde(default)]
    pub reduce_motion: bool,
    /// Примеры состава в КРАС/БЦ свёрнуты пользователем.
    #[serde(default)]
    pub amino_examples_collapsed: bool,
    /// Примеры рецептур BreadCalc свёрнуты пользователем.
    #[serde(default)]
    pub bread_examples_collapsed: bool,
}

fn default_version() -> u32 {
    VERSION
}

fn default_theme() -> String {
    Theme::SoftDark.slug().to_string()
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: VERSION,
            theme: default_theme(),
            reduce_motion: false,
            amino_examples_collapsed: false,
            bread_examples_collapsed: false,
        }
    }
}

impl Settings {
    pub fn theme(&self) -> Theme {
        Theme::from_slug(&self.theme).unwrap_or(Theme::SoftDark)
    }
}

pub fn load() -> Settings {
    let Some(path) = path() else {
        return Settings::default();
    };
    match read_from(&path) {
        Ok(settings) => settings,
        Err(error) => {
            if path.exists() {
                eprintln!("Cibaria: настройки не прочитаны: {error}");
            }
            Settings::default()
        }
    }
}

pub fn save_theme(theme: Theme) {
    update(|settings| settings.theme = theme.slug().to_string());
}

pub fn save_reduce_motion(reduce: bool) {
    update(|settings| settings.reduce_motion = reduce);
}

pub fn save_amino_examples_collapsed(collapsed: bool) {
    update(|settings| settings.amino_examples_collapsed = collapsed);
}

pub fn save_bread_examples_collapsed(collapsed: bool) {
    update(|settings| settings.bread_examples_collapsed = collapsed);
}

fn update(mut update: impl FnMut(&mut Settings)) {
    let mut settings = load();
    update(&mut settings);
    settings.version = VERSION;
    if let Some(path) = path() {
        if let Err(error) = write_to(&path, &settings) {
            eprintln!("Cibaria: не удалось сохранить настройки: {error}");
        }
    }
}

fn read_from(path: &Path) -> Result<Settings, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("не удалось прочитать {}: {error}", path.display()))?;
    serde_json::from_str::<Settings>(&text)
        .map_err(|error| format!("не удалось разобрать {}: {error}", path.display()))
}

fn write_to(path: &Path, settings: &Settings) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("не удалось создать {}: {error}", parent.display()))?;
    }
    let data = serde_json::to_vec_pretty(settings)
        .map_err(|error| format!("не удалось подготовить настройки: {error}"))?;
    let tmp = format!("{}.tmp", path.display());
    fs::write(&tmp, data)
        .map_err(|error| format!("не удалось записать {}: {error}", path.display()))?;
    #[cfg(windows)]
    if path.exists() {
        let _ = fs::remove_file(path);
    }
    fs::rename(&tmp, path)
        .map_err(|error| format!("не удалось сохранить {}: {error}", path.display()))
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

    fn temp_path(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "cibaria-settings-{tag}-{}.json",
            std::process::id()
        ))
    }

    #[test]
    fn reduce_motion_survives_write_and_read() {
        let path = temp_path("motion");
        let mut settings = Settings::default();
        settings.reduce_motion = true;
        settings.theme = Theme::Warm.slug().to_string();
        write_to(&path, &settings).unwrap();
        let restored = read_from(&path).unwrap();
        assert!(restored.reduce_motion);
        assert_eq!(restored.theme(), Theme::Warm);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn old_settings_without_new_fields_still_load() {
        let path = temp_path("old");
        fs::write(&path, r#"{"version":1,"theme":"black"}"#).unwrap();
        let restored = read_from(&path).unwrap();
        assert_eq!(restored.theme(), Theme::Black);
        assert!(!restored.reduce_motion);
        assert!(!restored.amino_examples_collapsed);
        assert!(!restored.bread_examples_collapsed);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn light_warm_theme_survives_write_and_read() {
        let path = temp_path("light-warm");
        let mut settings = Settings::default();
        settings.theme = Theme::LightWarm.slug().to_string();
        write_to(&path, &settings).unwrap();
        let restored = read_from(&path).unwrap();
        assert_eq!(restored.theme(), Theme::LightWarm);
        assert_eq!(restored.version, VERSION, "версия настроек не меняется");
        let _ = fs::remove_file(path);
    }

    #[test]
    fn unknown_theme_keeps_soft_dark_default() {
        let path = temp_path("unknown-theme");
        fs::write(&path, r#"{"version":1,"theme":"sepia"}"#).unwrap();
        let restored = read_from(&path).unwrap();
        assert_eq!(restored.theme(), Theme::SoftDark);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn collapsed_examples_survive_write_and_read() {
        let path = temp_path("examples");
        let mut settings = Settings::default();
        settings.amino_examples_collapsed = true;
        settings.bread_examples_collapsed = true;
        write_to(&path, &settings).unwrap();
        let restored = read_from(&path).unwrap();
        assert!(restored.amino_examples_collapsed);
        assert!(restored.bread_examples_collapsed);
        let _ = fs::remove_file(path);
    }
}
