//! Список недавних рабочих папок. Манифест папки остаётся источником истины.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

const FILE_NAME: &str = "workspaces.json";
const VERSION: u32 = 1;
const MAX_RECENT: usize = 12;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RecentWorkspace {
    pub path: String,
    pub name: String,
    #[serde(default)]
    pub documents: usize,
    #[serde(default)]
    pub last_opened: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RecentWorkspaces {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub entries: Vec<RecentWorkspace>,
}

impl RecentWorkspaces {
    pub fn load() -> Self {
        let Some(path) = config_path() else {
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
            Ok(mut recent) => {
                recent.version = VERSION;
                recent
            }
            Err(error) => {
                eprintln!("Cibaria: не удалось разобрать {}: {error}", path.display());
                Self::default()
            }
        }
    }

    pub fn touch(&mut self, path: &Path, name: &str, documents: usize) {
        self.insert(path, name, documents);
        if let Err(error) = self.save() {
            eprintln!("Cibaria: не удалось сохранить недавние папки: {error}");
        }
    }

    fn insert(&mut self, path: &Path, name: &str, documents: usize) {
        let key = path_key(path);
        self.entries.retain(|entry| path_key(Path::new(&entry.path)) != key);
        self.entries.insert(
            0,
            RecentWorkspace {
                path: path.to_string_lossy().into_owned(),
                name: name.to_string(),
                documents,
                last_opened: now_secs(),
            },
        );
        self.entries.truncate(MAX_RECENT);
        self.version = VERSION;
    }

    pub fn remove(&mut self, path: &Path) {
        let key = path_key(path);
        self.entries.retain(|entry| path_key(Path::new(&entry.path)) != key);
        if let Err(error) = self.save() {
            eprintln!("Cibaria: не удалось сохранить недавние папки: {error}");
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let path = config_path().ok_or_else(|| "Не найден каталог настроек".to_string())?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("Не удалось создать {}: {error}", parent.display()))?;
        }
        let data = serde_json::to_vec_pretty(self)
            .map_err(|error| format!("Не удалось подготовить список папок: {error}"))?;
        let tmp = format!("{}.tmp", path.display());
        fs::write(&tmp, &data)
            .map_err(|error| format!("Не удалось записать {}: {error}", path.display()))?;
        #[cfg(windows)]
        if path.exists() {
            let _ = fs::remove_file(&path);
        }
        fs::rename(&tmp, &path)
            .map_err(|error| format!("Не удалось сохранить {}: {error}", path.display()))
    }
}

fn config_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    Some(base.join("cibaria").join(FILE_NAME))
}

fn path_key(path: &Path) -> String {
    fs::canonicalize(path)
        .unwrap_or_else(|_| path.to_path_buf())
        .to_string_lossy()
        .into_owned()
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn touch_deduplicates_and_caps() {
        let mut recent = RecentWorkspaces::default();
        for index in 0..(MAX_RECENT + 3) {
            recent.insert(
                Path::new(&format!("/tmp/cibaria-recent-{index}")),
                &format!("Папка {index}"),
                index,
            );
        }
        assert_eq!(recent.entries.len(), MAX_RECENT);
        recent.insert(
            Path::new(&format!("/tmp/cibaria-recent-{}", MAX_RECENT + 2)),
            "Последняя",
            42,
        );
        assert_eq!(recent.entries[0].name, "Последняя");
        assert_eq!(
            recent
                .entries
                .iter()
                .filter(|entry| entry.name == "Последняя")
                .count(),
            1
        );
    }
}
