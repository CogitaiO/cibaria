//! Темы Cibaria: палитры, токены и кадры egui.

use std::cell::Cell;
use std::sync::Arc;

use eframe::egui::{
    self, epaint::text::VariationCoords, pos2, vec2, Align2, Color32, FontData, FontDefinitions,
    FontFamily, FontId, FontTweak, Frame, Margin, Painter, Rect, Response, RichText, Sense, Shadow,
    Stroke, StrokeKind, Ui, WidgetInfo,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    SoftDark,
    Black,
    Warm,
    LightWarm,
}

impl Theme {
    pub const ALL: [Self; 4] = [Self::SoftDark, Self::Black, Self::Warm, Self::LightWarm];

    pub const fn label(self) -> &'static str {
        match self {
            Self::SoftDark => "Мягкая тёмная",
            Self::Black => "Глубокий чёрный",
            Self::Warm => "Тёплая",
            Self::LightWarm => "Светлая тёплая",
        }
    }

    pub const fn slug(self) -> &'static str {
        match self {
            Self::SoftDark => "soft-dark",
            Self::Black => "black",
            Self::Warm => "warm",
            Self::LightWarm => "light-warm",
        }
    }

    /// Светлая тема задаёт светлые `egui::Visuals`; три тёмные — тёмные.
    pub const fn is_light(self) -> bool {
        matches!(self, Self::LightWarm)
    }

    pub fn from_slug(slug: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|theme| theme.slug() == slug)
    }

    fn palette(self) -> Palette {
        match self {
            Self::SoftDark => SOFT_DARK,
            Self::Black => BLACK,
            Self::Warm => WARM,
            Self::LightWarm => LIGHT_WARM,
        }
    }

    /// Три кружка для меню темы: фон, карточка, акцент.
    pub fn swatches(self) -> [Color32; 3] {
        let p = self.palette();
        [p.canvas, p.card, p.accent]
    }
}

/// Расчётный режим. Его акцент — второй акцент поверх темы, не замена.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Amino,
    Bread,
    Lab,
}

impl Mode {
    pub const ALL: [Self; 3] = [Self::Amino, Self::Bread, Self::Lab];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Amino => "КРАС и БЦ",
            Self::Bread => "BreadCalc",
            Self::Lab => "Анализ сырья",
        }
    }

    pub const fn eyebrow(self) -> &'static str {
        match self {
            Self::Amino => "РЕЖИМ · КРАС/БЦ",
            Self::Bread => "РЕЖИМ · BREADCALC",
            Self::Lab => "РЕЖИМ · ЛАБОРАТОРИЯ",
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
    card_top_highlight: Color32,
    card_bottom_shade: Color32,
    card_shadow: Color32,
    group_fill: Color32,
    group_header: Color32,
    group_border: Color32,
    edge: Color32,
    /// Каретка и цвет ввода в поле.
    caret: Color32,
    /// Тень пина на полотне; у тёмных тем прозрачная, вид не меняется.
    pin_shadow: Color32,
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
    card_top_highlight: Color32::from_rgba_unmultiplied_const(255, 255, 255, 10),
    card_bottom_shade: Color32::from_black_alpha(28),
    card_shadow: Color32::from_black_alpha(38),
    group_fill: rgb(0x2E2E38),
    group_header: rgb(0x33333E),
    group_border: rgb(0x78788C),
    edge: rgb(0x8E8EA0),
    caret: rgb(0xC0DEFF),
    pin_shadow: Color32::TRANSPARENT,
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
    card_top_highlight: Color32::from_rgba_unmultiplied_const(255, 255, 255, 12),
    card_bottom_shade: Color32::from_black_alpha(40),
    card_shadow: Color32::from_black_alpha(55),
    group_fill: rgb(0x101014),
    group_header: rgb(0x16161C),
    group_border: rgb(0x606078),
    edge: rgb(0x7A7A8E),
    caret: rgb(0xC0DEFF),
    pin_shadow: Color32::TRANSPARENT,
};

#[derive(Clone, Copy)]
struct ModePalette {
    accent: Color32,
    text: Color32,
    soft: Color32,
}

const fn mode_palette(theme: Theme, mode: Mode) -> ModePalette {
    match (theme, mode) {
        (Theme::SoftDark, Mode::Amino) => ModePalette {
            accent: rgb(0x8A9AE8),
            text: rgb(0xBEC8FC),
            soft: rgb(0x313447),
        },
        (Theme::Black, Mode::Amino) => ModePalette {
            accent: rgb(0x9BA9FF),
            text: rgb(0xC9D1FF),
            soft: rgb(0x22243A),
        },
        (Theme::Warm, Mode::Amino) => ModePalette {
            accent: rgb(0x8FA2F2),
            text: rgb(0xC9D1FF),
            soft: rgb(0x2B2B3C),
        },
        (Theme::SoftDark, Mode::Bread) => ModePalette {
            accent: rgb(0xD9A066),
            text: rgb(0xF2C996),
            soft: rgb(0x3B332A),
        },
        (Theme::Black, Mode::Bread) => ModePalette {
            accent: rgb(0xE0A96D),
            text: rgb(0xF7D9A3),
            soft: rgb(0x332A20),
        },
        (Theme::Warm, Mode::Bread) => ModePalette {
            accent: rgb(0xE0A96D),
            text: rgb(0xF7D9A3),
            soft: rgb(0x3A3024),
        },
        (Theme::SoftDark, Mode::Lab) => ModePalette {
            accent: rgb(0x7AD1C4),
            text: rgb(0xC8F4EC),
            soft: rgb(0x263C38),
        },
        (Theme::Black, Mode::Lab) => ModePalette {
            accent: rgb(0x86DDD0),
            text: rgb(0xD0F7F0),
            soft: rgb(0x132B28),
        },
        (Theme::Warm, Mode::Lab) => ModePalette {
            accent: rgb(0x8AD4C4),
            text: rgb(0xD2F2EA),
            soft: rgb(0x203833),
        },
        (Theme::LightWarm, Mode::Amino) => ModePalette {
            accent: rgb(0x354989),
            text: rgb(0x2E4178),
            soft: rgb(0xE3E7F4),
        },
        (Theme::LightWarm, Mode::Bread) => ModePalette {
            accent: rgb(0x8A431E),
            text: rgb(0x7C3A16),
            soft: rgb(0xF6E4D7),
        },
        (Theme::LightWarm, Mode::Lab) => ModePalette {
            accent: rgb(0x0B5D58),
            text: rgb(0x0A544F),
            soft: rgb(0xDDEBE7),
        },
    }
}

pub fn mode_accent(mode: Mode) -> Color32 {
    mode_palette(current_theme(), mode).accent
}

pub fn mode_text(mode: Mode) -> Color32 {
    mode_palette(current_theme(), mode).text
}

pub fn mode_soft(mode: Mode) -> Color32 {
    mode_palette(current_theme(), mode).soft
}

// ── Графики ─────────────────────────────────────────────────────────────────

/// Цвет сетки радара и спарклайна.
pub fn chart_grid() -> Color32 {
    with_alpha(TEXT_FAINT.resolve(), 36)
}

/// Цвет осей графика: заметнее сетки, но бледнее подписей.
pub fn chart_axis() -> Color32 {
    with_alpha(TEXT_FAINT.resolve(), 72)
}

/// Подписи шкалы. На светлой теме — плотный цвет, чтобы не растворяться
/// в бумаге; на тёмных темах прежняя мягкая прозрачность.
pub fn chart_label() -> Color32 {
    if current_theme().is_light() {
        TEXT_FAINT.resolve()
    } else {
        with_alpha(TEXT_FAINT.resolve(), 120)
    }
}

/// Основная серия графика: аминокислотный акцент.
pub fn chart_primary() -> Color32 {
    mode_accent(Mode::Amino)
}

/// Вторая серия графика: тёплый акцент BreadCalc.
pub fn chart_secondary() -> Color32 {
    mode_accent(Mode::Bread)
}

/// Сегмент потерь в балансе массы. Подготовка — серый, упёк — золотой,
/// усушка — красноватый, крошка — светлый серый. Готовый выход рисуется
/// отдельно, `chart_secondary`.
pub fn chart_loss(index: usize) -> Color32 {
    let (color, alpha) = match index {
        0 => (TEXT_FAINT.resolve(), 110),
        1 => (WARNING.resolve(), 170),
        2 => (DANGER.resolve(), 130),
        _ => (TEXT_DIM.resolve(), 150),
    };
    with_alpha(color, alpha)
}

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
    card_top_highlight: Color32::from_rgba_unmultiplied_const(255, 255, 255, 9),
    card_bottom_shade: Color32::from_black_alpha(28),
    card_shadow: Color32::from_black_alpha(36),
    group_fill: rgb(0x201A15),
    group_header: rgb(0x261F19),
    group_border: rgb(0x7A644E),
    edge: rgb(0x9C846D),
    caret: rgb(0xC0DEFF),
    pin_shadow: Color32::TRANSPARENT,
};

