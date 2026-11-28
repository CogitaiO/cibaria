//! Токены Soft Dark (PhotoCraft) и кадры egui.

use eframe::egui::{self, Color32, Frame, Margin, Stroke};

pub const CANVAS: Color32 = Color32::from_rgb(0x28, 0x28, 0x30);
pub const DOCK: Color32 = Color32::from_rgb(0x2F, 0x2F, 0x38);
pub const CHROME: Color32 = Color32::from_rgb(0x3A, 0x3A, 0x44);
pub const CARD: Color32 = Color32::from_rgb(0x36, 0x36, 0x40);
pub const CARD_BORDER: Color32 = Color32::from_rgb(0x46, 0x46, 0x52);
pub const FIELD: Color32 = Color32::from_rgb(0x40, 0x40, 0x4B);
pub const FIELD_BORDER: Color32 = Color32::from_rgb(0x54, 0x54, 0x62);
pub const SEPARATOR: Color32 = Color32::from_rgb(0x24, 0x24, 0x2C);
pub const HOVER: Color32 = Color32::from_rgb(0x44, 0x44, 0x50);
pub const PRESSED: Color32 = Color32::from_rgb(0x4A, 0x4A, 0x58);
pub const TEXT: Color32 = Color32::from_rgb(0xEE, 0xEF, 0xF6);
pub const TEXT_DIM: Color32 = Color32::from_rgb(0xD4, 0xD4, 0xE0);
pub const TEXT_FAINT: Color32 = Color32::from_rgb(0xBE, 0xBE, 0xCE);
pub const ACCENT: Color32 = Color32::from_rgb(0x8A, 0x9A, 0xE8);
pub const ACCENT_TEXT: Color32 = Color32::from_rgb(0xBE, 0xC8, 0xFC);
pub const PRIMARY_BG: Color32 = Color32::from_rgb(0x56, 0x68, 0xC4);
pub const PRIMARY_HOVER: Color32 = Color32::from_rgb(0x62, 0x74, 0xD0);
pub const PRIMARY_PRESSED: Color32 = Color32::from_rgb(0x4C, 0x5E, 0xBB);
pub const PRIMARY_TEXT: Color32 = Color32::WHITE;
pub const DANGER: Color32 = Color32::from_rgb(0xFA, 0xA0, 0xAC);
pub const WARNING: Color32 = Color32::from_rgb(0xF0, 0xC8, 0x82);

pub const RADIUS_SM: u8 = 7;
pub const RADIUS: u8 = 10;
pub const RADIUS_LG: u8 = 14;

/// Базовые визуалы и метрики.
pub fn install(ctx: &egui::Context) {
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.all_styles_mut(|style| {
        style.visuals = egui::Visuals::dark();
        let v = &mut style.visuals;
        v.panel_fill = CANVAS;
        v.window_fill = CARD;
        v.extreme_bg_color = FIELD;
        v.text_edit_bg_color = Some(FIELD);
        v.faint_bg_color = DOCK;
        v.window_stroke = Stroke::new(1.0, CARD_BORDER);
        v.selection.bg_fill = ACCENT.linear_multiply(0.35);
        v.selection.stroke = Stroke::new(1.0, ACCENT_TEXT);

        v.widgets.noninteractive.bg_fill = CARD;
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_DIM);
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, CARD_BORDER);

        v.widgets.inactive.bg_fill = FIELD;
        v.widgets.inactive.weak_bg_fill = FIELD;
        v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
        v.widgets.inactive.bg_stroke = Stroke::new(1.0, FIELD_BORDER);

        v.widgets.hovered.bg_fill = HOVER;
        v.widgets.hovered.weak_bg_fill = HOVER;
        v.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT);
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT);

        v.widgets.active.bg_fill = PRESSED;
        v.widgets.active.weak_bg_fill = PRESSED;
        v.widgets.active.fg_stroke = Stroke::new(1.0, TEXT);
        v.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT_TEXT);

        v.override_text_color = Some(TEXT);
        style.spacing.item_spacing = egui::vec2(10.0, 8.0);
        style.spacing.button_padding = egui::vec2(14.0, 8.0);
        style.spacing.interact_size.y = 32.0;
    });
}

fn margin(n: i8) -> Margin {
    Margin::same(n)
}

pub fn canvas_frame() -> Frame {
    Frame::NONE.fill(CANVAS)
}

pub fn chrome_frame() -> Frame {
    Frame::NONE
        .fill(CHROME)
        .inner_margin(margin(12))
}

pub fn panel_frame() -> Frame {
    Frame::NONE
        .fill(DOCK)
        .inner_margin(margin(16))
        .stroke(Stroke::new(1.0, CARD_BORDER))
}

pub fn card_frame() -> Frame {
    Frame::NONE
        .fill(CARD)
        .stroke(Stroke::new(1.0, CARD_BORDER))
        .corner_radius(RADIUS_LG as u8)
        .inner_margin(margin(20))
}

pub fn faint(ui: &mut egui::Ui, text: impl Into<String>) {
    ui.label(egui::RichText::new(text).size(12.0).color(TEXT_FAINT));
}

/// Одна цифра после запятой (как в учебном примере: 50,9).
pub fn fmt1(v: f64) -> String {
    format!("{v:.1}").replace('.', ",")
}

/// Пресеты: 20,5 / 1010 (без «.0» у целых).
pub fn fmt_num(v: f64) -> String {
    if v.fract() == 0.0 {
        format!("{v:.0}")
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

/// Метка времени «20261128_041233» для имени файла отчёта (UTC).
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

pub fn section_title(ui: &mut egui::Ui, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .size(11.0)
            .color(TEXT_FAINT)
            .strong(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channel(c: u8) -> f64 {
        let c = c as f64 / 255.0;
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }

    fn lum(c: Color32) -> f64 {
        0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
    }

    fn contrast(a: Color32, b: Color32) -> f64 {
        let (l1, l2) = (lum(a), lum(b));
        let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
        (hi + 0.05) / (lo + 0.05)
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
}
