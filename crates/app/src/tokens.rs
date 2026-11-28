//! Палитра, форматирование чисел и мелкие утилиты оформления.

/// Тёмная тема: графитовый фон, мятный акцент, янтарная «лимитирующая».
pub const BG: u32 = 0x0e0f13;
pub const SURF: u32 = 0x161821;
pub const SURF2: u32 = 0x1d202b;
pub const INPUT_BG: u32 = 0x101117;
pub const LINE: u32 = 0x2a2e3e;
pub const TEXT: u32 = 0xe9ebf4;
pub const MUTED: u32 = 0x8e94a8;
pub const ACCENT: u32 = 0x3ecf9a;
pub const ACCENT_ON: u32 = 0x0b1512;
pub const ACCENT_SOFT: u32 = 0x12352b;
pub const WARN: u32 = 0xe8a753;
pub const WARN_BG: u32 = 0x2a2214;
pub const DANGER: u32 = 0xe5646f;
pub const DANGER_BG: u32 = 0x2b171b;
pub const BAR_TRACK: u32 = 0x232633;

/// Одна цифра после запятой, запятая как в учебном примере (50,9).
pub fn fmt1(v: f64) -> String {
    format!("{:.1}", v).replace('.', ",")
}

/// Компактная запись пресетов: 20,5 / 1010 (без «.0» у целых).
pub fn fmt_num(v: f64) -> String {
    if v.fract() == 0.0 {
        format!("{:.0}", v)
    } else {
        fmt1(v)
    }
}

/// Разбор ввода: принимаются и точка, и запятая как десятичный разделитель.
pub fn parse_num(s: &str) -> Option<f64> {
    let t = s.trim().replace(',', ".");
    if t.is_empty() {
        return None;
    }
    t.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Метка времени «20261128_041233» для имени файла отчёта (UTC, как в
/// референс-проекте bread_calc).
pub fn timestamp() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};

    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let (days, sod) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}{m:02}{d:02}_{:02}{:02}{:02}",
        sod / 3600,
        sod % 3600 / 60,
        sod % 60
    )
}

/// Алгоритм Говарда Хиннанта: дни от начала эпохи → (год, месяц, день).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}