/// Светлая тёплая тема: ванильная бумага, тёплый белый и тёмный янтарь.
/// Тёмный текст и тёмные акценты держат контраст на всех поверхностях.
const LIGHT_WARM: Palette = Palette {
    canvas: rgb(0xFFF7E4),
    dock: rgb(0xFAECCF),
    chrome: rgb(0xFAECCF),
    card: rgb(0xFFFDF7),
    card_border: rgb(0xD2BC92),
    field: rgb(0xFFFFFF),
    field_border: rgb(0x9B7F52),
    separator: rgb(0xE2D0A9),
    hover: rgb(0xF5E9D2),
    pressed: rgb(0xF3E6CD),
    text: rgb(0x2C2519),
    text_dim: rgb(0x6E5B42),
    text_faint: rgb(0x776141),
    accent: rgb(0x80510B),
    accent_text: rgb(0x6A4309),
    primary_bg: rgb(0x80510B),
    primary_hover: rgb(0x8E5B0D),
    primary_pressed: rgb(0x6F450A),
    primary_text: rgb(0xFFFFFF),
    danger: rgb(0xA3231F),
    warning: rgb(0x7A5200),
    danger_bg: rgb(0xFBE4E0),
    warning_bg: rgb(0xFBF0D2),
    card_top_highlight: Color32::from_rgba_unmultiplied_const(255, 255, 255, 120),
    card_bottom_shade: Color32::from_black_alpha(18),
    card_shadow: Color32::from_black_alpha(30),
    group_fill: rgb(0xFBF0D8),
    group_header: rgb(0xF5E3C1),
    group_border: rgb(0x9A7948),
    edge: rgb(0x7A5B32),
    caret: rgb(0x80510B),
    pin_shadow: Color32::from_black_alpha(22),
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
    CardTopHighlight,
    CardBottomShade,
    CardShadow,
    GroupFill,
    GroupHeader,
    GroupBorder,
    Edge,
    PinShadow,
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
            Token::CardTopHighlight => self.card_top_highlight,
            Token::CardBottomShade => self.card_bottom_shade,
            Token::CardShadow => self.card_shadow,
            Token::GroupFill => self.group_fill,
            Token::GroupHeader => self.group_header,
            Token::GroupBorder => self.group_border,
            Token::Edge => self.edge,
            Token::PinShadow => self.pin_shadow,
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
pub const CARD_TOP_HIGHLIGHT: ThemeColor = ThemeColor(Token::CardTopHighlight);
pub const CARD_BOTTOM_SHADE: ThemeColor = ThemeColor(Token::CardBottomShade);
pub const CARD_SHADOW: ThemeColor = ThemeColor(Token::CardShadow);
/// Подложка группы на полотне: чуть светлее фона, темнее карточки.
pub const GROUP_FILL: ThemeColor = ThemeColor(Token::GroupFill);
/// Шапка группы, за которую её перетаскивают.
pub const GROUP_HEADER: ThemeColor = ThemeColor(Token::GroupHeader);
/// Обводка рамки группы.
pub const GROUP_BORDER: ThemeColor = ThemeColor(Token::GroupBorder);
/// Пунктир связи-заметки.
pub const EDGE_COLOR: ThemeColor = ThemeColor(Token::Edge);
/// Лёгкая тень пина на полотне; у тёмных тем прозрачная.
pub const PIN_SHADOW: ThemeColor = ThemeColor(Token::PinShadow);

// ── Типографика ─────────────────────────────────────────────────────────────

pub const UI_400: &str = "ui-400";
pub const UI_500: &str = "ui-500";
pub const UI_600: &str = "ui-600";
pub const DISPLAY_600: &str = "display-600";
pub const MONO_400: &str = "mono-400";
pub const MONO_500: &str = "mono-500";

fn family(name: &str) -> FontFamily {
    FontFamily::Name(name.into())
}

/// Literata для «Cibaria» и заголовков экранов.
pub fn display(size: f32) -> FontId {
    FontId::new(size, family(DISPLAY_600))
}

/// Manrope с явным весом: 400, 500 или 600.
pub fn ui(size: f32, weight: u16) -> FontId {
    let name = match weight {
        600.. => UI_600,
        500 => UI_500,
        _ => UI_400,
    };
    FontId::new(size, family(name))
}

/// IBM Plex Mono для чисел, формул и таблиц: 400 или 500.
pub fn mono(size: f32, weight: u16) -> FontId {
    FontId::new(
        size,
        family(if weight >= 500 { MONO_500 } else { MONO_400 }),
    )
}

/// Математический текст: греческие буквы и настоящие нижние/верхние индексы.
///
/// Для моноширинного базового шрифта греческие спаны переводятся на Manrope:
/// IBM Plex Mono почти не содержит греческий алфавит.
pub fn math(text: &str, font: FontId, color: impl Into<Color32>) -> egui::text::LayoutJob {
    let greek = greek_font(&font);
    crate::math::layout(text, font, greek, color.into())
}

/// Математическая подпись с переносом по доступной ширине.
pub fn math_label(ui: &mut Ui, text: &str, font: FontId, color: impl Into<Color32>) -> Response {
    let mut job = math(text, font, color);
    job.wrap.max_width = ui.available_width();
    ui.label(job)
}

fn greek_font(font: &FontId) -> FontId {
    let (mono, weight) = match &font.family {
        FontFamily::Name(name) if name.as_ref() == MONO_500 => (true, 500),
        FontFamily::Name(name) if name.as_ref() == MONO_400 => (true, 400),
        FontFamily::Monospace => (true, 400),
        _ => (false, 400),
    };
    if mono {
        ui(font.size, weight)
    } else {
        font.clone()
    }
}

/// Подключает Manrope, Literata и IBM Plex Mono с fallback-цепочкой egui:
/// emoji и редкие символы не должны превращаться в «тофу».
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let manrope = include_bytes!("../../../assets/fonts/Manrope-Variable.ttf");
    let literata = include_bytes!("../../../assets/fonts/Literata-Variable.ttf");
    let plex_regular = include_bytes!("../../../assets/fonts/IBMPlexMono-Regular.ttf");
    let plex_medium = include_bytes!("../../../assets/fonts/IBMPlexMono-Medium.ttf");

    let variable = |bytes: &'static [u8], coords: VariationCoords| {
        FontData::from_static(bytes).tweak(FontTweak {
            coords,
            ..Default::default()
        })
    };
    fonts.font_data.insert(
        "manrope-400".into(),
        Arc::new(variable(manrope, VariationCoords::new([(b"wght", 400.0)]))),
    );
    fonts.font_data.insert(
        "manrope-500".into(),
        Arc::new(variable(manrope, VariationCoords::new([(b"wght", 500.0)]))),
    );
    fonts.font_data.insert(
        "manrope-600".into(),
        Arc::new(variable(manrope, VariationCoords::new([(b"wght", 600.0)]))),
    );
    fonts.font_data.insert(
        "literata-600".into(),
        Arc::new(variable(
            literata,
            VariationCoords::new([(b"wght", 600.0), (b"opsz", 32.0)]),
        )),
    );
    fonts.font_data.insert(
        "plex-400".into(),
        Arc::new(FontData::from_static(plex_regular)),
    );
    fonts.font_data.insert(
        "plex-500".into(),
        Arc::new(FontData::from_static(plex_medium)),
    );

    // Fallback берём из штатного набора egui: Ubuntu покрывает редкие
    // символы, egui-icons — служебные глифы; system_fonts добавит emoji.
    let fallback = |fonts: &FontDefinitions, base: &FontFamily, primary: &str| {
        let mut chain = vec![primary.to_owned()];
        if let Some(defaults) = fonts.families.get(base) {
            chain.extend(defaults.iter().cloned());
        }
        // Hack из штатного набора покрывает стрелки и ●; Ubuntu — № и «»;
        // system_fonts добавит emoji. Дубликаты не нужны.
        if let Some(defaults) = fonts.families.get(&FontFamily::Monospace) {
            for name in defaults {
                if !chain.contains(name) {
                    chain.push(name.clone());
                }
            }
        }
        chain
    };
    let ui_chain = fallback(&fonts, &FontFamily::Proportional, "manrope-400");
    fonts.families.insert(family(UI_400), ui_chain);
    fonts.families.insert(
        family(UI_500),
        fallback(&fonts, &FontFamily::Proportional, "manrope-500"),
    );
    fonts.families.insert(
        family(UI_600),
        fallback(&fonts, &FontFamily::Proportional, "manrope-600"),
    );
    fonts.families.insert(
        family(DISPLAY_600),
        fallback(&fonts, &FontFamily::Proportional, "literata-600"),
    );
    fonts.families.insert(
        family(MONO_400),
        fallback(&fonts, &FontFamily::Monospace, "plex-400"),
    );
    fonts.families.insert(
        family(MONO_500),
        fallback(&fonts, &FontFamily::Monospace, "plex-500"),
    );

    // Базовые семейства тоже ведём через новые шрифты: так системные
    // контролы egui (подсказки, меню) выглядят согласованно.
    fonts.families.insert(
        FontFamily::Proportional,
        fallback(&fonts, &FontFamily::Proportional, "manrope-400"),
    );
    fonts.families.insert(
        FontFamily::Monospace,
        fallback(&fonts, &FontFamily::Monospace, "plex-400"),
    );

    ctx.set_fonts(fonts);
}

