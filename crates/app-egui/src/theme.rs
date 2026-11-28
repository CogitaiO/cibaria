//! Токены Soft Dark (PhotoCraft) и кадры egui.

use eframe::egui::{
    self, pos2, vec2, Align2, Button, Color32, FontId, Frame, Margin, Painter, Rect, Response,
    RichText, Sense, Stroke, StrokeKind, Ui,
};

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
pub const PRIMARY_HOVER: Color32 = Color32::from_rgb(0x5D, 0x6F, 0xCE);
pub const PRIMARY_PRESSED: Color32 = Color32::from_rgb(0x4A, 0x5B, 0xB4);
pub const PRIMARY_TEXT: Color32 = Color32::WHITE;
pub const DANGER: Color32 = Color32::from_rgb(0xFA, 0xA0, 0xAC);
pub const WARNING: Color32 = Color32::from_rgb(0xF0, 0xC8, 0x82);
pub const DANGER_BG: Color32 = Color32::from_rgb(0x3D, 0x29, 0x33);
pub const WARNING_BG: Color32 = Color32::from_rgb(0x3F, 0x37, 0x32);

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
        v.error_fg_color = DANGER;
        v.warn_fg_color = WARNING;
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
        v.weak_text_color = Some(TEXT_FAINT);
        style.spacing.item_spacing = vec2(10.0, 8.0);
        style.spacing.button_padding = vec2(14.0, 8.0);
        style.spacing.interact_size.y = 32.0;
        style.spacing.scroll.bar_width = 9.0;
        style.spacing.scroll.floating = false;
        style.spacing.scroll.foreground_color = false;
    });
}

pub fn chrome_frame() -> Frame {
    Frame::NONE
        .fill(CHROME)
        .inner_margin(Margin::symmetric(16, 6))
}

pub fn panel_frame() -> Frame {
    Frame::NONE
        .fill(DOCK)
        .inner_margin(16)
        .stroke(Stroke::new(1.0, CARD_BORDER))
}

pub fn card_frame() -> Frame {
    Frame::NONE
        .fill(CARD)
        .stroke(Stroke::new(1.0, CARD_BORDER))
        .corner_radius(RADIUS_LG)
        .inner_margin(20)
}

pub fn faint(ui: &mut Ui, text: impl Into<String>) {
    ui.label(RichText::new(text).size(12.0).color(TEXT_FAINT));
}

pub fn section_title(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(16.0).strong());
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ButtonKind {
    Primary,
    Outline,
    Secondary,
    Ghost,
    DangerOutline,
}

/// Кнопка с собственными состояниями: наведение и нажатие всегда заметны.
/// `Button::fill`/`stroke` в egui фиксируют цвет для всех состояний, поэтому
/// здесь меняются визуалы виджетов до отрисовки.
pub struct ThemedButton<'a> {
    text: &'a str,
    kind: ButtonKind,
    wide: bool,
}

impl ThemedButton<'_> {
    /// Растянуть кнопку на доступную ширину.
    pub fn wide(mut self) -> Self {
        self.wide = true;
        self
    }
}

