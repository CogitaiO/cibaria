//! Дизайн-токены: палитра, типографика, радиусы, контраст.
//!
//! Ценности и семантическая структура взяты из дизайн-системы PhotoCraft
//! (тема Soft Dark, crates/ui-egui/src/theme.rs, MIT) и адаптированы под
//! задачу. Правила перенесены отт же: цвета только через токены, иерархия
//! поверхностей (canvas < dock < card < field), три уровня текста,
//! mono-гарнитура для чисел, радиусы 7/10/14 и контраст текста ≥ 4.5:1
//! на любой поверхности (проверяется тестами ниже).

use gpui::{App, SharedString, TextSystem};

// ── Поверхности ────────────────────────────────────────────────────────────
/// Фон окна (самый тёмный уровень).
pub const CANVAS: u32 = 0x282830;
/// Фоновая колонка (пресеты/история).
pub const DOCK: u32 = 0x2F2F38;
/// Панель статуса внизу окна.
pub const CHROME: u32 = 0x3A3A44;
/// Карточки и панели.
pub const CARD: u32 = 0x363640;
pub const CARD_BORDER: u32 = 0x464652;
/// Поля ввода (тоны «утопленных» поверхностей светлее карточек, как в Soft Dark).
pub const FIELD: u32 = 0x40404B;
pub const FIELD_BORDER: u32 = 0x545462;
/// Разделители.
pub const SEPARATOR: u32 = 0x24242C;

// ── Состояния ──────────────────────────────────────────────────────────────
pub const HOVER: u32 = 0x444450;
pub const PRESSED: u32 = 0x4A4A58;

// ── Текст ──────────────────────────────────────────────────────────────────
pub const TEXT: u32 = 0xEEEFF6;
pub const TEXT_DIM: u32 = 0xD4D4E0;
pub const TEXT_FAINT: u32 = 0xBEBECE;

// ── Акцент (periwinkle) ────────────────────────────────────────────────────
pub const ACCENT: u32 = 0x8A9AE8;
/// Мягкая подложка selected/hover с альфой 48/255 (как в Soft Dark): 0xRRGGBBAA.
pub const ACCENT_SOFT: u32 = 0x8A9AE830;
/// Граница фокуса/выбора.
pub const ACCENT_BORDER: u32 = 0x8A9AE896;
/// Текст на акцентной подложке и крупные числа результатов.
pub const ACCENT_TEXT: u32 = 0xBEC8FC;
/// Основная кнопка.
pub const PRIMARY_BG: u32 = 0x5668C4;
pub const PRIMARY_HOVER: u32 = 0x6274D0;
pub const PRIMARY_PRESSED: u32 = 0x4C5EBB;
pub const PRIMARY_TEXT: u32 = 0xFFFFFF;

// ── Статусы ────────────────────────────────────────────────────────────────
pub const DANGER: u32 = 0xFAA0AC;
/// Подложка ошибок: 0xRRGGBBAA.
pub const DANGER_SOFT: u32 = 0xFAA0AC20;
pub const WARNING: u32 = 0xF0C882;
/// Подложка лимитирующей аминокислоты.
pub const WARNING_SOFT: u32 = 0xF0C88220;

// ── Радиусы (три уровня, как Studio-семейство PhotoCraft) ──────────────────
pub const RADIUS_SM: f32 = 7.0;
pub const RADIUS: f32 = 10.0;
pub const RADIUS_LG: f32 = 14.0;

/// Кандидаты моноширинного шрифта для чисел (приоритет слева направо).
const MONO_CANDIDATES: [&str; 3] =
    ["JetBrains Mono", "JetBrainsMono NFM", "DejaVu Sans Mono"];

/// Подбирает доступный моно-шрифт из системы (правило PhotoCraft: числа —
/// моноширинным, подписи — UI-гарнитурой).
pub fn pick_mono_font(text_system: &TextSystem) -> Option<SharedString> {
    let names = text_system.all_font_names();
    MONO_CANDIDATES
        .iter()
        .find(|c| names.iter().any(|n| n == *c))
        .map(|c| SharedString::from(*c))
}

pub fn mono_font(cx: &App) -> Option<SharedString> {
    pick_mono_font(cx.text_system().as_ref())
}

// ── Форматирование и разбор ────────────────────────────────────────────────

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