pub const RADIUS_SM: u8 = 7;
pub const RADIUS: u8 = 10;
pub const RADIUS_LG: u8 = 14;

/// Базовые визуалы, шрифты и метрики для текущей темы.
pub fn install(ctx: &egui::Context) {
    install_fonts(ctx);
    apply_theme(ctx);
}

/// Подложка выделения текста: на светлой теме — тёплая вуаль, поверх которой
/// остаётся тёмный текст; на тёмных — прежний затемнённый акцент.
fn selection_bg(theme: Theme, p: Palette) -> Color32 {
    if theme.is_light() {
        lerp_color(p.field, p.accent, 0.18)
    } else {
        p.accent.linear_multiply(0.35)
    }
}

fn selection_text(theme: Theme, p: Palette) -> Color32 {
    if theme.is_light() {
        // Этот же цвет egui берёт для рамки поля в фокусе: янтарь читается
        // и на выделении текста, и на белом поле.
        p.accent
    } else {
        p.accent_text
    }
}

/// Затемнение под модальным окном: на светлой теме мягче, но всё ещё
/// отделяет карточку от фона.
pub fn backdrop() -> Color32 {
    if current_theme().is_light() {
        Color32::from_black_alpha(96)
    } else {
        Color32::from_black_alpha(150)
    }
}

fn apply_theme(ctx: &egui::Context) {
    let theme = current_theme();
    let p = palette();
    ctx.set_theme(if theme.is_light() {
        egui::ThemePreference::Light
    } else {
        egui::ThemePreference::Dark
    });
    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (egui::TextStyle::Body, ui(14.0, 400)),
            (egui::TextStyle::Button, ui(13.5, 600)),
            (egui::TextStyle::Small, ui(11.5, 400)),
            (egui::TextStyle::Monospace, mono(12.5, 400)),
            (egui::TextStyle::Heading, display(24.0)),
        ]
        .into();
        style.animation_time = crate::motion::duration(0.12);
        style.visuals = if theme.is_light() {
            egui::Visuals::light()
        } else {
            egui::Visuals::dark()
        };
        let v = &mut style.visuals;
        v.panel_fill = p.canvas;
        v.window_fill = p.card;
        v.extreme_bg_color = p.field;
        v.text_edit_bg_color = Some(p.field);
        v.faint_bg_color = p.dock;
        v.window_stroke = Stroke::new(1.0, p.card_border);
        v.error_fg_color = p.danger;
        v.warn_fg_color = p.warning;
        v.text_cursor.stroke = Stroke::new(2.0, p.caret);
        v.selection.bg_fill = selection_bg(theme, p);
        v.selection.stroke = Stroke::new(1.0, selection_text(theme, p));
        v.ime_composition.active_underline_stroke = Stroke::new(1.0, p.accent);
        v.ime_composition.inactive_underline_stroke = Stroke::new(1.0, p.text_faint);
        if theme.is_light() {
            // Мягкая тень светлой карточки вместо стандартной тяжёлой тени egui.
            let shadow = Shadow {
                offset: [0, 4],
                blur: 18,
                spread: 0,
                color: p.card_shadow,
            };
            v.window_shadow = shadow;
            v.popup_shadow = shadow;
        }

        v.widgets.noninteractive.bg_fill = p.card;
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text_dim);
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.card_border);

        v.widgets.inactive.bg_fill = p.field;
        v.widgets.inactive.weak_bg_fill = p.field;
        // На светлой теме ползунок прокрутки берёт цвет текста; приглушённый
        // оттенок делает его заметным, но не чёрной полосой.
        v.widgets.inactive.fg_stroke =
            Stroke::new(1.0, if theme.is_light() { p.text_dim } else { p.text });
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
        // На светлой теме подложка поля белая, поэтому ползунок берёт цвет
        // текста и становится чуть уже. У тёмных тем прежний вид.
        style.spacing.scroll.bar_width = if theme.is_light() { 6.0 } else { 9.0 };
        style.spacing.scroll.floating = false;
        style.spacing.scroll.foreground_color = theme.is_light();
    });
}

pub fn set_theme(ctx: &egui::Context, theme: Theme) {
    CURRENT_THEME.with(|current| current.set(theme));
    apply_theme(ctx);
    ctx.request_repaint();
}

fn theme_row(ui: &mut Ui, theme: Theme, current: Theme) -> bool {
    let width = ui.available_width().max(210.0);
    let (rect, response) = ui.allocate_exact_size(vec2(width, 32.0), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::Role::RadioButton,
            ui.is_enabled(),
            theme == current,
            theme.label(),
        )
    });
    let selected = theme == current;
    let fill = if response.is_pointer_button_down_on() {
        PRESSED.resolve()
    } else if response.hovered() || response.has_focus() {
        HOVER.resolve()
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, RADIUS_SM, fill);
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect,
            RADIUS_SM,
            Stroke::new(1.0, ACCENT.resolve()),
            StrokeKind::Inside,
        );
    }

    let x = rect.left() + 8.0;
    for (index, color) in theme.swatches().into_iter().enumerate() {
        let center = pos2(x + 6.0 + index as f32 * 13.0, rect.center().y);
        ui.painter().circle_filled(center, 6.0, color);
        ui.painter()
            .circle_stroke(center, 6.0, Stroke::new(1.0, CARD_BORDER.resolve()));
    }
    let text_rect = Rect::from_min_max(
        pos2(rect.left() + 54.0, rect.top()),
        pos2(rect.right() - 26.0, rect.bottom()),
    );
    paint_line(
        ui.painter(),
        text_rect,
        theme.label(),
        self::ui(13.0, if selected { 600 } else { 400 }),
        if selected { ACCENT_TEXT } else { TEXT },
        Align2::LEFT_CENTER,
    );
    if selected {
        crate::icons::paint(
            ui.painter(),
            Rect::from_center_size(pos2(rect.right() - 16.0, rect.center().y), vec2(14.0, 14.0)),
            crate::icons::Icon::Check,
            ACCENT_TEXT.resolve(),
        );
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("Фон / карточка / акцент")
        .clicked()
}

/// Компактное меню выбора темы для шапки.
pub fn theme_menu(ui: &mut Ui) {
    let current = current_theme();
    let mut chosen = None;
    let mut reduce = !crate::motion::enabled();
    let mut about = false;
    let button = ui
        .push_id("theme-menu-button", |ui| {
            ui.add(
                crate::icons::IconButton::new(crate::icons::Icon::Theme, "Оформление приложения")
                    .size(17.0),
            )
        })
        .inner;
    egui::Popup::menu(&button)
        // Не закрываем меню на нажатие: иначе отпускание кнопки успевало
        // попасть в вкладку под меню и переключить её.
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.set_min_width(240.0);
            for theme in Theme::ALL {
                if theme_row(ui, theme, current) {
                    chosen = Some(theme);
                    ui.close();
                }
            }
            ui.add_space(4.0);
            ui.separator();
            if ui
                .checkbox(&mut reduce, "Уменьшить анимацию")
                .on_hover_text("Отключить декоративные переходы")
                .changed()
            {
                crate::motion::set_enabled(!reduce);
                crate::settings::save_reduce_motion(reduce);
                apply_theme(ui.ctx());
                ui.ctx().request_repaint();
            }
            ui.add_space(2.0);
            if ui.button("О Cibaria…").clicked() {
                about = true;
                ui.close();
            }
        });
    if let Some(theme) = chosen {
        if theme != current {
            set_theme(ui.ctx(), theme);
            crate::settings::save_theme(theme);
            crate::toast::success(ui.ctx(), "Тема изменена");
        }
    }
    if about {
        crate::about::open(ui.ctx());
    }
}

pub fn chrome_frame() -> Frame {
    Frame::NONE
        .fill(CHROME.resolve())
        .inner_margin(Margin::symmetric(16, 6))
}

/// Шапка рабочей папки: нижний отступ убран, чтобы вкладки стояли на кромке
/// полосы без зазора.
pub fn chrome_header_frame() -> Frame {
    Frame::NONE.fill(CHROME.resolve()).inner_margin(Margin {
        left: 16,
        right: 16,
        top: 6,
        bottom: 0,
    })
}

pub fn panel_frame() -> Frame {
    Frame::NONE
        .fill(DOCK.resolve())
        .inner_margin(16)
        .stroke(Stroke::new(1.0, CARD_BORDER.resolve()))
}