impl egui::Widget for ThemedButton<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        ui.scope(|ui| {
            let widgets = &mut ui.style_mut().visuals.widgets;
            match self.kind {
                ButtonKind::Primary => {
                    widgets.inactive.weak_bg_fill = PRIMARY_BG;
                    widgets.inactive.fg_stroke = Stroke::new(1.0, PRIMARY_TEXT);
                    widgets.inactive.bg_stroke = Stroke::NONE;
                    widgets.hovered.weak_bg_fill = PRIMARY_HOVER;
                    widgets.hovered.fg_stroke = Stroke::new(1.0, PRIMARY_TEXT);
                    widgets.hovered.bg_stroke = Stroke::NONE;
                    widgets.active.weak_bg_fill = PRIMARY_PRESSED;
                    widgets.active.fg_stroke = Stroke::new(1.0, PRIMARY_TEXT);
                    widgets.active.bg_stroke = Stroke::NONE;
                }
                ButtonKind::Outline => {
                    widgets.inactive.weak_bg_fill = CARD;
                    widgets.inactive.fg_stroke = Stroke::new(1.0, ACCENT_TEXT);
                    widgets.inactive.bg_stroke = Stroke::new(1.0, ACCENT);
                    widgets.hovered.weak_bg_fill = HOVER;
                    widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT);
                    widgets.hovered.bg_stroke = Stroke::new(1.5, ACCENT_TEXT);
                    widgets.active.weak_bg_fill = PRESSED;
                    widgets.active.fg_stroke = Stroke::new(1.0, TEXT);
                    widgets.active.bg_stroke = Stroke::new(1.5, ACCENT_TEXT);
                }
                ButtonKind::Secondary => {
                    widgets.inactive.weak_bg_fill = FIELD;
                    widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_DIM);
                    widgets.inactive.bg_stroke = Stroke::new(1.0, FIELD_BORDER);
                    widgets.hovered.weak_bg_fill = HOVER;
                    widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT);
                    widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT);
                    widgets.active.weak_bg_fill = PRESSED;
                    widgets.active.fg_stroke = Stroke::new(1.0, TEXT);
                    widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
                }
                ButtonKind::Ghost => {
                    widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
                    widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_DIM);
                    widgets.inactive.bg_stroke = Stroke::NONE;
                    widgets.hovered.weak_bg_fill = HOVER;
                    widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT);
                    widgets.hovered.bg_stroke = Stroke::NONE;
                    widgets.active.weak_bg_fill = PRESSED;
                    widgets.active.fg_stroke = Stroke::new(1.0, TEXT);
                    widgets.active.bg_stroke = Stroke::NONE;
                }
                ButtonKind::DangerOutline => {
                    widgets.inactive.weak_bg_fill = CARD;
                    widgets.inactive.fg_stroke = Stroke::new(1.0, DANGER);
                    widgets.inactive.bg_stroke = Stroke::new(1.0, DANGER);
                    widgets.hovered.weak_bg_fill = DANGER_BG;
                    widgets.hovered.fg_stroke = Stroke::new(1.0, DANGER);
                    widgets.hovered.bg_stroke = Stroke::new(1.5, DANGER);
                    widgets.active.weak_bg_fill = DANGER_BG;
                    widgets.active.fg_stroke = Stroke::new(1.0, TEXT);
                    widgets.active.bg_stroke = Stroke::new(1.5, DANGER);
                }
            }
            let mut text = RichText::new(self.text);
            if self.kind == ButtonKind::Primary {
                text = text.strong();
            }
            let width = if self.wide { ui.available_width() } else { 0.0 };
            ui.add(
                Button::new(text)
                    .corner_radius(RADIUS)
                    .min_size(vec2(width, 34.0)),
            )
        })
        .inner
    }
}

pub fn primary(text: &str) -> ThemedButton<'_> {
    ThemedButton { text, kind: ButtonKind::Primary, wide: false }
}

pub fn outline(text: &str) -> ThemedButton<'_> {
    ThemedButton { text, kind: ButtonKind::Outline, wide: false }
}

pub fn secondary(text: &str) -> ThemedButton<'_> {
    ThemedButton { text, kind: ButtonKind::Secondary, wide: false }
}

pub fn action(text: &str) -> ThemedButton<'_> {
    ThemedButton { text, kind: ButtonKind::Ghost, wide: false }
}

pub fn danger_outline(text: &str) -> ThemedButton<'_> {
    ThemedButton { text, kind: ButtonKind::DangerOutline, wide: false }
}

/// Маленькая «×» для удаления строки списка: подсвечивается красным.
pub fn remove_icon(ui: &mut Ui) -> Response {
    ui.scope(|ui| {
        ui.spacing_mut().button_padding = vec2(5.0, 1.0);
        let widgets = &mut ui.style_mut().visuals.widgets;
        widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
        widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_FAINT);
        widgets.inactive.bg_stroke = Stroke::NONE;
        widgets.hovered.weak_bg_fill = DANGER_BG;
        widgets.hovered.fg_stroke = Stroke::new(1.0, DANGER);
        widgets.hovered.bg_stroke = Stroke::NONE;
        widgets.active.weak_bg_fill = DANGER_BG;
        widgets.active.fg_stroke = Stroke::new(1.0, DANGER);
        widgets.active.bg_stroke = Stroke::NONE;
        ui.add(
            Button::new(RichText::new("×").size(15.0))
                .corner_radius(RADIUS_SM)
                .min_size(vec2(24.0, 24.0)),
        )
    })
    .inner
}