// ── Контраст (WCAG 2.x) ────────────────────────────────────────────────────

/// Относительная яркость sRGB по WCAG.
fn luminance(rgb: u32) -> f64 {
    let [_, r, g, b] = rgb.to_be_bytes();
    let lin = |c: u8| {
        let c = c as f64 / 255.0;
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
}

/// Коэффициент контраста двух цветов, 1..21.
pub fn contrast(a: u32, b: u32) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// Цвет подложки с альфой поверх непрозрачного фона (для тестов контраста
/// на *_SOFT подложках).
pub fn blend_over(bg: u32, rgba: u32) -> u32 {
    let [_, br, bgc, bb] = bg.to_be_bytes();
    let [ar, ag, ab, aa] = rgba.to_be_bytes();
    let a = aa as f64 / 255.0;
    let mix = |base: u8, over: u8| (base as f64 * (1.0 - a) + over as f64 * a).round() as u8;
    u32::from_be_bytes([0, mix(br, ar), mix(bgc, ag), mix(bb, ab)])
}

#[cfg(test)]
mod tests {
    use super::*;

    const SURFACES: [(u32, &str); 7] = [
        (CANVAS, "canvas"),
        (DOCK, "dock"),
        (CHROME, "chrome"),
        (CARD, "card"),
        (FIELD, "field"),
        (HOVER, "hover"),
        (PRESSED, "pressed"),
    ];

    /// Правило PhotoCraft: основной и второстепенный текст держат 4.5:1
    /// на любой поверхности.
    #[test]
    fn text_holds_contrast_on_every_surface() {
        for (surface, name) in SURFACES {
            for (fg, fg_name) in [(TEXT, "text"), (TEXT_DIM, "text_dim")] {
                assert!(
                    contrast(fg, surface) >= 4.5,
                    "{fg_name} on {name}: {}",
                    contrast(fg, surface)
                );
            }
        }
    }

    /// Третий уровень (faint) — тоже ≥4.5:1 (в Soft Dark он и там светлый).
    #[test]
    fn faint_holds_contrast() {
        for (surface, name) in SURFACES {
            assert!(
                contrast(TEXT_FAINT, surface) >= 4.5,
                "text_faint on {name}: {}",
                contrast(TEXT_FAINT, surface)
            );
        }
    }

    #[test]
    fn accent_states_hold_contrast() {
        // accent_text — на обычных поверхностях и на accent_soft подложках.
        let soft_card = blend_over(CARD, ACCENT_SOFT);
        let soft_field = blend_over(FIELD, ACCENT_SOFT);
        for (bg, name) in [
            (CARD, "card"),
            (DOCK, "dock"),
            (CANVAS, "canvas"),
            (soft_card, "accent_soft on card"),
            (soft_field, "accent_soft on field"),
        ] {
            assert!(contrast(ACCENT_TEXT, bg) >= 4.5, "accent_text on {name}");
        }
        // Белым по основной кнопке.
        assert!(contrast(PRIMARY_TEXT, PRIMARY_BG) >= 4.5);
    }

    #[test]
    fn status_colors_hold_contrast() {
        let danger_bg = blend_over(CARD, DANGER_SOFT);
        let warn_bg = blend_over(CARD, WARNING_SOFT);
        assert!(contrast(DANGER, danger_bg) >= 4.5, "danger on danger_bg");
        assert!(contrast(DANGER, CARD) >= 4.5, "danger on card");
        assert!(contrast(WARNING, warn_bg) >= 4.5, "warning on warning_bg");
        assert!(contrast(WARNING, CARD) >= 4.5, "warning on card");
    }

    #[test]
    fn formatting_roundtrip() {
        assert_eq!(fmt1(50.937), "50,9");
        assert_eq!(fmt_num(20.5), "20,5");
        assert_eq!(fmt_num(1010.0), "1010");
        assert_eq!(parse_num("20,5"), Some(20.5));
        assert_eq!(parse_num("20.5"), Some(20.5));
        assert_eq!(parse_num(""), None);
        assert_eq!(parse_num("abc"), None);
    }

    #[test]
    fn civil_dates_match_known_instants() {
        // 1970-01-01 00:00 UTC и 2000-02-29 (високосный).
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(11_016), (2000, 2, 29));
        assert_eq!(civil_from_days(-1), (1969, 12, 31));
    }
}