/// Единый внешний отступ основной колонки на экранах расчётов.
pub const MAIN_COLUMN_MARGIN: i8 = 20;

/// Основная колонка КРАС/БЦ, BreadCalc и лаборатории.
pub fn main_column_frame() -> Frame {
    Frame::NONE
        .fill(CANVAS.resolve())
        .inner_margin(MAIN_COLUMN_MARGIN)
}

/// Общая рамка модалок: карточка с более глубокой тенью.
pub fn modal_frame() -> Frame {
    card_frame().inner_margin(24).shadow(Shadow {
        offset: [0, 4],
        blur: 22,
        spread: 0,
        color: CARD_SHADOW.resolve(),
    })
}

pub enum ConfirmAction {
    Open,
    Confirmed,
    Cancelled,
}

/// Подтверждение destructive-действия. Escape и клик вне окна — отмена.
pub fn confirm_modal(
    ctx: &egui::Context,
    id: &str,
    title: &str,
    body: &str,
    confirm_label: &str,
    opened_at: std::time::Instant,
) -> ConfirmAction {
    let progress = overlay_progress(opened_at);
    if progress < 1.0 {
        ctx.request_repaint();
    }
    let mut confirmed = false;
    let mut cancelled = false;
    let modal = egui::Modal::new(egui::Id::unique(id))
        .frame(modal_frame())
        .backdrop_color(backdrop())
        .show(ctx, |ui| {
            ui.set_width(440.0);
            ui.set_opacity(progress);
            ui.add_space((1.0 - progress) * 8.0);
            ui.label(RichText::new(title).font(display(24.0)));
            ui.add_space(8.0);
            ui.label(
                RichText::new(body)
                    .font(self::ui(13.0, 400))
                    .color(TEXT_DIM),
            );
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if ui.add(danger_outline(confirm_label)).clicked() {
                    confirmed = true;
                }
                if ui.add(action("Отмена")).clicked() {
                    cancelled = true;
                }
            });
        });
    if modal.should_close() {
        cancelled = true;
    }
    if confirmed {
        ConfirmAction::Confirmed
    } else if cancelled {
        ConfirmAction::Cancelled
    } else {
        ConfirmAction::Open
    }
}

/// 0…1 для появления модалки: fade + подъём 8 px за 200 мс.
pub fn overlay_progress(started: std::time::Instant) -> f32 {
    if !crate::motion::enabled() {
        return 1.0;
    }
    (started.elapsed().as_secs_f32() / crate::motion::OVERLAY).clamp(0.0, 1.0)
}

pub fn card_frame() -> Frame {
    Frame::NONE
        .fill(CARD.resolve())
        .stroke(Stroke::new(1.0, CARD_BORDER.resolve()))
        .corner_radius(RADIUS_LG)
        .inner_margin(20)
        .shadow(Shadow {
            offset: [0, 2],
            blur: 9,
            spread: 0,
            color: CARD_SHADOW.resolve(),
        })
}

/// Карточка с глубиной: мягкая тень, светлая кромка сверху и тёмная снизу.
pub fn card<R>(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    let response = card_frame().show(ui, add_contents);
    paint_card_depth(ui.painter(), response.response.rect);
    response
}

/// Компактная карточка для плотных таблиц.
pub fn card_compact<R>(
    ui: &mut Ui,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<R> {
    let response = card_frame()
        .inner_margin(egui::Margin::same(14))
        .show(ui, add_contents);
    paint_card_depth(ui.painter(), response.response.rect);
    response
}

/// Глубина для карточек, нарисованных вручную (например, недавние папки).
pub fn paint_card_depth(painter: &Painter, rect: Rect) {
    let radius = RADIUS_LG as f32;
    let top = Rect::from_min_max(rect.min, pos2(rect.max.x, rect.center().y));
    let bottom = Rect::from_min_max(pos2(rect.min.x, rect.center().y), rect.max);
    painter.with_clip_rect(top).rect_stroke(
        rect.shrink(0.5),
        radius,
        Stroke::new(1.0, CARD_TOP_HIGHLIGHT.resolve()),
        StrokeKind::Inside,
    );
    painter.with_clip_rect(bottom).rect_stroke(
        rect.shrink(0.5),
        radius,
        Stroke::new(1.0, CARD_BOTTOM_SHADE.resolve()),
        StrokeKind::Inside,
    );
}

pub fn faint(ui: &mut Ui, text: impl Into<String>) {
    ui.label(
        RichText::new(text)
            .font(self::ui(12.0, 400))
            .color(TEXT_FAINT),
    );
}

pub fn section_title(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(self::ui(16.0, 600)));
}

/// Заголовок сворачиваемой секции. Возвращает `Response`, но переключает
/// `open` сам: так одинаково работают мышь, Enter и Space.
pub fn collapsible_section(ui: &mut Ui, title: &str, open: &mut bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), *open, title)
    });
    let hover_t = ui.ctx().animate_bool_with_time(
        response.id.with("hover"),
        response.hovered(),
        crate::motion::duration(crate::motion::HOVER),
    );
    let fill = if response.is_pointer_button_down_on() {
        PRESSED.resolve()
    } else {
        lerp_color(Color32::TRANSPARENT, HOVER.resolve(), hover_t * 0.7)
    };
    if fill.a() > 0 {
        ui.painter().rect_filled(rect, RADIUS_SM, fill);
    }
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect.shrink(1.0),
            RADIUS_SM,
            Stroke::new(1.0, ACCENT.resolve()),
            StrokeKind::Inside,
        );
    }
    let chevron =
        Rect::from_center_size(pos2(rect.right() - 10.0, rect.center().y), vec2(14.0, 14.0));
    crate::icons::paint(
        ui.painter(),
        chevron,
        if *open {
            crate::icons::Icon::ChevronDown
        } else {
            crate::icons::Icon::ChevronRight
        },
        if response.hovered() {
            TEXT_DIM.resolve()
        } else {
            TEXT_FAINT.resolve()
        },
    );
    let title_rect = Rect::from_min_max(rect.min, pos2(rect.right() - 22.0, rect.bottom()));
    paint_line(
        ui.painter(),
        title_rect,
        title,
        self::ui(16.0, 600),
        TEXT,
        Align2::LEFT_CENTER,
    );
    if response.clicked() {
        *open = !*open;
    }
    response.on_hover_text(if *open {
        "Свернуть раздел"
    } else {
        "Развернуть раздел"
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    enabled: bool,
    busy: bool,
    icon: Option<crate::icons::Icon>,
}

impl<'a> ThemedButton<'a> {
    /// Растянуть кнопку на доступную ширину.
    pub fn wide(mut self) -> Self {
        self.wide = true;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }

    pub fn icon(mut self, icon: crate::icons::Icon) -> Self {
        self.icon = Some(icon);
        self
    }
}

pub(crate) fn lerp_color(from: Color32, to: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(
        mix(from.r(), to.r()),
        mix(from.g(), to.g()),
        mix(from.b(), to.b()),
        mix(from.a(), to.a()),
    )
}

/// Тот же цвет с другой прозрачностью. Нужен графикам и мягким подсветкам.
pub fn with_alpha(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

struct ButtonColors {
    fill: Color32,
    stroke: Color32,
    text: Color32,
    hover_fill: Color32,
    hover_stroke: Color32,
    hover_text: Color32,
}

/// Цвет внутреннего штриха фокуса. У основной кнопки заливка того же
/// янтарного оттенка, что и ACCENT, поэтому ей нужен контрастный штрих.
fn focus_stroke(kind: ButtonKind) -> Color32 {
    match kind {
        ButtonKind::Primary => PRIMARY_TEXT.resolve(),
        _ => ACCENT.resolve(),
    }
}

fn button_pressed_fill(kind: ButtonKind) -> Color32 {
    match kind {
        ButtonKind::Primary => PRIMARY_PRESSED.resolve(),
        ButtonKind::DangerOutline => DANGER_BG.resolve(),
        _ => PRESSED.resolve(),
    }
}

fn button_colors(kind: ButtonKind) -> ButtonColors {
    match kind {
        ButtonKind::Primary => ButtonColors {
            fill: PRIMARY_BG.resolve(),
            stroke: Color32::TRANSPARENT,
            text: PRIMARY_TEXT.resolve(),
            hover_fill: PRIMARY_HOVER.resolve(),
            hover_stroke: Color32::TRANSPARENT,
            hover_text: PRIMARY_TEXT.resolve(),
        },
        ButtonKind::Outline => ButtonColors {
            fill: CARD.resolve(),
            stroke: ACCENT.resolve(),
            text: ACCENT_TEXT.resolve(),
            hover_fill: HOVER.resolve(),
            hover_stroke: ACCENT_TEXT.resolve(),
            hover_text: TEXT.resolve(),
        },
        ButtonKind::Secondary => ButtonColors {
            fill: FIELD.resolve(),
            stroke: FIELD_BORDER.resolve(),
            text: TEXT_DIM.resolve(),
            hover_fill: HOVER.resolve(),
            hover_stroke: ACCENT.resolve(),
            hover_text: TEXT.resolve(),
        },
        ButtonKind::Ghost => ButtonColors {
            fill: Color32::TRANSPARENT,
            stroke: Color32::TRANSPARENT,
            text: TEXT_DIM.resolve(),
            hover_fill: HOVER.resolve(),
            hover_stroke: Color32::TRANSPARENT,
            hover_text: TEXT.resolve(),
        },
        ButtonKind::DangerOutline => ButtonColors {
            fill: CARD.resolve(),
            stroke: DANGER.resolve(),
            text: DANGER.resolve(),
            hover_fill: DANGER_BG.resolve(),
            hover_stroke: DANGER.resolve(),
            hover_text: DANGER.resolve(),
        },
    }
}

impl egui::Widget for ThemedButton<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let allowed = self.enabled && ui.is_enabled();
        if !allowed {
            return ui
                .scope(|ui| {
                    ui.disable();
                    self.body(ui, false)
                })
                .inner;
        }
        self.body(ui, true)
    }
}

