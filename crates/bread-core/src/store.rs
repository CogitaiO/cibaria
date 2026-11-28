//! Текстовый формат модели и файловые операции. Порт `engine/store.go`:
//! `param ИМЯ = значение | единица | название | note=подсказка`,
//! `formula ИМЯ = выражение | единица | название | ref=(5) | group=Группа | final=1`.
//! Сохранение атомарное, предыдущая версия остаётся в `<путь>.bak`.

use std::fs;
use std::path::{Path, PathBuf};

use crate::model::{Formula, Model, Param};

/// Текст встроенной модели (формулы (4)–(15) методички).
pub const DEFAULT_MODEL_TEXT: &str = include_str!("../assets/default_model.txt");

/// Встроенная модель.
pub fn default_model() -> Model {
    parse(DEFAULT_MODEL_TEXT).expect("встроенная модель повреждена")
}

fn parse_number(s: &str) -> Result<f64, String> {
    let s = s.trim().replace(',', ".");
    s.parse::<f64>()
        .map_err(|_| format!("некорректное число «{s}»"))
}

fn parse_bool(s: &str) -> bool {
    matches!(
        s.trim().to_lowercase().as_str(),
        "1" | "true" | "yes" | "да"
    )
}

/// Читает модель из текста. Семантику (имена, циклы) проверяет `Model::validate`.
pub fn parse(text: &str) -> Result<Model, String> {
    let mut m = Model::default();
    let normalized = text.replace("\r\n", "\n");
    for (i, raw) in normalized.split('\n').enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let n = i + 1;
        let (kw, rest) = line.split_once(' ').unwrap_or((line, ""));
        let parts: Vec<&str> = rest.split('|').collect();
        let (id, body) = parts[0]
            .trim()
            .split_once('=')
            .ok_or_else(|| format!("строка {n}: ожидается «ИМЯ = ...»"))?;
        let id = id.trim().to_string();
        let body = body.trim().to_string();
        let field = |k: usize| -> String {
            parts
                .get(k)
                .map(|s| s.trim().to_string())
                .unwrap_or_default()
        };
        let extras: &[&str] = if parts.len() > 3 { &parts[3..] } else { &[] };
        let mut title = field(2);
        if title.is_empty() {
            title = id.clone();
        }

        match kw.to_lowercase().as_str() {
            "param" => {
                let value = parse_number(&body).map_err(|e| format!("строка {n}: {e}"))?;
                let mut p = Param {
                    id,
                    value,
                    unit: field(1),
                    title,
                    note: String::new(),
                };
                for ex in extras {
                    let (k, val) = ex.trim().split_once('=').unwrap_or((ex, ""));
                    match k.trim() {
                        "" => {}
                        "note" => p.note = val.trim().to_string(),
                        other => {
                            return Err(format!(
                                "строка {n}: неизвестное свойство «{other}» у параметра"
                            ))
                        }
                    }
                }
                m.params.push(p);
            }
            "formula" => {
                let mut f = Formula {
                    id,
                    expr: body,
                    unit: field(1),
                    title,
                    reference: String::new(),
                    group: String::new(),
                    is_final: false,
                };
                for ex in extras {
                    let (k, val) = ex.trim().split_once('=').unwrap_or((ex, ""));
                    match k.trim() {
                        "" => {}
                        "ref" => f.reference = val.trim().to_string(),
                        "group" => f.group = val.trim().to_string(),
                        "final" => f.is_final = parse_bool(val),
                        other => {
                            return Err(format!(
                                "строка {n}: неизвестное свойство «{other}» у формулы"
                            ))
                        }
                    }
                }
                m.formulas.push(f);
            }
            _ => {
                return Err(format!(
                    "строка {n}: строка должна начинаться со слова param или formula"
                ))
            }
        }
    }
    Ok(m)
}

const HEADER: &str = r#"# BreadCalc: модель расчёта (параметры и формулы)
# Файл можно править вручную; порядок формул не важен — программа сама определит порядок вычислений.
# Комментарии при сохранении из программы не сохраняются.
#
# param   ИМЯ = значение | единица | название | note=подсказка
# formula ИМЯ = выражение | единица | название | ref=(5) | group=Группа | final=1

"#;

