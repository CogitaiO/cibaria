//! Манифест рабочей папки и операции с её каталогами.

use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use bread_core::{default_model, store};
use serde::{Deserialize, Serialize};

use crate::document::Calculation;
use crate::fsutil::{read_limited, write_atomic};

pub const WORKSPACE_FORMAT: &str = "cibaria-workspace";
pub const MANIFEST_VERSION: u32 = 2;
pub const MIN_MANIFEST_VERSION: u32 = 1;
pub const MANIFEST_FILE: &str = "cibaria-workspace.json";
pub const CALCULATIONS_DIR: &str = "calculations";
pub const MODELS_DIR: &str = "models";
pub const REPORTS_DIR: &str = "reports";
pub const MODEL_FILE: &str = "current.cibaria";

const MAX_MANIFEST_SIZE: u64 = 1 << 20;
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DocumentKind {
    Amino,
    Bread,
    Lab,
}

impl DocumentKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Amino => "amino",
            Self::Bread => "bread",
            Self::Lab => "lab",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Amino => "КРАС и БЦ",
            Self::Bread => "BreadCalc",
            Self::Lab => "Анализ сырья",
        }
    }

    fn prefix(self) -> &'static str {
        self.as_str()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DocumentEntry {
    pub id: String,
    pub kind: DocumentKind,
    pub title: String,
    pub file: String,
    #[serde(default)]
    pub created_at: u64,
    #[serde(default)]
    pub updated_at: u64,
}

