//! Файловый диалог и запись выполняются вне потока интерфейса.

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{SystemTime, UNIX_EPOCH};

use bread_core::{store, Model};
use eframe::egui;

type DialogResult<T> = Result<Option<T>, String>;

pub struct FileTask<T>(Receiver<DialogResult<T>>);

impl<T: Send + 'static> FileTask<T> {
    pub fn spawn(
        ctx: &egui::Context,
        job: impl FnOnce() -> DialogResult<T> + Send + 'static,
    ) -> Result<Self, String> {
        let ctx = ctx.clone();
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("file-dialog".into())
            .spawn(move || {
                let _ = tx.send(job());
                ctx.request_repaint();
            })
            .map_err(|error| format!("Не удалось запустить файловый диалог: {error}"))?;
        Ok(Self(rx))
    }

    pub fn take_finished(task: &mut Option<Self>) -> Option<DialogResult<T>> {
        let outcome = match task.as_ref()?.0.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Err("Файловая операция прервалась".into()),
        };
        *task = None;
        Some(outcome)
    }
}

#[derive(Clone, Copy)]
pub enum Format {
    Text,
    Html,
    Json,
    Model,
}

impl Format {
    fn extension(self) -> &'static str {
        match self {
            Self::Text => "txt",
            Self::Html => "html",
            Self::Json => "json",
            Self::Model => "cibaria",
        }
    }

    fn dialog(self) -> rfd::FileDialog {
        let description = match self {
            Self::Text => "Текстовый отчёт",
            Self::Html => "HTML-отчёт",
            Self::Json => "Рецептура",
            Self::Model => "Модель Cibaria",
        };
        rfd::FileDialog::new().add_filter(description, &[self.extension()])
    }

    /// Сохраняет модель формул с резервной копией `.bak`.
    pub fn save_model(self, prefix: &str, model: &Model) -> DialogResult<PathBuf> {
        let Some(path) = self
            .dialog()
            .set_file_name(format!("{prefix}.{}", self.extension()))
            .save_file()
        else {
            return Ok(None);
        };
        store::save(&path, model)
            .map_err(|error| format!("Не удалось сохранить «{}»: {error}", path.display()))?;
        Ok(Some(path))
    }

    /// Открывает модель формул Cibaria. Старые `.txt` тоже принимаются.
    pub fn open_model(self) -> DialogResult<Model> {
        let Some(path) = self
            .dialog()
            .add_filter("Старая модель", &["txt"])
            .pick_file()
        else {
            return Ok(None);
        };
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("Не удалось открыть «{}»: {error}", path.display()))?;
        store::parse(&text)
            .map(Some)
            .map_err(|error| format!("{}: {error}", path.display()))
    }

    pub fn save(self, prefix: &str, bytes: impl AsRef<[u8]>) -> DialogResult<PathBuf> {
        let name = format!("{prefix}_{}.{}", timestamp(), self.extension());
        let Some(path) = self.dialog().set_file_name(name).save_file() else {
            return Ok(None);
        };
        write_atomic(&path, bytes.as_ref())
            .map_err(|error| format!("Не удалось сохранить «{}»: {error}", path.display()))?;
        Ok(Some(path))
    }
}

fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let directory = path
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut file = tempfile::NamedTempFile::new_in(directory)?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    file.persist(path).map_err(|error| error.error)?;
    Ok(())
}

fn timestamp() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs() as i64);
    let (days, time) = (seconds.div_euclid(86_400), seconds.rem_euclid(86_400));
    // Дни от начала эпохи → дата в календаре UTC.
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 { shifted_month + 3 } else { shifted_month - 9 };
    let year = if month <= 2 { year + 1 } else { year };
    format!(
        "{year:04}{month:02}{day:02}_{:02}{:02}{:02}",
        time / 3600,
        time % 3600 / 60,
        time % 60,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_uses_cibaria_extension() {
        assert_eq!(Format::Model.extension(), "cibaria");
    }
}
