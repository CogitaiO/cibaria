//! Темы Cibaria: палитры, токены и кадры egui.

use std::cell::Cell;

use eframe::egui::{
    self, pos2, vec2, Align2, Button, Color32, FontId, Frame, Margin, Painter, Rect, Response,
    RichText, Sense, Stroke, StrokeKind, Ui,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    SoftDark,
    Black,
    Warm,
}

impl Theme {
    pub const ALL: [Self; 3] = [Self::SoftDark, Self::Black, Self::Warm];

    pub const fn label(self) -> &'static str {
        match self {
            Self::SoftDark => "Мягкая тёмная",
            Self::Black => "Глубокий чёрный",
            Self::Warm => "Тёплая",
        }
    }

    pub const fn slug(self) -> &'static str {
        match self {
            Self::SoftDark => "soft-dark",
            Self::Black => "black",
            Self::Warm => "warm",
        }
    }

    pub fn from_slug(slug: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|theme| theme.slug() == slug)
    }

    fn palette(self) -> Palette {
        match self {
            Self::SoftDark => SOFT_DARK,
            Self::Black => BLACK,
            Self::Warm => WARM,
        }
    }
}

#[derive(Clone, Copy)]
struct Palette {
    canvas: Color32,
    dock: Color32,
    chrome: Color32,
    card: Color32,
    card_border: Color32,
    field: Color32,
    field_border: Color32,
    separator: Color32,
    hover: Color32,
    pressed: Color32,
    text: Color32,
    text_dim: Color32,
    text_faint: Color32,
    accent: Color32,
    accent_text: Color32,
    primary_bg: Color32,
    primary_hover: Color32,
    primary_pressed: Color32,
    primary_text: Color32,
    danger: Color32,
    warning: Color32,
    danger_bg: Color32,
    warning_bg: Color32,
}

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

const SOFT_DARK: Palette = Palette {
    canvas: rgb(0x282830),
    dock: rgb(0x2F2F38),
    chrome: rgb(0x3A3A44),
    card: rgb(0x363640),
    card_border: rgb(0x464652),
    field: rgb(0x40404B),
    field_border: rgb(0x545462),
    separator: rgb(0x24242C),
    hover: rgb(0x444450),
    pressed: rgb(0x4A4A58),
    text: rgb(0xEEEFF6),
    text_dim: rgb(0xD4D4E0),
    text_faint: rgb(0xBEBECE),
    accent: rgb(0x8A9AE8),
    accent_text: rgb(0xBEC8FC),
    primary_bg: rgb(0x5668C4),
    primary_hover: rgb(0x5D6FCE),
    primary_pressed: rgb(0x4A5BB4),
    primary_text: rgb(0xFFFFFF),
    danger: rgb(0xFAA0AC),
    warning: rgb(0xF0C882),
    danger_bg: rgb(0x3D2933),
    warning_bg: rgb(0x3F3732),
};

const BLACK: Palette = Palette {
    canvas: rgb(0x08080B),
    dock: rgb(0x0F0F13),
    chrome: rgb(0x141419),
    card: rgb(0x1A1A20),
    card_border: rgb(0x2C2C36),
    field: rgb(0x212128),
    field_border: rgb(0x383844),
    separator: rgb(0x030305),
    hover: rgb(0x282831),
    pressed: rgb(0x31313B),
    text: rgb(0xF5F5F9),
    text_dim: rgb(0xDBDBE5),
    text_faint: rgb(0xA9A9B9),
    accent: rgb(0x9BA9FF),
    accent_text: rgb(0xC9D1FF),
    primary_bg: rgb(0x4F60C8),
    primary_hover: rgb(0x5A6BD6),
    primary_pressed: rgb(0x4453B2),
    primary_text: rgb(0xFFFFFF),
    danger: rgb(0xFF9DAD),
    warning: rgb(0xF2C879),
    danger_bg: rgb(0x341E26),
    warning_bg: rgb(0x342B22),
};