/// Записывает модель в текстовый формат.
pub fn format(m: &Model) -> String {
    let mut s = String::from(HEADER);
    for p in &m.params {
        s.push_str(&format!(
            "param {} = {} | {} | {}",
            p.id,
            p.value,
            p.unit,
            p.title
        ));
        if !p.note.is_empty() {
            s.push_str(&format!(" | note={}", p.note));
        }
        s.push('\n');
    }
    s.push('\n');
    for f in &m.formulas {
        s.push_str(&format!(
            "formula {} = {} | {} | {}",
            f.id, f.expr, f.unit, f.title
        ));
        if !f.reference.is_empty() {
            s.push_str(&format!(" | ref={}", f.reference));
        }
        if !f.group.is_empty() {
            s.push_str(&format!(" | group={}", f.group));
        }
        if f.is_final {
            s.push_str(" | final=1");
        }
        s.push('\n');
    }
    s
}

const LOCAL_FILE: &str = "breadcalc-model.txt";

/// Где лежит файл модели: рядом с программой (переносимый режим) или в
/// папке настроек пользователя.
pub fn model_path() -> PathBuf {
    let local = PathBuf::from(LOCAL_FILE);
    if local.exists() {
        return local;
    }
    match std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from) {
        Some(dir) => dir.join("breadcalc").join("model.txt"),
        None => match std::env::var_os("HOME").map(PathBuf::from) {
            Some(home) => home.join(".config").join("breadcalc").join("model.txt"),
            None => local,
        },
    }
}

/// Читает модель; если файла нет, создаёт его из встроенной модели.
pub fn load_or_create(path: &Path) -> Result<Model, String> {
    match fs::read_to_string(path) {
        Ok(data) => parse(&data).map_err(|e| format!("{}: {e}", path.display())),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            let m = default_model();
            let _ = save(path, &m);
            Ok(m)
        }
        Err(err) => Err(err.to_string()),
    }
}

/// Записывает модель атомарно; предыдущая версия остаётся в `<путь>.bak`.
pub fn save(path: &Path, m: &Model) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        if !dir.as_os_str().is_empty() {
            fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
    }
    if let Ok(old) = fs::read(path) {
        let _ = fs::write(format!("{}.bak", path.display()), old);
    }
    let tmp = format!("{}.tmp", path.display());
    fs::write(&tmp, format(m)).map_err(|e| e.to_string())?;
    fs::rename(&tmp, path).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_keeps_text() {
        let m = default_model()
            .with_param(
                Param {
                    id: "Kz".into(),
                    title: "Запас".into(),
                    unit: String::new(),
                    note: "тест".into(),
                    value: 1.05,
                },
                "",
            )
            .with_formula(
                Formula {
                    id: "Plan".into(),
                    title: "План".into(),
                    expr: "Bres*Kz".into(),
                    unit: "кг".into(),
                    reference: "(99)".into(),
                    group: "Сухарики".into(),
                    is_final: true,
                },
                "",
            );
        let text = format(&m);
        let back = parse(&text).unwrap();
        assert_eq!(format(&back), text);
        assert_eq!(back.params.len(), m.params.len());
        assert_eq!(back.formulas.len(), m.formulas.len());
    }

    #[test]
    fn parse_errors() {
        let cases: &[(&str, &str)] = &[
            ("param Wt 47.5", "строка 1"),
            ("param Wt = abc", "некорректное число"),
            ("formula A = 1 | | | foo=1", "неизвестное свойство"),
            ("что-то = 1", "param или formula"),
            ("# ok\n\nparam A = 1\nbad", "строка 4"),
        ];
        for (text, frag) in cases {
            let err = parse(text).unwrap_err();
            assert!(err.contains(frag), "{text:?}: {err:?} без {frag:?}");
        }
        // десятичная запятая в параметре допустима
        let m = parse("param A = 0,95 | | A").unwrap();
        assert!((m.params[0].value - 0.95).abs() < 1e-12);
    }

    #[test]
    fn save_load_backup() {
        let dir = std::env::temp_dir().join(format!("bread-store-{}", std::process::id()));
        let path = dir.join("sub").join("model.txt");
        load_or_create(&path).unwrap();
        let m = default_model().with_param(
            Param { id: "Kz".into(), value: 2.0, ..blank_param() },
            "",
        );
        save(&path, &m).unwrap();
        let back = load_or_create(&path).unwrap();
        assert!(back.find_param("Kz").is_some());
        save(&path, &default_model()).unwrap();
        let old = parse(&fs::read_to_string(format!("{}.bak", path.display())).unwrap()).unwrap();
        assert!(old.find_param("Kz").is_some(), "в .bak не предыдущая версия");
        let _ = fs::remove_dir_all(&dir);
    }

    fn blank_param() -> Param {
        Param { id: String::new(), title: String::new(), unit: String::new(), note: String::new(), value: 0.0 }
    }
}
