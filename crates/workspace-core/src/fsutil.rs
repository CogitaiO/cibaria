//! Общие операции с файлами: ограниченное чтение и атомарная запись.

use std::fs;
use std::io::Write;
use std::path::Path;

pub fn read_limited(path: &Path, max: u64) -> Result<Vec<u8>, String> {
    let data = fs::read(path).map_err(|e| format!("не удалось прочитать «{}»: {e}", path.display()))?;
    if data.len() as u64 > max {
        return Err(format!("файл «{}» слишком велик", path.display()));
    }
    Ok(data)
}

/// Пишет файл через временный файл, сохраняя предыдущую версию в `.bak`.
pub fn write_atomic(path: &Path, data: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("не удалось создать «{}»: {e}", parent.display()))?;
        }
    }
    if path.exists() {
        let backup = format!("{}.bak", path.display());
        let _ = fs::copy(path, &backup);
    }

    let tmp = format!("{}.tmp-{}", path.display(), std::process::id());
    let mut file = fs::File::create(&tmp)
        .map_err(|e| format!("не удалось создать «{}»: {e}", tmp))?;
    file.write_all(data)
        .map_err(|e| format!("не удалось записать «{}»: {e}", tmp))?;
    file.sync_all()
        .map_err(|e| format!("не удалось завершить запись «{}»: {e}", tmp))?;
    drop(file);

    #[cfg(windows)]
    if path.exists() {
        let _ = fs::remove_file(path);
    }
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("не удалось сохранить «{}»: {e}", path.display())
    })
}