impl ThemedButton<'_> {
    fn body(self, ui: &mut Ui, enabled: bool) -> Response {
        let colors = button_colors(self.kind);
        let font = self::ui(13.5, 600);
        let icon_gap = if self.icon.is_some() || self.busy {
            25.0
        } else {
            0.0
        };
        let text_galley =
            ui.painter()
                .layout_no_wrap(self.text.to_owned(), font.clone(), colors.text);
        let desired = (text_galley.size().x + icon_gap + 30.0).max(84.0);
        let width = if self.wide {
            ui.available_width().max(desired)
        } else {
            desired
        };
        let (rect, response) = ui.allocate_exact_size(vec2(width, 34.0), Sense::click());
        response.widget_info(|| {
            WidgetInfo::labeled(
                egui::Role::Button,
                enabled,
                if self.busy {
                    format!("{} (занято)", self.text)
                } else {
                    self.text.to_owned()
                },
            )
        });

        let hovered = enabled && response.hovered();
        let pressed = enabled && response.is_pointer_button_down_on();
        let hover_t = ui.ctx().animate_bool_with_time(
            response.id.with("hover"),
            hovered,
            crate::motion::duration(crate::motion::HOVER),
        );
        let press_t = ui.ctx().animate_bool_with_time(
            response.id.with("press"),
            pressed,
            crate::motion::duration(crate::motion::PRESS),
        );
        let mut fill = lerp_color(colors.fill, colors.hover_fill, hover_t);
        let pressed_fill = button_pressed_fill(self.kind);
        fill = lerp_color(fill, pressed_fill, press_t);
        let stroke_color = lerp_color(colors.stroke, colors.hover_stroke, hover_t);
        let text_color = lerp_color(colors.text, colors.hover_text, hover_t);
        if fill.a() > 0 {
            ui.painter().rect(
                rect,
                RADIUS,
                fill,
                if stroke_color.a() > 0 {
                    Stroke::new(1.0, stroke_color)
                } else {
                    Stroke::NONE
                },
                StrokeKind::Inside,
            );
        } else if stroke_color.a() > 0 {
            ui.painter().rect_stroke(
                rect.shrink(0.5),
                RADIUS,
                Stroke::new(1.0, stroke_color),
                StrokeKind::Inside,
            );
        }
        if response.has_focus() {
            ui.painter().rect_stroke(
                rect.shrink(1.5),
                RADIUS - 1,
                Stroke::new(1.5, focus_stroke(self.kind)),
                StrokeKind::Inside,
            );
        }

        let content_width = text_galley.size().x + icon_gap;
        let left = rect.center().x - content_width * 0.5;
        let offset_y = press_t * 1.0;
        if self.busy {
            let spinner_rect = Rect::from_center_size(
                pos2(left + 7.0, rect.center().y + offset_y),
                vec2(14.0, 14.0),
            );
            ui.put(
                spinner_rect,
                egui::Spinner::new().size(14.0).color(text_color),
            );
        } else if let Some(icon) = self.icon {
            let icon_rect = Rect::from_center_size(
                pos2(left + 8.0, rect.center().y + offset_y),
                vec2(16.0, 16.0),
            );
            crate::icons::paint(ui.painter(), icon_rect, icon, text_color);
        }
        let label_rect = Rect::from_min_max(
            pos2(left + icon_gap, rect.top() + offset_y),
            pos2(rect.right() - 8.0, rect.bottom() + offset_y),
        );
        let elided = paint_line(
            ui.painter(),
            label_rect,
            self.text,
            font,
            text_color,
            Align2::LEFT_CENTER,
        );
        let response = if elided {
            response.on_hover_text(self.text)
        } else {
            response
        };

        if enabled {
            response.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            response
        }
    }
}

fn themed(text: &str, kind: ButtonKind) -> ThemedButton<'_> {
    ThemedButton {
        text,
        kind,
        wide: false,
        enabled: true,
        busy: false,
        icon: None,
    }
}

pub fn primary(text: &str) -> ThemedButton<'_> {
    themed(text, ButtonKind::Primary)
}

pub fn outline(text: &str) -> ThemedButton<'_> {
    themed(text, ButtonKind::Outline)
}

pub fn secondary(text: &str) -> ThemedButton<'_> {
    themed(text, ButtonKind::Secondary)
}

pub fn action(text: &str) -> ThemedButton<'_> {
    themed(text, ButtonKind::Ghost)
}

pub fn danger_outline(text: &str) -> ThemedButton<'_> {
    themed(text, ButtonKind::DangerOutline)
}

/// Маленькая корзина для удаления строки списка.
pub fn remove_icon(ui: &mut Ui) -> Response {
    ui.add(
        crate::icons::IconButton::new(crate::icons::Icon::Trash, "Удалить рецептуру")
            .danger()
            .bare()
            .size(15.0),
    )
}

pub struct RecipeRowResponse {
    pub choice: Response,
    pub remove: Response,
}

/// Строка рецептуры: выбор слева и корзина в фиксированном слоте справа.
///
/// Ширина считается до `horizontal`: иначе стандартный `item_spacing.x`
/// добавляется к сумме ширин и корзина уезжает за правый край.
pub fn recipe_row(ui: &mut Ui, title: &str, subtitle: &str, selected: bool) -> RecipeRowResponse {
    const ICON_SLOT: f32 = 28.0;
    const GAP: f32 = 6.0;
    let row_width = ui.available_width();
    let choice_width = (row_width - ICON_SLOT - GAP).max(80.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        let choice = choice(ui, choice_width, title, subtitle, selected);
        let remove = remove_icon(ui);
        RecipeRowResponse { choice, remove }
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
                ui.label(RichText::new(text).font(self::ui(12.5, 400)).color(DANGER));
            });
    });
}