const WARM: Palette = Palette {
    canvas: rgb(0x16120F),
    dock: rgb(0x1E1914),
    chrome: rgb(0x26201A),
    card: rgb(0x2A231C),
    card_border: rgb(0x3D3329),
    field: rgb(0x342B22),
    field_border: rgb(0x4A3D31),
    separator: rgb(0x0E0B09),
    hover: rgb(0x392F26),
    pressed: rgb(0x42362C),
    text: rgb(0xF3EBE1),
    text_dim: rgb(0xDED1C3),
    text_faint: rgb(0xC2B2A1),
    accent: rgb(0xD9A066),
    accent_text: rgb(0xF2C996),
    primary_bg: rgb(0x8E5625),
    primary_hover: rgb(0x9C602B),
    primary_pressed: rgb(0x78461B),
    primary_text: rgb(0xFFFFFF),
    danger: rgb(0xF5A3A3),
    warning: rgb(0xE9C27B),
    danger_bg: rgb(0x3A2323),
    warning_bg: rgb(0x3A3024),
};

#[derive(Clone, Copy, Debug)]
enum Token {
    Canvas,
    Dock,
    Chrome,
    Card,
    CardBorder,
    Field,
    FieldBorder,
    Separator,
    Hover,
    Pressed,
    Text,
    TextDim,
    TextFaint,
    Accent,
    AccentText,
    PrimaryBg,
    PrimaryHover,
    PrimaryPressed,
    PrimaryText,
    Danger,
    Warning,
    DangerBg,
    WarningBg,
}

impl Palette {
    fn get(self, token: Token) -> Color32 {
        match token {
            Token::Canvas => self.canvas,
            Token::Dock => self.dock,
            Token::Chrome => self.chrome,
            Token::Card => self.card,
            Token::CardBorder => self.card_border,
            Token::Field => self.field,
            Token::FieldBorder => self.field_border,
            Token::Separator => self.separator,
            Token::Hover => self.hover,
            Token::Pressed => self.pressed,
            Token::Text => self.text,
            Token::TextDim => self.text_dim,
            Token::TextFaint => self.text_faint,
            Token::Accent => self.accent,
            Token::AccentText => self.accent_text,
            Token::PrimaryBg => self.primary_bg,
            Token::PrimaryHover => self.primary_hover,
            Token::PrimaryPressed => self.primary_pressed,
            Token::PrimaryText => self.primary_text,
            Token::Danger => self.danger,
            Token::Warning => self.warning,
            Token::DangerBg => self.danger_bg,
            Token::WarningBg => self.warning_bg,
        }
    }
}

thread_local! {
    static CURRENT_THEME: Cell<Theme> = const { Cell::new(Theme::SoftDark) };
}

fn palette() -> Palette {
    CURRENT_THEME.with(Cell::get).palette()
}

pub fn current_theme() -> Theme {
    CURRENT_THEME.with(Cell::get)
}

/// Тема, выбранная в настройках до первого кадра.
pub fn set_initial_theme(theme: Theme) {
    CURRENT_THEME.with(|current| current.set(theme));
}

/// Цвет палитры, который разрешается при отрисовке. Благодаря этому смена
/// темы сразу применяется ко всем кастомным панелям и строкам.
#[derive(Clone, Copy, Debug)]
pub struct ThemeColor(Token);

impl ThemeColor {
    pub fn resolve(self) -> Color32 {
        palette().get(self.0)
    }

    pub fn linear_multiply(self, factor: f32) -> Color32 {
        self.resolve().linear_multiply(factor)
    }
}

impl From<ThemeColor> for Color32 {
    fn from(value: ThemeColor) -> Self {
        value.resolve()
    }
}

pub const CANVAS: ThemeColor = ThemeColor(Token::Canvas);
pub const DOCK: ThemeColor = ThemeColor(Token::Dock);
pub const CHROME: ThemeColor = ThemeColor(Token::Chrome);
pub const CARD: ThemeColor = ThemeColor(Token::Card);
pub const CARD_BORDER: ThemeColor = ThemeColor(Token::CardBorder);
pub const FIELD: ThemeColor = ThemeColor(Token::Field);
pub const FIELD_BORDER: ThemeColor = ThemeColor(Token::FieldBorder);
pub const SEPARATOR: ThemeColor = ThemeColor(Token::Separator);
pub const HOVER: ThemeColor = ThemeColor(Token::Hover);
pub const PRESSED: ThemeColor = ThemeColor(Token::Pressed);
pub const TEXT: ThemeColor = ThemeColor(Token::Text);
pub const TEXT_DIM: ThemeColor = ThemeColor(Token::TextDim);
pub const TEXT_FAINT: ThemeColor = ThemeColor(Token::TextFaint);
pub const ACCENT: ThemeColor = ThemeColor(Token::Accent);
pub const ACCENT_TEXT: ThemeColor = ThemeColor(Token::AccentText);
pub const PRIMARY_BG: ThemeColor = ThemeColor(Token::PrimaryBg);
pub const PRIMARY_HOVER: ThemeColor = ThemeColor(Token::PrimaryHover);
pub const PRIMARY_PRESSED: ThemeColor = ThemeColor(Token::PrimaryPressed);
pub const PRIMARY_TEXT: ThemeColor = ThemeColor(Token::PrimaryText);
pub const DANGER: ThemeColor = ThemeColor(Token::Danger);
pub const WARNING: ThemeColor = ThemeColor(Token::Warning);
pub const DANGER_BG: ThemeColor = ThemeColor(Token::DangerBg);
pub const WARNING_BG: ThemeColor = ThemeColor(Token::WarningBg);