pub fn error_banner(ui: &mut Ui, text: &str) {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        Frame::NONE
            .fill(DANGER_BG)
            .corner_radius(RADIUS_SM)
            .inner_margin(Margin::symmetric(12, 9))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(text).size(12.5).color(DANGER));
            });
    });
}

/// Одна кнопка на всю плитку; текст не регистрирует отдельные области ввода.
pub fn choice(ui: &mut Ui, width: f32, title: &str, subtitle: &str, selected: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(width, 44.0), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, title)
    });
    let fill = if response.is_pointer_button_down_on() {
        PRESSED
    } else if response.hovered() {
        HOVER
    } else if selected {
        CARD
    } else {
        Color32::TRANSPARENT
    };
    let stroke = if response.has_focus() || selected || response.hovered() {
        Stroke::new(1.0, ACCENT)
    } else {
        Stroke::NONE
    };
    ui.painter().rect(rect, RADIUS_SM, fill, stroke, StrokeKind::Inside);

    let inner = rect.shrink2(vec2(10.0, 5.0));
    let title_rect = Rect::from_min_max(inner.min, pos2(inner.right(), inner.top() + 17.0));
    let subtitle_rect = Rect::from_min_max(pos2(inner.left(), inner.top() + 17.0), inner.max);
    let title_elided = paint_line(
        ui.painter(), title_rect, title, FontId::proportional(13.5),
        if selected { ACCENT_TEXT } else { TEXT }, Align2::LEFT_CENTER,
    );
    let subtitle_elided = paint_line(
        ui.painter(), subtitle_rect, subtitle, FontId::proportional(11.5),
        TEXT_FAINT, Align2::LEFT_CENTER,
    );
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if title_elided || subtitle_elided {
        response.on_hover_text(format!("{title}\n{subtitle}"))
    } else {
        response
    }
}

pub fn paint_line(
    painter: &Painter,
    rect: Rect,
    text: &str,
    font: FontId,
    color: Color32,
    align: Align2,
) -> bool {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap.max_width = rect.width();
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = painter.layout_job(job);
    let position = align.anchor_size(align.pos_in_rect(&rect), galley.size()).min;
    let elided = galley.elided;
    painter.with_clip_rect(rect).galley(position, galley, color);
    elided
}

pub fn metric(ui: &mut Ui, title: &str, value: &str, unit: &str, detail: &str) {
    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(title).size(13.0).color(TEXT_DIM));
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::Label::new(RichText::new(value).size(32.0).monospace().color(ACCENT_TEXT))
                    .truncate(),
            )
            .on_hover_text(value);
            ui.label(RichText::new(unit).color(TEXT_FAINT));
        });
        faint(ui, detail);
    });
}

/// Одна цифра после запятой (как в примере: 50,9).
pub fn fmt1(v: f64) -> String {
    format!("{v:.1}").replace('.', ",")
}

/// Запись для редактирования и восстановления черновика, без округления.
pub fn fmt_num(v: f64) -> String {
    v.to_string().replace('.', ",")
}

/// Разбор ввода: принимаются и точка, и запятая как десятичный разделитель.
pub fn parse_num(s: &str) -> Option<f64> {
    let t = s.trim().replace(',', ".");
    if t.is_empty() {
        return None;
    }
    t.parse::<f64>().ok().filter(|v| v.is_finite())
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
    fn text_holds_contrast_on_surfaces() {
        for surface in [CANVAS, DOCK, CHROME, CARD, FIELD, HOVER, PRESSED] {
            for text in [TEXT, TEXT_DIM, TEXT_FAINT] {
                assert!(contrast(text, surface) >= 4.5);
            }
        }
        assert!(contrast(ACCENT_TEXT, CARD) >= 4.5);
        assert!(contrast(PRIMARY_TEXT, PRIMARY_BG) >= 4.5);
        assert!(contrast(PRIMARY_TEXT, PRIMARY_HOVER) >= 4.5);
        assert!(contrast(PRIMARY_TEXT, PRIMARY_PRESSED) >= 4.5);
        assert!(contrast(DANGER, DANGER_BG) >= 4.5);
        assert!(contrast(DANGER, CARD) >= 4.5);
        assert!(contrast(DANGER, HOVER) >= 4.5);
        assert!(contrast(WARNING, WARNING_BG) >= 4.5);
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