/// Компактный сегмент переключателя (таблица/радар и т. п.).
///
/// Возвращает обычный `Response`, поэтому сегмент остаётся в Tab-порядке и
/// работает по Enter/Space как кнопка.
pub fn segment(ui: &mut Ui, text: &str, selected: bool) -> Response {
    let font = self::ui(12.0, if selected { 600 } else { 500 });
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font.clone(), TEXT.resolve());
    let width = (galley.size().x + 22.0).max(58.0);
    let (rect, response) = ui.allocate_exact_size(vec2(width, 26.0), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, text)
    });
    let hover_t = ui.ctx().animate_bool_with_time(
        response.id.with("hover"),
        response.hovered(),
        crate::motion::duration(crate::motion::HOVER),
    );
    let fill = if selected {
        with_alpha(ACCENT.resolve(), 30)
    } else if response.is_pointer_button_down_on() {
        PRESSED.resolve()
    } else {
        lerp_color(Color32::TRANSPARENT, HOVER.resolve(), hover_t)
    };
    if fill.a() > 0 {
        ui.painter()
            .rect(rect, RADIUS_SM, fill, Stroke::NONE, StrokeKind::Inside);
    }
    if selected {
        ui.painter().rect_stroke(
            rect.shrink(0.5),
            RADIUS_SM,
            Stroke::new(1.0, with_alpha(ACCENT.resolve(), 130)),
            StrokeKind::Inside,
        );
    } else {
        ui.painter().rect_stroke(
            rect.shrink(0.5),
            RADIUS_SM,
            Stroke::new(1.0, with_alpha(TEXT_FAINT.resolve(), 45)),
            StrokeKind::Inside,
        );
    }
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect.shrink(1.5),
            RADIUS_SM - 1,
            Stroke::new(1.0, ACCENT.resolve()),
            StrokeKind::Inside,
        );
    }
    paint_line(
        ui.painter(),
        rect,
        text,
        font,
        if selected {
            ACCENT_TEXT.resolve()
        } else {
            TEXT_DIM.resolve()
        },
        Align2::CENTER_CENTER,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Компактный сегмент в акценте режима: для выбора внутри лабораторной карточки.
pub fn mode_segment(ui: &mut Ui, mode: Mode, text: &str, selected: bool) -> Response {
    let font = self::ui(12.0, if selected { 600 } else { 500 });
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font.clone(), TEXT.resolve());
    let width = (galley.size().x + 22.0).max(54.0);
    let (rect, response) = ui.allocate_exact_size(vec2(width, 26.0), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, text)
    });
    let accent = mode_accent(mode);
    let hover_t = ui.ctx().animate_bool_with_time(
        response.id.with("hover"),
        response.hovered(),
        crate::motion::duration(crate::motion::HOVER),
    );
    let fill = if selected {
        with_alpha(accent, 30)
    } else if response.is_pointer_button_down_on() {
        PRESSED.resolve()
    } else {
        lerp_color(Color32::TRANSPARENT, HOVER.resolve(), hover_t)
    };
    if fill.a() > 0 {
        ui.painter()
            .rect(rect, RADIUS_SM, fill, Stroke::NONE, StrokeKind::Inside);
    }
    ui.painter().rect_stroke(
        rect.shrink(0.5),
        RADIUS_SM,
        Stroke::new(
            1.0,
            if selected {
                with_alpha(accent, 150)
            } else {
                with_alpha(TEXT_FAINT.resolve(), 45)
            },
        ),
        StrokeKind::Inside,
    );
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect.shrink(1.5),
            RADIUS_SM - 1,
            Stroke::new(1.0, accent),
            StrokeKind::Inside,
        );
    }
    paint_line(
        ui.painter(),
        rect,
        text,
        font,
        if selected {
            mode_text(mode)
        } else {
            TEXT_DIM.resolve()
        },
        Align2::CENTER_CENTER,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Компактная карточка выбора в акценте режима.
pub fn mode_choice(
    ui: &mut Ui,
    width: f32,
    mode: Mode,
    title: &str,
    subtitle: &str,
    selected: bool,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(width, 40.0), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, title)
    });
    let hover_t = ui.ctx().animate_bool_with_time(
        response.id.with("hover"),
        response.hovered(),
        crate::motion::duration(crate::motion::HOVER),
    );
    let fill = if selected {
        mode_soft(mode)
    } else if response.is_pointer_button_down_on() {
        PRESSED.resolve()
    } else {
        lerp_color(CARD.resolve(), mode_soft(mode), hover_t)
    };
    ui.painter().rect(
        rect,
        RADIUS_SM,
        fill,
        Stroke::new(
            1.0,
            if selected || response.has_focus() {
                mode_accent(mode)
            } else {
                CARD_BORDER.resolve()
            },
        ),
        StrokeKind::Inside,
    );
    let title_rect = Rect::from_min_max(
        pos2(rect.left() + 10.0, rect.top() + 5.0),
        pos2(rect.right() - 10.0, rect.top() + 21.0),
    );
    let subtitle_rect = Rect::from_min_max(
        pos2(rect.left() + 10.0, rect.top() + 20.0),
        pos2(rect.right() - 10.0, rect.bottom() - 5.0),
    );
    paint_line(
        ui.painter(),
        title_rect,
        title,
        self::ui(12.5, 600),
        if selected {
            mode_text(mode)
        } else {
            TEXT.resolve()
        },
        Align2::LEFT_CENTER,
    );
    paint_line(
        ui.painter(),
        subtitle_rect,
        subtitle,
        self::ui(10.5, 400),
        TEXT_FAINT.resolve(),
        Align2::LEFT_CENTER,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Одна кнопка на всю плитку; текст не регистрирует отдельные области ввода.
pub fn choice(ui: &mut Ui, width: f32, title: &str, subtitle: &str, selected: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(width, 44.0), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, title)
    });
    let hover_t = ui.ctx().animate_bool_with_time(
        response.id.with("hover"),
        response.hovered(),
        crate::motion::duration(crate::motion::HOVER),
    );
    let base = if selected {
        CARD.resolve()
    } else {
        Color32::TRANSPARENT
    };
    let fill: Color32 = if response.is_pointer_button_down_on() {
        PRESSED.resolve()
    } else {
        lerp_color(base, HOVER.resolve(), hover_t)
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
        self::ui(13.5, 500),
        if selected { ACCENT_TEXT } else { TEXT },
        Align2::LEFT_CENTER,
    );
    let subtitle_elided = paint_line(
        ui.painter(),
        subtitle_rect,
        subtitle,
        self::ui(11.5, 400),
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

/// Крупная карточка режима для пустого состояния.
pub fn mode_card(ui: &mut Ui, width: f32, mode: Mode, subtitle: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(width, 76.0), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), mode.label())
    });
    let hovered = response.hovered() || response.has_focus();
    let hover_t = ui.ctx().animate_bool_with_time(
        response.id.with("hover"),
        hovered,
        crate::motion::duration(crate::motion::HOVER),
    );
    let fill = if response.is_pointer_button_down_on() {
        PRESSED.resolve()
    } else {
        lerp_color(CARD.resolve(), mode_soft(mode), hover_t)
    };
    ui.painter().rect(
        rect,
        RADIUS,
        fill,
        Stroke::new(
            1.0,
            if hovered {
                mode_accent(mode)
            } else {
                CARD_BORDER.resolve()
            },
        ),
        StrokeKind::Inside,
    );
    let icon_rect =
        Rect::from_center_size(pos2(rect.left() + 34.0, rect.center().y), vec2(26.0, 26.0));
    crate::icons::paint(
        ui.painter(),
        icon_rect,
        crate::icons::Icon::from_mode(mode),
        mode_text(mode),
    );
    paint_line(
        ui.painter(),
        Rect::from_min_max(
            pos2(rect.left() + 58.0, rect.top() + 12.0),
            pos2(rect.right() - 12.0, rect.top() + 38.0),
        ),
        mode.label(),
        self::ui(15.0, 600),
        mode_text(mode),
        Align2::LEFT_CENTER,
    );
    paint_line(
        ui.painter(),
        Rect::from_min_max(
            pos2(rect.left() + 58.0, rect.top() + 38.0),
            pos2(rect.right() - 12.0, rect.bottom() - 10.0),
        ),
        subtitle,
        self::ui(11.5, 400),
        TEXT_FAINT.resolve(),
        Align2::LEFT_CENTER,
    );
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(format!("{} · {}", mode.label(), subtitle))
}

pub struct TabInfo<'a> {
    pub mode: Mode,
    pub title: &'a str,
    pub subtitle: &'a str,
    pub dirty: bool,
    pub selected: bool,
    pub width: f32,
    pub height: f32,
}

pub struct TabResponse {
    pub response: Response,
    pub close: Response,
    pub close_visible: bool,
}

/// Обводка вкладки без нижней кромки: верх и бока со скруглёнными верхними
/// углами. Нижняя линия не рисуется — вкладка стыкуется с полосой.
fn paint_tab_outline(painter: &Painter, rect: Rect, radius: f32, color: Color32) {
    let inner = rect.shrink(0.5);
    let r = radius.min(inner.width() * 0.5).min(inner.height());
    let steps = 6;
    let arc = |start: f32, center_x: f32| {
        (0..=steps).map(move |step| {
            let angle = start + step as f32 * (std::f32::consts::FRAC_PI_2 / steps as f32);
            pos2(
                center_x + r * angle.cos(),
                inner.top() + r + r * angle.sin(),
            )
        })
    };
    let mut points = Vec::with_capacity(2 * (steps + 1) + 3);
    points.push(pos2(inner.left(), inner.bottom()));
    points.extend(arc(std::f32::consts::PI, inner.left() + r));
    points.extend(arc(1.5 * std::f32::consts::PI, inner.right() - r));
    points.push(pos2(inner.right(), inner.bottom()));
    painter.add(egui::Shape::line(points, Stroke::new(1.0, color)));
}