pub const RADIUS_SM: u8 = 7;
pub const RADIUS: u8 = 10;
pub const RADIUS_LG: u8 = 14;

/// Базовые визуалы и метрики для текущей темы.
pub fn install(ctx: &egui::Context) {
    apply_theme(ctx);
}

fn apply_theme(ctx: &egui::Context) {
    let p = palette();
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.all_styles_mut(|style| {
        style.visuals = egui::Visuals::dark();
        let v = &mut style.visuals;
        v.panel_fill = p.canvas;
        v.window_fill = p.card;
        v.extreme_bg_color = p.field;
        v.text_edit_bg_color = Some(p.field);
        v.faint_bg_color = p.dock;
        v.window_stroke = Stroke::new(1.0, p.card_border);
        v.error_fg_color = p.danger;
        v.warn_fg_color = p.warning;
        v.selection.bg_fill = p.accent.linear_multiply(0.35);
        v.selection.stroke = Stroke::new(1.0, p.accent_text);

        v.widgets.noninteractive.bg_fill = p.card;
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text_dim);
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.card_border);

        v.widgets.inactive.bg_fill = p.field;
        v.widgets.inactive.weak_bg_fill = p.field;
        v.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text);
        v.widgets.inactive.bg_stroke = Stroke::new(1.0, p.field_border);

        v.widgets.hovered.bg_fill = p.hover;
        v.widgets.hovered.weak_bg_fill = p.hover;
        v.widgets.hovered.fg_stroke = Stroke::new(1.0, p.text);
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, p.accent);

        v.widgets.active.bg_fill = p.pressed;
        v.widgets.active.weak_bg_fill = p.pressed;
        v.widgets.active.fg_stroke = Stroke::new(1.0, p.text);
        v.widgets.active.bg_stroke = Stroke::new(1.0, p.accent_text);

        v.override_text_color = Some(p.text);
        v.weak_text_color = Some(p.text_faint);
        style.spacing.item_spacing = vec2(10.0, 8.0);
        style.spacing.button_padding = vec2(14.0, 8.0);
        style.spacing.interact_size.y = 32.0;
        style.spacing.scroll.bar_width = 9.0;
        style.spacing.scroll.floating = false;
        style.spacing.scroll.foreground_color = false;
    });
}

pub fn set_theme(ctx: &egui::Context, theme: Theme) {
    CURRENT_THEME.with(|current| current.set(theme));
    apply_theme(ctx);
    ctx.request_repaint();
}

/// Компактное меню выбора темы для шапки.
pub fn theme_menu(ui: &mut Ui) {
    let current = current_theme();
    let mut chosen = None;
    ui.scope(|ui| {
        let widgets = &mut ui.style_mut().visuals.widgets;
        widgets.inactive.weak_bg_fill = FIELD.resolve();
        widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_DIM.resolve());
        widgets.inactive.bg_stroke = Stroke::new(1.0, FIELD_BORDER.resolve());
        widgets.hovered.weak_bg_fill = HOVER.resolve();
        widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT.resolve());
        widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT.resolve());
        widgets.active.weak_bg_fill = PRESSED.resolve();
        widgets.active.fg_stroke = Stroke::new(1.0, TEXT.resolve());
        widgets.active.bg_stroke = Stroke::new(1.0, ACCENT.resolve());
        ui.menu_button("Тема", |ui| {
            for theme in Theme::ALL {
                if ui
                    .selectable_label(theme == current, theme.label())
                    .clicked()
                {
                    chosen = Some(theme);
                    ui.close();
                }
            }
        })
        .response
        .on_hover_text("Оформление приложения");
    });
    if let Some(theme) = chosen {
        if theme != current {
            set_theme(ui.ctx(), theme);
            crate::settings::save_theme(theme);
        }
    }
}