impl DocumentEntry {
    pub fn new(kind: DocumentKind, title: impl Into<String>) -> Self {
        let id = new_id();
        let now = now_secs();
        Self {
            file: format!("{CALCULATIONS_DIR}/{}-{id}.json", kind.prefix()),
            id,
            kind,
            title: title.into(),
            created_at: now,
            updated_at: now,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub format: String,
    pub version: u32,
    pub name: String,
    pub documents: Vec<DocumentEntry>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub created_at: u64,
    #[serde(default)]
    pub updated_at: u64,
}

impl Manifest {
    pub fn new(name: impl Into<String>) -> Self {
        let now = now_secs();
        Self {
            format: WORKSPACE_FORMAT.to_string(),
            version: MIN_MANIFEST_VERSION,
            name: name.into(),
            documents: Vec::new(),
            model: Some(format!("{MODELS_DIR}/{MODEL_FILE}")),
            created_at: now,
            updated_at: now,
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.format != WORKSPACE_FORMAT {
            return Err("это не манифест Cibaria".into());
        }
        if self.version < MIN_MANIFEST_VERSION || self.version > MANIFEST_VERSION {
            return Err(format!(
                "неподдерживаемая версия рабочей папки: {}",
                self.version
            ));
        }
        if self.version == MIN_MANIFEST_VERSION
            && self
                .documents
                .iter()
                .any(|entry| entry.kind == DocumentKind::Lab)
        {
            return Err("лабораторный расчёт требует версии рабочей папки 2".into());
        }
        if self.name.trim().is_empty() {
            return Err("у рабочей папки нет названия".into());
        }
        let mut ids = std::collections::HashSet::new();
        for entry in &self.documents {
            if entry.id.trim().is_empty() || !ids.insert(entry.id.clone()) {
                return Err("в манифесте повторяются или пусты id расчётов".into());
            }
            safe_relative(&entry.file)?;
        }
        if let Some(model) = &self.model {
            safe_relative(model)?;
        }
        Ok(())
    }

    pub fn read(path: &Path) -> Result<Self, String> {
        let data = read_limited(path, MAX_MANIFEST_SIZE)?;
        let manifest: Self = serde_json::from_slice(&data).map_err(|e| {
            format!(
                "не удалось прочитать рабочую папку «{}»: {e}",
                path.display()
            )
        })?;
        manifest.validate()?;
        Ok(manifest)
    }

    /// Версия, которая будет записана: 2 при наличии лабораторных работ,
    /// иначе 1. Версия 1 с Lab недопустима.
    pub fn effective_version(&self) -> u32 {
        if self
            .documents
            .iter()
            .any(|entry| entry.kind == DocumentKind::Lab)
        {
            2
        } else {
            1
        }
    }

    pub fn write(&self, path: &Path) -> Result<(), String> {
        let mut manifest = self.clone();
        manifest.version = manifest.effective_version();
        manifest.validate()?;
        let data = serde_json::to_vec_pretty(&manifest)
            .map_err(|e| format!("не удалось подготовить манифест: {e}"))?;
        write_atomic(path, &data)
    }
}

/// Открытая рабочая папка. Манифест остаётся в памяти, запись — явная.
#[derive(Clone, Debug)]
pub struct Workspace {
    pub root: PathBuf,
    pub manifest: Manifest,
}

impl Workspace {
    /// Создаёт новую папку. Если `allow_existing`, непустой каталог
    /// разрешён, но файлы в нём не удаляются.
    pub fn init(root: &Path, name: &str, allow_existing: bool) -> Result<Self, String> {
        if root.join(MANIFEST_FILE).exists() {
            return Err("папка уже инициализирована как рабочая".into());
        }
        if root.exists() && !allow_existing && !dir_is_empty(root)? {
            return Err("папка не пуста; подтвердите инициализацию".into());
        }
        fs::create_dir_all(root)
            .map_err(|e| format!("не удалось создать «{}»: {e}", root.display()))?;
        for dir in [CALCULATIONS_DIR, MODELS_DIR, REPORTS_DIR] {
            fs::create_dir_all(root.join(dir))
                .map_err(|e| format!("не удалось создать «{}»: {e}", dir))?;
        }

        let name = if name.trim().is_empty() {
            root.file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("Рабочая папка")
                .to_string()
        } else {
            name.trim().to_string()
        };
        let mut workspace = Self {
            root: root.to_path_buf(),
            manifest: Manifest::new(name),
        };
        workspace.save_manifest()?;

        let model_path = workspace.model_path()?;
        if !model_path.exists() {
            store::save(&model_path, &default_model())?;
        }
        Ok(workspace)
    }

    pub fn open(root: &Path) -> Result<Self, String> {
        if !root.is_dir() {
            return Err(format!("папка «{}» не найдена", root.display()));
        }
        let manifest = Manifest::read(&root.join(MANIFEST_FILE))?;
        Ok(Self {
            root: root.to_path_buf(),
            manifest,
        })
    }

    pub fn manifest_path(&self) -> PathBuf {
        self.root.join(MANIFEST_FILE)
    }

    pub fn model_path(&self) -> Result<PathBuf, String> {
        let relative = self
            .manifest
            .model
            .clone()
            .unwrap_or_else(|| format!("{MODELS_DIR}/{MODEL_FILE}"));
        safe_join(&self.root, &relative)
    }

    pub fn document_path(&self, entry: &DocumentEntry) -> Result<PathBuf, String> {
        safe_join(&self.root, &entry.file)
    }

    pub fn read_document(&self, entry: &DocumentEntry) -> Result<Calculation, String> {
        Calculation::read(entry.kind, &self.document_path(entry)?)
    }

    pub fn write_document(
        &self,
        entry: &DocumentEntry,
        document: &Calculation,
    ) -> Result<(), String> {
        document.write(&self.document_path(entry)?)
    }

    pub fn add_document(&mut self, entry: DocumentEntry) -> Result<(), String> {
        self.manifest.documents.push(entry);
        self.manifest.updated_at = now_secs();
        self.save_manifest()
    }

    pub fn save_manifest(&mut self) -> Result<(), String> {
        self.manifest.version = self.manifest.effective_version();
        self.manifest.write(&self.manifest_path())
    }

    pub fn calculations_dir(&self) -> PathBuf {
        self.root.join(CALCULATIONS_DIR)
    }

    pub fn reports_dir(&self) -> PathBuf {
        self.root.join(REPORTS_DIR)
    }
}

pub fn has_manifest(root: &Path) -> bool {
    root.join(MANIFEST_FILE).is_file()
}

pub fn dir_is_empty(root: &Path) -> Result<bool, String> {
    let mut entries = fs::read_dir(root)
        .map_err(|e| format!("не удалось прочитать «{}»: {e}", root.display()))?;
    Ok(entries.next().is_none())
}

pub fn safe_join(root: &Path, relative: &str) -> Result<PathBuf, String> {
    let relative = Path::new(relative);
    if relative.as_os_str().is_empty() {
        return Err("пустой путь в манифесте".into());
    }
    let mut out = root.to_path_buf();
    for component in relative.components() {
        match component {
            Component::Normal(part) => out.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(format!("недопустимый путь в манифесте: {relative:?}"));
            }
        }
    }
    Ok(out)
}

fn safe_relative(relative: &str) -> Result<(), String> {
    let path = Path::new(relative);
    if path.as_os_str().is_empty() {
        return Err("пустой путь в манифесте".into());
    }
    for component in path.components() {
        match component {
            Component::Normal(_) | Component::CurDir => {}
            _ => return Err(format!("недопустимый путь в манифесте: {relative:?}")),
        }
    }
    Ok(())
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs())
}

fn new_id() -> String {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_millis());
    let counter = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    format!("{millis:x}-{counter:x}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::MAX_DOCUMENT_SIZE;
    use crate::AminoDocument;
    use amino_core::Input;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("cibaria-workspace-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn amino_doc() -> AminoDocument {
        AminoDocument::from_input(&Input {
            name: "Горох".into(),
            protein_per_100g: 20.5,
            amounts_mg_per_100g: [1010.0, 1090.0, 1650.0, 1550.0, 455.0, 840.0, 260.0, 1700.0],
        })
    }

    #[test]
    fn init_and_reopen_workspace() {
        let dir = temp_dir("init");
        let mut workspace = Workspace::init(&dir, "Работа 16", true).unwrap();
        let entry = DocumentEntry::new(DocumentKind::Amino, "Горох");
        workspace
            .write_document(&entry, &Calculation::Amino(amino_doc()))
            .unwrap();
        workspace.add_document(entry.clone()).unwrap();

        let reopened = Workspace::open(&dir).unwrap();
        assert_eq!(reopened.manifest.name, "Работа 16");
        assert_eq!(reopened.manifest.documents.len(), 1);
        let document = reopened.read_document(&entry).unwrap();
        assert_eq!(document.title(), "Горох");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn rejects_missing_or_unsafe_manifest_paths() {
        assert!(safe_join(Path::new("/tmp/work"), "../secret").is_err());
        assert!(safe_join(Path::new("/tmp/work"), "/etc/passwd").is_err());
        assert!(safe_join(Path::new("/tmp/work"), "calculations/a.json").is_ok());

        let mut manifest = Manifest::new("Тест");
        manifest.documents.push(DocumentEntry {
            id: "1".into(),
            kind: DocumentKind::Amino,
            title: "x".into(),
            file: "../outside.json".into(),
            created_at: 0,
            updated_at: 0,
        });
        assert!(manifest.validate().is_err());
    }

    #[test]
    fn non_empty_folder_requires_confirmation() {
        let dir = temp_dir("nonempty");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("чужой.txt"), "data").unwrap();
        assert!(Workspace::init(&dir, "Тест", false).is_err());
        let workspace = Workspace::init(&dir, "Тест", true).unwrap();
        assert!(workspace.manifest_path().exists());
        assert!(dir.join("чужой.txt").exists());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn unicode_and_spaces_in_path_work() {
        let base = temp_dir("unicode");
        let dir = base.join("Работа 16 — горох");
        let workspace = Workspace::init(&dir, "Работа 16 — горох", true).unwrap();
        assert_eq!(workspace.manifest.name, "Работа 16 — горох");
        assert!(dir.join(MANIFEST_FILE).exists());
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn document_file_size_limit_is_enforced() {
        let dir = temp_dir("size");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("big.json");
        fs::write(&path, vec![b' '; (MAX_DOCUMENT_SIZE + 1) as usize]).unwrap();
        assert!(AminoDocument::read(&path).is_err());
        let _ = fs::remove_dir_all(dir);
    }
}

#[cfg(test)]
mod lab_manifest_tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "cibaria-workspace-lab-manifest-{tag}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn document_kind_lab_serde_and_prefix() {
        assert_eq!(
            serde_json::to_string(&DocumentKind::Lab).unwrap(),
            "\"lab\""
        );
        assert_eq!(DocumentKind::Lab.as_str(), "lab");
        assert_eq!(DocumentKind::Lab.label(), "Анализ сырья");
        let entry = DocumentEntry::new(DocumentKind::Lab, "Образец 1");
        assert!(entry.file.starts_with("calculations/lab-"));
    }

    #[test]
    fn new_manifest_is_version_one() {
        let manifest = Manifest::new("Папка");
        assert_eq!(manifest.version, MIN_MANIFEST_VERSION);
        assert_eq!(manifest.effective_version(), 1);
        assert!(manifest.validate().is_ok());
    }

    #[test]
    fn version_one_with_lab_is_rejected() {
        let mut manifest = Manifest::new("Папка");
        manifest.version = 1;
        manifest
            .documents
            .push(DocumentEntry::new(DocumentKind::Lab, "Образец"));
        assert!(manifest.validate().is_err());
    }

    #[test]
    fn version_two_with_lab_roundtrips() {
        let dir = temp_dir("v2");
        let path = dir.join(MANIFEST_FILE);
        let mut manifest = Manifest::new("Папка");
        manifest.version = 2;
        manifest
            .documents
            .push(DocumentEntry::new(DocumentKind::Lab, "Образец"));
        manifest.write(&path).unwrap();

        let back = Manifest::read(&path).unwrap();
        assert_eq!(back.version, 2);
        assert_eq!(back.documents[0].kind, DocumentKind::Lab);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn version_two_without_lab_writes_as_version_one() {
        let dir = temp_dir("downgrade");
        let path = dir.join(MANIFEST_FILE);
        let mut manifest = Manifest::new("Папка");
        manifest.version = 2;
        manifest
            .documents
            .push(DocumentEntry::new(DocumentKind::Amino, "Сырьё"));
        manifest.write(&path).unwrap();

        let back = Manifest::read(&path).unwrap();
        assert_eq!(back.version, 1);
        assert_eq!(back.effective_version(), 1);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn saved_manifest_upgrades_and_downgrades_by_lab_presence() {
        let dir = temp_dir("save");
        let mut workspace = Workspace::init(&dir, "Папка", true).unwrap();
        assert_eq!(workspace.manifest.version, 1);

        let lab = DocumentEntry::new(DocumentKind::Lab, "Образец");
        workspace.add_document(lab.clone()).unwrap();
        let reopened = Manifest::read(&workspace.manifest_path()).unwrap();
        assert_eq!(reopened.version, 2);

        workspace
            .manifest
            .documents
            .retain(|entry| entry.id != lab.id);
        workspace.save_manifest().unwrap();
        let reopened = Manifest::read(&workspace.manifest_path()).unwrap();
        assert_eq!(reopened.version, 1);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn version_one_with_lab_cannot_be_read() {
        let dir = temp_dir("read-v1-lab");
        let path = dir.join(MANIFEST_FILE);
        let mut manifest = Manifest::new("Папка");
        manifest.version = 1;
        manifest
            .documents
            .push(DocumentEntry::new(DocumentKind::Lab, "Образец"));
        let data = serde_json::to_vec_pretty(&manifest).unwrap();
        fs::write(&path, data).unwrap();
        assert!(Manifest::read(&path).is_err());
        let _ = fs::remove_dir_all(dir);
    }
}