/// Вкладка расчёта: иконка режима, заголовок, подзаголовок, точка
/// несохранённых изменений и отдельная hit-area закрытия.
pub fn tab(ui: &mut Ui, info: TabInfo<'_>) -> TabResponse {
    let height = info.height.max(36.0);
    let (rect, response) = ui.allocate_exact_size(vec2(info.width, height), Sense::click());
    let close_rect =
        Rect::from_center_size(pos2(rect.right() - 16.0, rect.center().y), vec2(22.0, 22.0));
    let hovered = response.hovered();
    let selected = info.selected;
    let close_id = response.id.with("close");
    let show_close = selected
        || hovered
        || response.has_focus()
        || ui.memory(|memory| memory.has_focus(close_id));
    let close = if show_close {
        ui.interact(close_rect, close_id, Sense::click())
    } else {
        response.clone()
    };
    let hover_t = ui.ctx().animate_bool_with_time(
        response.id.with("hover"),
        hovered,
        crate::motion::duration(crate::motion::HOVER),
    );
    let base = if selected {
        mode_soft(info.mode)
    } else {
        Color32::TRANSPARENT
    };
    let fill = if response.is_pointer_button_down_on() {
        PRESSED.resolve()
    } else {
        lerp_color(base, HOVER.resolve(), hover_t)
    };
    // Активная вкладка стоит на нижней кромке полосы: скругляются только
    // верхние углы, а обводка идёт по верху и бокам без нижней линии.
    let radius = if selected {
        egui::CornerRadius {
            nw: RADIUS,
            ne: RADIUS,
            sw: 0,
            se: 0,
        }
    } else {
        egui::CornerRadius::same(RADIUS)
    };
    let fill_stroke = if response.has_focus() || (!selected && hovered) {
        Stroke::new(
            if response.has_focus() { 1.5 } else { 1.0 },
            if response.has_focus() {
                ACCENT.resolve()
            } else {
                CARD_BORDER.resolve()
            },
        )
    } else {
        Stroke::NONE
    };
    ui.painter()
        .rect(rect, radius, fill, fill_stroke, StrokeKind::Inside);
    if selected && !response.has_focus() {
        paint_tab_outline(ui.painter(), rect, RADIUS as f32, mode_accent(info.mode));
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, info.title)
    });

    let icon_rect = Rect::from_center_size(
        pos2(rect.left() + 18.0, rect.top() + 18.0),
        vec2(16.0, 16.0),
    );
    crate::icons::paint(
        ui.painter(),
        icon_rect,
        crate::icons::Icon::from_mode(info.mode),
        if selected {
            mode_text(info.mode)
        } else {
            mode_accent(info.mode)
        },
    );
    let dot_space = if info.dirty { 10.0 } else { 0.0 };
    let title_left = rect.left() + 32.0;
    let title_right = rect.right() - 28.0 - dot_space;
    let title_rect = Rect::from_min_max(
        pos2(title_left, rect.top() + 6.0),
        pos2(title_right, rect.top() + 26.0),
    );
    let title_elided = paint_line(
        ui.painter(),
        title_rect,
        info.title,
        self::ui(13.0, 600),
        if selected {
            mode_text(info.mode)
        } else {
            TEXT.resolve()
        },
        Align2::LEFT_CENTER,
    );
    if info.dirty {
        ui.painter().circle_filled(
            pos2(title_right + 5.0, rect.top() + 16.0),
            3.0,
            WARNING.resolve(),
        );
    }
    paint_line(
        ui.painter(),
        Rect::from_min_max(
            pos2(title_left, rect.top() + 24.0),
            pos2(rect.right() - 28.0, rect.bottom() - 4.0),
        ),
        info.subtitle,
        self::ui(10.5, 400),
        TEXT_FAINT.resolve(),
        Align2::LEFT_CENTER,
    );

    if show_close {
        let active = close.hovered() || close.has_focus();
        if active {
            ui.painter().rect_filled(
                close_rect,
                RADIUS_SM,
                if close.hovered() {
                    DANGER_BG.resolve()
                } else {
                    HOVER.resolve()
                },
            );
        }
        crate::icons::paint(
            ui.painter(),
            Rect::from_center_size(close_rect.center(), vec2(13.0, 13.0)),
            crate::icons::Icon::Close,
            if active {
                DANGER.resolve()
            } else {
                TEXT_FAINT.resolve()
            },
        );
    }

    let response = if title_elided {
        response.on_hover_text(info.title)
    } else {
        response
    };
    TabResponse {
        response: response.on_hover_cursor(egui::CursorIcon::PointingHand),
        close: close
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("Закрыть вкладку"),
        close_visible: show_close,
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
    paint_job(painter, rect, job, color, align)
}

/// Как [`paint_line`], но с греческими буквами и настоящими индексами.
pub fn paint_math_line(
    painter: &Painter,
    rect: Rect,
    text: &str,
    font: FontId,
    color: impl Into<Color32>,
    align: Align2,
) -> bool {
    let color = color.into();
    let mut job = math(text, font, color);
    job.wrap.max_width = rect.width();
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    paint_job(painter, rect, job, color, align)
}

fn paint_job(
    painter: &Painter,
    rect: Rect,
    job: egui::text::LayoutJob,
    color: Color32,
    align: Align2,
) -> bool {
    let galley = painter.layout_job(job);
    let position = align
        .anchor_size(align.pos_in_rect(&rect), galley.size())
        .min;
    let elided = galley.elided;
    painter.with_clip_rect(rect).galley(position, galley, color);
    elided
}

pub fn metric(ui: &mut Ui, title: &str, value: &str, unit: &str, detail: &str) {
    card(ui, |ui| {
        ui.set_width(ui.available_width());
        math_label(ui, title, self::ui(13.0, 500), TEXT_DIM);
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::Label::new(
                    RichText::new(value)
                        .font(self::mono(32.0, 500))
                        .color(ACCENT_TEXT),
                )
                .truncate(),
            )
            .on_hover_text(value);
            ui.label(
                RichText::new(unit)
                    .font(self::ui(14.0, 400))
                    .color(TEXT_FAINT),
            );
        });
        faint(ui, detail);
    });
}

/// Атмосфера стартового экрана и пустых состояний: один источник света,
/// бледный мотив и тематическая деталь. Все слои — под контентом.
pub fn paint_atmosphere(painter: &Painter, rect: Rect) {
    let p = palette();
    let theme = current_theme();
    let center = pos2(
        rect.left() + rect.width() * 0.78,
        rect.top() + rect.height() * 0.10,
    );
    let radius = (rect.width().max(rect.height()) * 0.62).max(420.0);
    let glow_alpha = match theme {
        Theme::SoftDark => 12,
        Theme::Black => 14,
        Theme::Warm => 10,
        Theme::LightWarm => 8,
    };
    let glow =
        Color32::from_rgba_unmultiplied(p.accent.r(), p.accent.g(), p.accent.b(), glow_alpha);
    radial_glow(painter, center, radius, glow);

    // Бледные гексагоны — намёк на молекулу; не мешают тексту.
    let line =
        Color32::from_rgba_unmultiplied(p.text_faint.r(), p.text_faint.g(), p.text_faint.b(), 16);
    let stroke = Stroke::new(1.0, line);
    for (cx, cy, r, rotation) in [
        (0.82, 0.34, 86.0, 0.0_f32),
        (0.90, 0.54, 58.0, 0.35),
        (0.74, 0.58, 42.0, 0.18),
        (0.86, 0.14, 34.0, 0.0),
    ] {
        let center = pos2(
            rect.left() + rect.width() * cx,
            rect.top() + rect.height() * cy,
        );
        let points = hexagon(center, r, rotation);
        painter.add(egui::Shape::closed_line(points, stroke));
    }

    if theme == Theme::Warm {
        paint_paper_texture(painter, rect);
    }
}

fn hexagon(center: egui::Pos2, radius: f32, rotation: f32) -> Vec<egui::Pos2> {
    (0..6)
        .map(|index| {
            let angle = std::f32::consts::TAU * index as f32 / 6.0 + rotation;
            pos2(
                center.x + angle.cos() * radius,
                center.y + angle.sin() * radius,
            )
        })
        .collect()
}

fn radial_glow(painter: &Painter, center: egui::Pos2, radius: f32, color: Color32) {
    let transparent = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 0);
    let mut mesh = egui::Mesh::default();
    mesh.vertices.push(egui::epaint::Vertex {
        pos: center,
        uv: egui::epaint::WHITE_UV,
        color,
    });
    const STEPS: usize = 56;
    for index in 0..=STEPS {
        let angle = std::f32::consts::TAU * index as f32 / STEPS as f32;
        mesh.vertices.push(egui::epaint::Vertex {
            pos: pos2(
                center.x + angle.cos() * radius,
                center.y + angle.sin() * radius,
            ),
            uv: egui::epaint::WHITE_UV,
            color: transparent,
        });
    }
    for index in 1..=STEPS as u32 {
        mesh.indices.extend_from_slice(&[0, index, index + 1]);
    }
    painter.add(egui::Shape::mesh(mesh));
}

fn paper_texture(painter: &Painter) -> Option<egui::TextureHandle> {
    let id = egui::Id::unique("cibaria-paper-texture");
    if let Some(handle) = painter
        .ctx()
        .data(|data| data.get_temp::<egui::TextureHandle>(id))
    {
        return Some(handle);
    }
    let mut pixels = Vec::with_capacity(96 * 96);
    let mut seed = 0x9E37_79B9u32;
    for _ in 0..96 * 96 {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let grain = ((seed >> 24) as u8) / 3 + 170;
        pixels.push(Color32::from_rgb(grain, grain, grain));
    }
    let image = egui::ColorImage::new([96, 96], pixels);
    let handle = painter.ctx().load_texture(
        "cibaria-paper-texture",
        image,
        egui::TextureOptions::LINEAR_REPEAT,
    );
    painter
        .ctx()
        .data_mut(|data| data.insert_temp(id, handle.clone()));
    Some(handle)
}