pub fn chrome_frame() -> Frame {
    Frame::NONE
        .fill(CHROME.resolve())
        .inner_margin(Margin::symmetric(16, 6))
}

pub fn panel_frame() -> Frame {
    Frame::NONE
        .fill(DOCK.resolve())
        .inner_margin(16)
        .stroke(Stroke::new(1.0, CARD_BORDER.resolve()))
}

pub fn card_frame() -> Frame {
    Frame::NONE
        .fill(CARD.resolve())
        .stroke(Stroke::new(1.0, CARD_BORDER.resolve()))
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
                    widgets.inactive.weak_bg_fill = PRIMARY_BG.resolve();
                    widgets.inactive.fg_stroke = Stroke::new(1.0, PRIMARY_TEXT);
                    widgets.inactive.bg_stroke = Stroke::NONE;
                    widgets.hovered.weak_bg_fill = PRIMARY_HOVER.resolve();
                    widgets.hovered.fg_stroke = Stroke::new(1.0, PRIMARY_TEXT);
                    widgets.hovered.bg_stroke = Stroke::NONE;
                    widgets.active.weak_bg_fill = PRIMARY_PRESSED.resolve();
                    widgets.active.fg_stroke = Stroke::new(1.0, PRIMARY_TEXT);
                    widgets.active.bg_stroke = Stroke::NONE;
                }
                ButtonKind::Outline => {
                    widgets.inactive.weak_bg_fill = CARD.resolve();
                    widgets.inactive.fg_stroke = Stroke::new(1.0, ACCENT_TEXT);
                    widgets.inactive.bg_stroke = Stroke::new(1.0, ACCENT);
                    widgets.hovered.weak_bg_fill = HOVER.resolve();
                    widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT);
                    widgets.hovered.bg_stroke = Stroke::new(1.5, ACCENT_TEXT);
                    widgets.active.weak_bg_fill = PRESSED.resolve();
                    widgets.active.fg_stroke = Stroke::new(1.0, TEXT);
                    widgets.active.bg_stroke = Stroke::new(1.5, ACCENT_TEXT);
                }
                ButtonKind::Secondary => {
                    widgets.inactive.weak_bg_fill = FIELD.resolve();
                    widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_DIM);
                    widgets.inactive.bg_stroke = Stroke::new(1.0, FIELD_BORDER);
                    widgets.hovered.weak_bg_fill = HOVER.resolve();
                    widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT);
                    widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT);
                    widgets.active.weak_bg_fill = PRESSED.resolve();
                    widgets.active.fg_stroke = Stroke::new(1.0, TEXT);
                    widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
                }
                ButtonKind::Ghost => {
                    widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
                    widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_DIM);
                    widgets.inactive.bg_stroke = Stroke::NONE;
                    widgets.hovered.weak_bg_fill = HOVER.resolve();
                    widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT);
                    widgets.hovered.bg_stroke = Stroke::NONE;
                    widgets.active.weak_bg_fill = PRESSED.resolve();
                    widgets.active.fg_stroke = Stroke::new(1.0, TEXT);
                    widgets.active.bg_stroke = Stroke::NONE;
                }
                ButtonKind::DangerOutline => {
                    widgets.inactive.weak_bg_fill = CARD.resolve();
                    widgets.inactive.fg_stroke = Stroke::new(1.0, DANGER);
                    widgets.inactive.bg_stroke = Stroke::new(1.0, DANGER);
                    widgets.hovered.weak_bg_fill = DANGER_BG.resolve();
                    widgets.hovered.fg_stroke = Stroke::new(1.0, DANGER);
                    widgets.hovered.bg_stroke = Stroke::new(1.5, DANGER);
                    widgets.active.weak_bg_fill = DANGER_BG.resolve();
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
    ThemedButton {
        text,
        kind: ButtonKind::Primary,
        wide: false,
    }
}

pub fn outline(text: &str) -> ThemedButton<'_> {
    ThemedButton {
        text,
        kind: ButtonKind::Outline,
        wide: false,
    }
}

pub fn secondary(text: &str) -> ThemedButton<'_> {
    ThemedButton {
        text,
        kind: ButtonKind::Secondary,
        wide: false,
    }
}

pub fn action(text: &str) -> ThemedButton<'_> {
    ThemedButton {
        text,
        kind: ButtonKind::Ghost,
        wide: false,
    }
}

pub fn danger_outline(text: &str) -> ThemedButton<'_> {
    ThemedButton {
        text,
        kind: ButtonKind::DangerOutline,
        wide: false,
    }
}

/// Маленькая «×» для удаления строки списка: подсвечивается красным.
pub fn remove_icon(ui: &mut Ui) -> Response {
    ui.scope(|ui| {
        ui.spacing_mut().button_padding = vec2(5.0, 1.0);
        let widgets = &mut ui.style_mut().visuals.widgets;
        widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
        widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_FAINT);
        widgets.inactive.bg_stroke = Stroke::NONE;
        widgets.hovered.weak_bg_fill = DANGER_BG.resolve();
        widgets.hovered.fg_stroke = Stroke::new(1.0, DANGER);
        widgets.hovered.bg_stroke = Stroke::NONE;
        widgets.active.weak_bg_fill = DANGER_BG.resolve();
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
            .fill(DANGER_BG.resolve())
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
    let fill: Color32 = if response.is_pointer_button_down_on() {
        PRESSED.resolve()
    } else if response.hovered() {
        HOVER.resolve()
    } else if selected {
        CARD.resolve()
    } else {
        Color32::TRANSPARENT
    };
    let stroke = if response.has_focus() || selected || response.hovered() {
        Stroke::new(1.0, ACCENT)
    } else {
        Stroke::NONE
    };
    ui.painter()
        .rect(rect, RADIUS_SM, fill, stroke, StrokeKind::Inside);

    let inner = rect.shrink2(vec2(10.0, 5.0));
    let title_rect = Rect::from_min_max(inner.min, pos2(inner.right(), inner.top() + 17.0));
    let subtitle_rect = Rect::from_min_max(pos2(inner.left(), inner.top() + 17.0), inner.max);
    let title_elided = paint_line(
        ui.painter(),
        title_rect,
        title,
        FontId::proportional(13.5),
        if selected { ACCENT_TEXT } else { TEXT },
        Align2::LEFT_CENTER,
    );
    let subtitle_elided = paint_line(
        ui.painter(),
        subtitle_rect,
        subtitle,
        FontId::proportional(11.5),
        TEXT_FAINT,
        Align2::LEFT_CENTER,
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
    color: impl Into<Color32>,
    align: Align2,
) -> bool {
    let color = color.into();
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap.max_width = rect.width();
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = painter.layout_job(job);
    let position = align
        .anchor_size(align.pos_in_rect(&rect), galley.size())
        .min;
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
                egui::Label::new(
                    RichText::new(value)
                        .size(32.0)
                        .monospace()
                        .color(ACCENT_TEXT),
                )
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
    fn all_themes_hold_contrast() {
        for theme in Theme::ALL {
            let p = theme.palette();
            for surface in [
                p.canvas, p.dock, p.chrome, p.card, p.field, p.hover, p.pressed,
            ] {
                for text in [p.text, p.text_dim, p.text_faint] {
                    assert!(
                        contrast(text, surface) >= 4.5,
                        "{theme:?}: недостаточный контраст текста"
                    );
                }
            }
            assert!(contrast(p.accent_text, p.card) >= 4.5, "{theme:?}");
            assert!(contrast(p.primary_text, p.primary_bg) >= 4.5, "{theme:?}");
            assert!(
                contrast(p.primary_text, p.primary_hover) >= 4.5,
                "{theme:?}"
            );
            assert!(
                contrast(p.primary_text, p.primary_pressed) >= 4.5,
                "{theme:?}"
            );
            assert!(contrast(p.danger, p.danger_bg) >= 4.5, "{theme:?}");
            assert!(contrast(p.danger, p.card) >= 4.5, "{theme:?}");
            assert!(contrast(p.danger, p.hover) >= 4.5, "{theme:?}");
            assert!(contrast(p.warning, p.warning_bg) >= 4.5, "{theme:?}");
        }
    }

    #[test]
    fn theme_slugs_roundtrip() {
        for theme in Theme::ALL {
            assert_eq!(Theme::from_slug(theme.slug()), Some(theme));
        }
        assert_eq!(Theme::from_slug("unknown"), None);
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