fn paint_paper_texture(painter: &Painter, rect: Rect) {
    let Some(texture) = paper_texture(painter) else {
        return;
    };
    let mut mesh = egui::Mesh::with_texture(texture.id());
    let tint = Color32::from_rgba_unmultiplied(255, 255, 255, 10);
    let uv = vec2(rect.width() / 96.0, rect.height() / 96.0);
    mesh.vertices.push(egui::epaint::Vertex {
        pos: rect.left_top(),
        uv: pos2(0.0, 0.0),
        color: tint,
    });
    mesh.vertices.push(egui::epaint::Vertex {
        pos: rect.right_top(),
        uv: pos2(uv.x, 0.0),
        color: tint,
    });
    mesh.vertices.push(egui::epaint::Vertex {
        pos: rect.right_bottom(),
        uv: pos2(uv.x, uv.y),
        color: tint,
    });
    mesh.vertices.push(egui::epaint::Vertex {
        pos: rect.left_bottom(),
        uv: pos2(0.0, uv.y),
        color: tint,
    });
    mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
    painter.add(egui::Shape::mesh(mesh));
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

    /// Наложение полупрозрачного цвета на непрозрачную подложку: так тесты
    /// видят итоговый цвет, а не только RGB до смешивания.
    fn over(fg: Color32, bg: Color32) -> Color32 {
        let a = fg.a() as f32 / 255.0;
        let mix = |f: u8, b: u8| (f as f32 * a + b as f32 * (1.0 - a)).round() as u8;
        Color32::from_rgb(
            mix(fg.r(), bg.r()),
            mix(fg.g(), bg.g()),
            mix(fg.b(), bg.b()),
        )
    }

    fn with_theme(theme: Theme, run: impl FnOnce()) {
        let previous = current_theme();
        set_initial_theme(theme);
        run();
        set_initial_theme(previous);
    }

    #[test]
    fn all_themes_hold_contrast() {
        for theme in Theme::ALL {
            let p = theme.palette();
            for surface in [
                p.canvas,
                p.dock,
                p.chrome,
                p.card,
                p.field,
                p.hover,
                p.pressed,
                p.group_header,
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
            assert!(contrast(p.warning, p.warning_bg) >= 4.5, "{theme:?}");
            assert!(
                contrast(p.caret, p.field) >= 3.0,
                "{theme:?}: каретка в поле"
            );
        }
    }

    /// Расширенный контраст светлой темы: фокус, границы полей, ошибки и
    /// предупреждения на каждой реальной поверхности.
    #[test]
    fn light_warm_extended_contrast() {
        let p = Theme::LightWarm.palette();
        for surface in [
            p.canvas, p.dock, p.chrome, p.card, p.field, p.hover, p.pressed,
        ] {
            assert!(
                contrast(p.accent, surface) >= 3.0,
                "LightWarm: фокусный штрих на поверхности"
            );
            assert!(
                contrast(p.danger, surface) >= 4.5,
                "LightWarm: ошибка на поверхности"
            );
            assert!(
                contrast(p.warning, surface) >= 4.5,
                "LightWarm: предупреждение на поверхности"
            );
        }
        assert!(
            contrast(p.field_border, p.field) >= 3.0,
            "LightWarm: рамка поля"
        );
        assert!(
            contrast(p.field_border, p.card) >= 3.0,
            "LightWarm: рамка поля на карточке"
        );
        assert!(
            contrast(p.field_border, p.canvas) >= 3.0,
            "LightWarm: рамка поля на фоне"
        );
    }

    #[test]
    fn button_states_hold_contrast() {
        for theme in Theme::ALL {
            with_theme(theme, || {
                let p = theme.palette();
                for kind in [
                    ButtonKind::Primary,
                    ButtonKind::Outline,
                    ButtonKind::Secondary,
                    ButtonKind::DangerOutline,
                ] {
                    let colors = button_colors(kind);
                    let pressed = button_pressed_fill(kind);
                    assert!(
                        contrast(colors.text, colors.fill) >= 4.5,
                        "{theme:?}/{kind:?}: текст кнопки"
                    );
                    assert!(
                        contrast(colors.hover_text, colors.hover_fill) >= 4.5,
                        "{theme:?}/{kind:?}: текст при наведении"
                    );
                    assert!(
                        contrast(colors.hover_text, pressed) >= 4.5,
                        "{theme:?}/{kind:?}: текст при нажатии"
                    );
                    for fill in [colors.fill, colors.hover_fill, pressed] {
                        assert!(
                            contrast(focus_stroke(kind), fill) >= 3.0,
                            "{theme:?}/{kind:?}: штрих фокуса на заливке"
                        );
                    }
                }
                let ghost = button_colors(ButtonKind::Ghost);
                for surface in [p.canvas, p.dock, p.chrome, p.card, p.field] {
                    assert!(
                        contrast(ghost.text, surface) >= 4.5,
                        "{theme:?}: текст прозрачной кнопки"
                    );
                    assert!(
                        contrast(ghost.hover_text, surface) >= 4.5,
                        "{theme:?}: текст прозрачной кнопки при наведении"
                    );
                }
            });
        }
    }

    #[test]
    fn selection_chart_labels_and_caret_hold_contrast() {
        for theme in Theme::ALL {
            with_theme(theme, || {
                let p = theme.palette();
                let selection = over(selection_bg(theme, p), p.field);
                assert!(
                    contrast(selection_text(theme, p), selection) >= 4.5,
                    "{theme:?}: текст на выделении"
                );
                let label = over(chart_label(), p.canvas);
                if theme.is_light() {
                    assert!(
                        contrast(label, p.canvas) >= 4.5,
                        "{theme:?}: подпись графика на фоне"
                    );
                    let label_on_card = over(chart_label(), p.card);
                    assert!(
                        contrast(label_on_card, p.card) >= 4.5,
                        "{theme:?}: подпись графика на карточке"
                    );
                }
                let grid = over(chart_grid(), p.canvas);
                let axis = over(chart_axis(), p.canvas);
                assert!(
                    contrast(grid, p.canvas) < contrast(label, p.canvas),
                    "{theme:?}: сетка бледнее подписей"
                );
                assert!(
                    contrast(axis, p.canvas) < contrast(label, p.canvas),
                    "{theme:?}: оси бледнее подписей"
                );
            });
        }
    }

    #[test]
    fn group_and_edge_colors_hold_contrast() {
        for theme in Theme::ALL {
            let p = theme.palette();
            assert!(
                contrast(p.text, p.group_header) >= 4.5,
                "{theme:?}: название группы на шапке"
            );
            assert!(
                contrast(p.group_border, p.canvas) >= 3.0,
                "{theme:?}: обводка группы на фоне полотна"
            );
            assert!(
                contrast(p.group_border, p.group_fill) >= 3.0,
                "{theme:?}: обводка группы на её подложке"
            );
            assert!(
                contrast(p.edge, p.canvas) >= 4.5,
                "{theme:?}: линия связи на фоне полотна"
            );
        }
    }

    #[test]
    fn mode_colors_hold_contrast() {
        for theme in Theme::ALL {
            let p = theme.palette();
            for mode in Mode::ALL {
                let m = mode_palette(theme, mode);
                assert!(
                    contrast(m.text, m.soft) >= 4.5,
                    "{theme:?}/{mode:?}: текст режима на мягкой подложке"
                );
                assert!(
                    contrast(m.accent, m.soft) >= 4.5,
                    "{theme:?}/{mode:?}: акцент режима на мягкой подложке"
                );
                assert!(
                    contrast(m.text, p.card) >= 4.5,
                    "{theme:?}/{mode:?}: текст режима на карточке"
                );
                assert!(
                    contrast(m.accent, p.canvas) >= 4.5,
                    "{theme:?}/{mode:?}: акцент режима на фоне"
                );
                if theme.is_light() {
                    assert!(
                        contrast(m.text, p.canvas) >= 4.5,
                        "{theme:?}/{mode:?}: подпись режима на фоне"
                    );
                    assert!(
                        contrast(m.text, p.hover) >= 4.5,
                        "{theme:?}/{mode:?}: подпись режима при наведении"
                    );
                    assert!(
                        contrast(m.accent, p.card) >= 4.5,
                        "{theme:?}/{mode:?}: акцент режима на карточке"
                    );
                    assert!(
                        contrast(p.text_faint, m.soft) >= 4.5,
                        "{theme:?}/{mode:?}: подзаголовок вкладки на мягкой подложке"
                    );
                }
            }
        }
    }

    #[test]
    fn theme_slugs_roundtrip() {
        for theme in Theme::ALL {
            assert_eq!(Theme::from_slug(theme.slug()), Some(theme));
        }
        assert_eq!(Theme::ALL.len(), 4);
        assert_eq!(Theme::LightWarm.slug(), "light-warm");
        assert_eq!(Theme::from_slug("light-warm"), Some(Theme::LightWarm));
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
