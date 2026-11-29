//! Полотно рабочей папки: пины расчётов, масштаб и режим просмотра.
//!
//! `canvas.json` лежит в корне папки отдельно от манифеста. Пин — это
//! координата расчёта из манифеста, а не отдельная сущность: имя, тип и
//! результат всегда берутся из документа. Если файла нет или он повреждён,
//! пины раскладываются автоматически; осиротевшие записи вычищаются.

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use eframe::egui::{
    self, pos2, vec2, Align2, Color32, Painter, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder,
};
use serde::{Deserialize, Serialize};
use workspace_core::{DocumentEntry, DocumentKind};

use crate::icons::{self, Icon};
use crate::motion;
use crate::theme::{
    self, Mode, ACCENT, ACCENT_TEXT, CARD, CARD_BORDER, HOVER, PRESSED, RADIUS, RADIUS_LG,
    RADIUS_SM, TEXT, TEXT_DIM, TEXT_FAINT, WARNING,
};

pub const CANVAS_FILE: &str = "canvas.json";
pub const CANVAS_FORMAT: &str = "cibaria-canvas";
pub const CANVAS_VERSION: u32 = 1;

pub const MIN_ZOOM: f32 = 0.5;
pub const MAX_ZOOM: f32 = 2.0;
pub const ZOOM_STEP: f32 = 0.1;

pub const PIN_WIDTH: f32 = 248.0;
pub const PIN_HEIGHT: f32 = 112.0;
pub const PIN_GAP_X: f32 = 28.0;
pub const PIN_GAP_Y: f32 = 16.0;
pub const PINS_TOP: f32 = 52.0;
const HEADER_HEIGHT: f32 = 30.0;
const CANVAS_PADDING: f32 = 20.0;
const DRAG_THRESHOLD: f32 = 4.0;

const AMINO_X: f32 = 0.0;
const BREAD_X: f32 = PIN_WIDTH + PIN_GAP_X;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CanvasMode {
    #[default]
    Tabs,
    Canvas,
}

impl CanvasMode {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Tabs => "Вкладки",
            Self::Canvas => "Полотно",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pin {
    pub document_id: String,
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct View {
    pub zoom: f32,
    pub pan_x: f32,
    pub pan_y: f32,
    pub mode: CanvasMode,
}

impl Default for View {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            pan_x: 0.0,
            pan_y: 0.0,
            mode: CanvasMode::Tabs,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Canvas {
    pub format: String,
    pub version: u32,
    #[serde(default)]
    pub pins: Vec<Pin>,
    #[serde(default)]
    pub view: View,
}

impl Default for Canvas {
    fn default() -> Self {
        Self {
            format: CANVAS_FORMAT.to_string(),
            version: CANVAS_VERSION,
            pins: Vec::new(),
            view: View::default(),
        }
    }
}

impl Canvas {
    /// Читает `canvas.json`. Второй элемент — был ли найден валидный файл:
    /// при `false` вызывающий может один раз центрировать новую раскладку.
    pub fn load(root: &Path) -> (Self, bool) {
        let path = root.join(CANVAS_FILE);
        let Ok(data) = fs::read(&path) else {
            return (Self::default(), false);
        };
        let Ok(mut canvas) = serde_json::from_slice::<Self>(&data) else {
            return (Self::default(), false);
        };
        if canvas.format != CANVAS_FORMAT || canvas.version != CANVAS_VERSION {
            return (Self::default(), false);
        }
        canvas.sanitize();
        (canvas, true)
    }

    /// Атомарная запись: временный файл рядом и переименование.
    pub fn save(&self, root: &Path) -> Result<(), String> {
        let path = root.join(CANVAS_FILE);
        let tmp = root.join("canvas.json.tmp");
        let data = serde_json::to_vec_pretty(self)
            .map_err(|error| format!("не удалось подготовить полотно: {error}"))?;
        fs::write(&tmp, data)
            .map_err(|error| format!("не удалось записать «{}»: {error}", tmp.display()))?;
        #[cfg(windows)]
        if path.exists() {
            let _ = fs::remove_file(&path);
        }
        if let Err(error) = fs::rename(&tmp, &path) {
            let _ = fs::remove_file(&tmp);
            return Err(format!(
                "не удалось сохранить «{}»: {error}",
                path.display()
            ));
        }
        Ok(())
    }

    /// Добавляет пины новым документам и убирает записи, которых больше нет
    /// в манифесте. Возвращает `true`, если что-то изменилось.
    pub fn sync(&mut self, documents: &[DocumentEntry]) -> bool {
        let mut changed = false;
        let known: HashSet<&str> = documents.iter().map(|entry| entry.id.as_str()).collect();
        let before = self.pins.len();
        let mut seen = HashSet::new();
        self.pins.retain(|pin| {
            known.contains(pin.document_id.as_str()) && seen.insert(pin.document_id.clone())
        });
        changed |= self.pins.len() != before;

        for entry in documents {
            if self.pins.iter().any(|pin| pin.document_id == entry.id) {
                continue;
            }
            let x = column_x(entry.kind);
            let y = self.next_slot(x);
            self.pins.push(Pin {
                document_id: entry.id.clone(),
                x,
                y,
            });
            changed = true;
        }
        changed
    }

    fn next_slot(&self, x: f32) -> f32 {
        let mut slot = 0;
        loop {
            let y = PINS_TOP + slot as f32 * (PIN_HEIGHT + PIN_GAP_Y);
            let taken = self.pins.iter().any(|pin| {
                pin.x < x + PIN_WIDTH
                    && x < pin.x + PIN_WIDTH
                    && pin.y < y + PIN_HEIGHT
                    && y < pin.y + PIN_HEIGHT
            });
            if !taken {
                return y;
            }
            slot += 1;
        }
    }

    pub fn set_zoom(&mut self, zoom: f32) -> bool {
        let zoom = clamp_zoom(zoom);
        if (zoom - self.view.zoom).abs() > 1e-6 {
            self.view.zoom = zoom;
            true
        } else {
            false
        }
    }

    /// Шаг масштаба 10 % вверх или вниз.
    pub fn zoom_by(&mut self, steps: i32) -> bool {
        let zoom = (self.view.zoom * 100.0).round() / 100.0;
        self.set_zoom(zoom + steps as f32 * ZOOM_STEP)
    }

    pub fn zoom_percent(&self) -> i32 {
        (self.view.zoom * 100.0).round() as i32
    }

    /// Ставит 100 % и центрирует содержимое в видимой области.
    pub fn center_content(&mut self, viewport: egui::Vec2, content: egui::Vec2) {
        self.view.zoom = 1.0;
        self.view.pan_x = viewport.x * 0.5 - CANVAS_PADDING - content.x * 0.5;
        self.view.pan_y = viewport.y * 0.5 - CANVAS_PADDING - content.y * 0.5;
    }

    pub fn content_size(&self) -> egui::Vec2 {
        let width = self
            .pins
            .iter()
            .map(|pin| pin.x + PIN_WIDTH)
            .fold(PIN_WIDTH, f32::max);
        let height = self
            .pins
            .iter()
            .map(|pin| pin.y + PIN_HEIGHT)
            .fold(PINS_TOP, f32::max);
        vec2(width, height)
    }

    fn sanitize(&mut self) {
        self.view.zoom = clamp_zoom(self.view.zoom);
        if !self.view.pan_x.is_finite() || !self.view.pan_y.is_finite() {
            self.view = View {
                zoom: self.view.zoom,
                mode: self.view.mode,
                ..View::default()
            };
        }
        self.pins.retain(|pin| {
            !pin.document_id.trim().is_empty() && pin.x.is_finite() && pin.y.is_finite()
        });
    }
}

pub fn clamp_zoom(zoom: f32) -> f32 {
    if zoom.is_finite() {
        (zoom.clamp(MIN_ZOOM, MAX_ZOOM) * 100.0).round() / 100.0
    } else {
        1.0
    }
}

fn column_x(kind: DocumentKind) -> f32 {
    match kind {
        DocumentKind::Amino => AMINO_X,
        DocumentKind::Bread => BREAD_X,
    }
}

fn mode_of(kind: DocumentKind) -> Mode {
    match kind {
        DocumentKind::Amino => Mode::Amino,
        DocumentKind::Bread => Mode::Bread,
    }
}

pub fn amino_summary(result: &amino_core::CalcResult) -> String {
    let bc = if result.bc_out_of_range() {
        "БЦ нет".to_string()
    } else {
        format!("БЦ {}", theme::fmt1(result.bc))
    };
    format!("КРАС {} · {bc}", theme::fmt1(result.kras))
}

pub fn bread_summary(result: &bread_core::CalcResult) -> Option<String> {
    if let Some(value) = result.value("SuhYield") {
        Some(format!("Сухарики {} кг", theme::fmt1(value)))
    } else {
        result
            .value("Bres")
            .map(|value| format!("Выход {} кг", theme::fmt1(value)))
    }
}

/// Состояние полотна, которое живёт только в текущем сеансе.
#[derive(Default)]
pub struct CanvasUiState {
    pub selected: Option<String>,
    /// Новая или сброшенная раскладка центрируется при следующем кадре.
    pub needs_center: bool,
}

/// Данные карточки на полотне; собираются из живого документа или манифеста.
pub struct PinCard {
    pub id: String,
    pub title: String,
    pub kind: DocumentKind,
    pub key_result: Option<String>,
    pub dirty: bool,
    pub open: bool,
}

pub enum CanvasAction {
    None,
    Open(String),
    Rename(String),
}

pub struct CanvasResult {
    pub action: CanvasAction,
    /// Позиция, масштаб или панорама изменились и должны попасть в файл.
    pub changed: bool,
}

/// Переключатель «Вкладки / Полотно» для шапки рабочей папки.
pub fn mode_toggle(ui: &mut Ui, mode: CanvasMode, compact: bool) -> Option<CanvasMode> {
    let mut chosen = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        // В правой части шапки egui раскладывает элементы справа налево,
        // поэтому «Полотно» добавляется первым: слева остаются «Вкладки».
        if view_button(
            ui,
            Icon::Pin,
            CanvasMode::Canvas,
            mode == CanvasMode::Canvas,
            compact,
            "Показать все расчёты на полотне",
        )
        .clicked()
        {
            chosen = Some(CanvasMode::Canvas);
        }
        if view_button(
            ui,
            Icon::Tabs,
            CanvasMode::Tabs,
            mode == CanvasMode::Tabs,
            compact,
            "Показать открытые расчёты вкладками",
        )
        .clicked()
        {
            chosen = Some(CanvasMode::Tabs);
        }
    });
    chosen
}

fn view_button(
    ui: &mut Ui,
    icon: Icon,
    mode: CanvasMode,
    selected: bool,
    compact: bool,
    tooltip: &str,
) -> egui::Response {
    let label = mode.label();
    let font = theme::ui(12.0, if selected { 600 } else { 500 });
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), TEXT.resolve());
    let width = if compact {
        32.0
    } else {
        (galley.size().x + 44.0).max(80.0)
    };
    let (rect, response) = ui.allocate_exact_size(vec2(width, 28.0), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, label)
    });
    let hover_t = ui.ctx().animate_bool_with_time(
        response.id.with("hover"),
        response.hovered(),
        motion::duration(motion::HOVER),
    );
    let fill = if response.is_pointer_button_down_on() {
        PRESSED.resolve()
    } else if selected {
        theme::with_alpha(ACCENT.resolve(), 32)
    } else {
        theme::lerp_color(Color32::TRANSPARENT, HOVER.resolve(), hover_t)
    };
    if fill.a() > 0 {
        ui.painter().rect_filled(rect, RADIUS_SM, fill);
    }
    ui.painter().rect_stroke(
        rect.shrink(0.5),
        RADIUS_SM,
        Stroke::new(
            1.0,
            if selected {
                theme::with_alpha(ACCENT.resolve(), 150)
            } else if response.hovered() {
                CARD_BORDER.resolve()
            } else {
                Color32::TRANSPARENT
            },
        ),
        StrokeKind::Inside,
    );
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect.shrink(1.5),
            RADIUS_SM - 1,
            Stroke::new(1.0, ACCENT.resolve()),
            StrokeKind::Inside,
        );
    }
    let icon_rect = if compact {
        Rect::from_center_size(rect.center(), vec2(16.0, 16.0))
    } else {
        Rect::from_center_size(pos2(rect.left() + 18.0, rect.center().y), vec2(15.0, 15.0))
    };
    icons::paint(
        ui.painter(),
        icon_rect,
        icon,
        if selected {
            ACCENT_TEXT.resolve()
        } else {
            TEXT_DIM.resolve()
        },
    );
    if !compact {
        theme::paint_line(
            ui.painter(),
            Rect::from_min_max(
                pos2(rect.left() + 30.0, rect.top()),
                pos2(rect.right() - 6.0, rect.bottom()),
            ),
            label,
            font,
            if selected {
                ACCENT_TEXT.resolve()
            } else {
                TEXT_DIM.resolve()
            },
            Align2::LEFT_CENTER,
        );
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(if compact { tooltip } else { mode.label() })
}

/// Рисует полотно и возвращает действие для рабочей папки.
pub fn ui(
    ui: &mut Ui,
    canvas: &mut Canvas,
    ui_state: &mut CanvasUiState,
    pins: &[PinCard],
) -> CanvasResult {
    let (canvas_rect, background) =
        ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
    let mut changed = false;
    let viewport = canvas_rect.size();
    if ui_state.needs_center && viewport.x > 1.0 && viewport.y > 1.0 {
        canvas.center_content(viewport, canvas.content_size());
        ui_state.needs_center = false;
        changed = true;
    }

    // Панорама фона: тянем пустое место полотна.
    let origin = pos2(
        canvas_rect.left() + CANVAS_PADDING + canvas.view.pan_x,
        canvas_rect.top() + CANVAS_PADDING + canvas.view.pan_y,
    );
    if background.dragged() {
        canvas.view.pan_x += background.drag_delta().x;
        canvas.view.pan_y += background.drag_delta().y;
    }
    if background.drag_stopped() {
        changed = true;
    }

    // Ctrl+колесо — шаг 10 % вокруг курсора.
    let pointer = ui.input(|input| input.pointer.hover_pos());
    let zoom_delta = ui.input(|input| input.zoom_delta());
    if pointer.is_some_and(|pos| canvas_rect.contains(pos)) && (zoom_delta - 1.0).abs() > 1e-3 {
        if let Some(anchor) = pointer {
            let old = canvas.view.zoom;
            // egui сглаживает колесо по кадрам; округляем к шагу 10 %, чтобы
            // одно движение не улетало в 200 %.
            let target = clamp_zoom((clamp_zoom(old * zoom_delta) * 10.0).round() / 10.0);
            if (target - old).abs() > 1e-6 {
                let canvas_point = pos2((anchor.x - origin.x) / old, (anchor.y - origin.y) / old);
                canvas.view.zoom = target;
                canvas.view.pan_x =
                    anchor.x - canvas_rect.left() - CANVAS_PADDING - canvas_point.x * target;
                canvas.view.pan_y =
                    anchor.y - canvas_rect.top() - CANVAS_PADDING - canvas_point.y * target;
                changed = true;
                ui.ctx().request_repaint();
            }
        }
    }

    // После возможного зума считаем позиции заново.
    let zoom = canvas.view.zoom;
    let origin = pos2(
        canvas_rect.left() + CANVAS_PADDING + canvas.view.pan_x,
        canvas_rect.top() + CANVAS_PADDING + canvas.view.pan_y,
    );
    let to_screen = |x: f32, y: f32| pos2(origin.x + x * zoom, origin.y + y * zoom);

    let painter = ui.painter().with_clip_rect(canvas_rect);
    painter.rect_filled(canvas_rect, 0.0, theme::CANVAS.resolve());
    paint_grid(&painter, canvas_rect, origin, zoom);

    let mut action = CanvasAction::None;

    // Заголовки колонок статичны: это ещё не редактируемые группы.
    for (kind, title) in [
        (DocumentKind::Amino, "КРАС/БЦ"),
        (DocumentKind::Bread, "BreadCalc"),
    ] {
        let x = column_x(kind);
        let rect = Rect::from_min_size(
            to_screen(x, 0.0),
            vec2(PIN_WIDTH * zoom, HEADER_HEIGHT * zoom),
        );
        if canvas_rect.intersects(rect) {
            paint_column_header(&painter, rect, kind, title, zoom);
        }
    }

    if pins.is_empty() {
        paint_empty(&painter, canvas_rect);
    }

    let mut order: Vec<&PinCard> = pins.iter().collect();
    // Выбранный (перетаскиваемый) пин рисуется последним и оказывается
    // поверх остальных карточек.
    order.sort_by_key(|card| usize::from(ui_state.selected.as_deref() == Some(card.id.as_str())));
    for card in order {
        let Some(pin) = canvas.pins.iter().find(|pin| pin.document_id == card.id) else {
            continue;
        };
        let pos = to_screen(pin.x, pin.y);
        let rect = Rect::from_min_size(pos, vec2(PIN_WIDTH * zoom, PIN_HEIGHT * zoom));
        if !canvas_rect.intersects(rect) {
            continue;
        }
        let id = ui.make_persistent_id(("canvas-pin", card.id.as_str()));
        let response = ui.interact(rect, id, Sense::click_and_drag());
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::Role::Button,
                ui.is_enabled(),
                ui_state.selected.as_deref() == Some(card.id.as_str()),
                &card.title,
            )
        });
        if response.has_focus() || response.drag_started() {
            ui_state.selected = Some(card.id.clone());
        }
        let selected = ui_state.selected.as_deref() == Some(card.id.as_str());
        let pointer = ui.input(|input| input.pointer.interact_pos());
        let pencil_rect = Rect::from_center_size(
            pos2(rect.right() - 46.0 * zoom, rect.top() + 20.0 * zoom),
            vec2(16.0, 16.0) * zoom,
        );
        let show_pencil = response.hovered() || response.has_focus() || selected;
        let on_pencil =
            show_pencil && pointer.is_some_and(|pos| pencil_rect.expand(3.0 * zoom).contains(pos));

        let press_moved =
            ui.input(
                |input| match (input.pointer.press_origin(), input.pointer.interact_pos()) {
                    (Some(origin), Some(current)) => origin.distance(current) > DRAG_THRESHOLD,
                    _ => false,
                },
            );
        if response.dragged() && press_moved {
            if let Some(pin) = canvas
                .pins
                .iter_mut()
                .find(|pin| pin.document_id == card.id)
            {
                pin.x += response.drag_delta().x / zoom;
                pin.y += response.drag_delta().y / zoom;
            }
            ui_state.selected = Some(card.id.clone());
        }
        if response.drag_stopped() {
            changed = true;
        }

        if response.secondary_clicked() {
            ui_state.selected = Some(card.id.clone());
        }
        let mut menu_open = false;
        let mut menu_rename = false;
        response.context_menu(|ui| {
            ui.set_min_width(190.0);
            if ui.button("Открыть").clicked() {
                menu_open = true;
                ui.close();
            }
            if ui.button("Переименовать").clicked() {
                menu_rename = true;
                ui.close();
            }
        });

        if response.clicked() {
            ui_state.selected = Some(card.id.clone());
            if on_pencil {
                action = CanvasAction::Rename(card.id.clone());
            } else {
                action = CanvasAction::Open(card.id.clone());
            }
        }
        if menu_open {
            action = CanvasAction::Open(card.id.clone());
        }
        if menu_rename {
            action = CanvasAction::Rename(card.id.clone());
        }

        let hovered = response.hovered();
        paint_pin(&painter, rect, card, zoom, hovered, selected, show_pencil);
        if let CanvasAction::Open(_) | CanvasAction::Rename(_) = action {
            // Действие уже выбрано; подсказку не показываем, чтобы меню не
            // перекрывалось.
        } else {
            response
                .on_hover_cursor(egui::CursorIcon::Grab)
                .on_hover_text(pin_tooltip(card));
        }
    }

    // Плашка масштаба поверх полотна.
    let plaque = Rect::from_min_size(
        pos2(canvas_rect.right() - 184.0, canvas_rect.bottom() - 50.0),
        vec2(170.0, 36.0),
    );
    let mut zoom_steps = 0;
    let mut reset = false;
    ui.scope_builder(UiBuilder::new().max_rect(plaque), |ui| {
        egui::Frame::NONE
            .fill(CARD.resolve())
            .stroke(Stroke::new(1.0, CARD_BORDER.resolve()))
            .corner_radius(RADIUS)
            .inner_margin(egui::Margin::symmetric(6, 4))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if zoom_button(ui, "−", "Уменьшить масштаб").clicked() {
                        zoom_steps = -1;
                    }
                    let (label_rect, _) = ui.allocate_exact_size(vec2(50.0, 28.0), Sense::hover());
                    theme::paint_line(
                        ui.painter(),
                        label_rect,
                        &format!("{}%", canvas.zoom_percent()),
                        theme::mono(12.0, 500),
                        TEXT,
                        Align2::CENTER_CENTER,
                    );
                    if zoom_button(ui, "+", "Увеличить масштаб").clicked() {
                        zoom_steps = 1;
                    }
                    if ui
                        .add(
                            icons::IconButton::new(Icon::Reset, "100 % и по центру")
                                .size(14.0)
                                .bare(),
                        )
                        .clicked()
                    {
                        reset = true;
                    }
                });
            });
    });
    if zoom_steps != 0 {
        let old_zoom = canvas.view.zoom;
        if canvas.zoom_by(zoom_steps) {
            let anchor = canvas_rect.center();
            let origin = pos2(
                canvas_rect.left() + CANVAS_PADDING + canvas.view.pan_x,
                canvas_rect.top() + CANVAS_PADDING + canvas.view.pan_y,
            );
            let point = pos2(
                (anchor.x - origin.x) / old_zoom,
                (anchor.y - origin.y) / old_zoom,
            );
            let zoom = canvas.view.zoom;
            canvas.view.pan_x = anchor.x - canvas_rect.left() - CANVAS_PADDING - point.x * zoom;
            canvas.view.pan_y = anchor.y - canvas_rect.top() - CANVAS_PADDING - point.y * zoom;
            changed = true;
            ui.ctx().request_repaint();
        }
    }
    if reset {
        canvas.center_content(canvas_rect.size(), canvas.content_size());
        changed = true;
        ui.ctx().request_repaint();
    }

    CanvasResult { action, changed }
}

fn zoom_button(ui: &mut Ui, text: &str, tooltip: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    let hover_t = ui.ctx().animate_bool_with_time(
        response.id.with("hover"),
        response.hovered(),
        motion::duration(motion::HOVER),
    );
    if response.hovered() || response.has_focus() {
        ui.painter().rect_filled(
            rect,
            RADIUS_SM,
            theme::lerp_color(Color32::TRANSPARENT, HOVER.resolve(), hover_t.max(0.35)),
        );
    }
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect.shrink(1.0),
            RADIUS_SM,
            Stroke::new(1.0, ACCENT.resolve()),
            StrokeKind::Inside,
        );
    }
    theme::paint_line(
        ui.painter(),
        rect,
        text,
        theme::ui(15.0, 600),
        TEXT_DIM.resolve(),
        Align2::CENTER_CENTER,
    );
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tooltip)
}

fn paint_grid(painter: &Painter, canvas_rect: Rect, origin: egui::Pos2, zoom: f32) {
    let step = 32.0 * zoom;
    let color = theme::with_alpha(TEXT_FAINT.resolve(), 24);
    let start_x = origin.x + ((canvas_rect.left() - origin.x) / step).ceil() * step;
    let start_y = origin.y + ((canvas_rect.top() - origin.y) / step).ceil() * step;
    let mut x = start_x;
    while x < canvas_rect.right() {
        let mut y = start_y;
        while y < canvas_rect.bottom() {
            painter.circle_filled(pos2(x, y), (1.2 * zoom).max(0.7), color);
            y += step;
        }
        x += step;
    }
}

fn paint_column_header(painter: &Painter, rect: Rect, kind: DocumentKind, title: &str, zoom: f32) {
    let mode = mode_of(kind);
    let font = theme::ui(13.0 * zoom, 600);
    let icon_rect = Rect::from_center_size(
        pos2(rect.left() + 9.0 * zoom, rect.center().y),
        vec2(16.0 * zoom, 16.0 * zoom),
    );
    icons::paint(
        painter,
        icon_rect,
        Icon::from_mode(mode),
        theme::mode_accent(mode),
    );
    theme::paint_line(
        painter,
        Rect::from_min_max(
            pos2(rect.left() + 22.0 * zoom, rect.top()),
            pos2(rect.right(), rect.bottom()),
        ),
        title,
        font,
        theme::mode_text(mode),
        Align2::LEFT_CENTER,
    );
    painter.line_segment(
        [
            pos2(rect.left(), rect.bottom() - 0.5),
            pos2(rect.right(), rect.bottom() - 0.5),
        ],
        Stroke::new(1.0, CARD_BORDER.resolve()),
    );
}

fn paint_empty(painter: &Painter, rect: Rect) {
    theme::paint_line(
        painter,
        Rect::from_center_size(
            pos2(rect.center().x, rect.center().y - 10.0),
            vec2(rect.width().min(420.0), 28.0),
        ),
        "В папке пока нет расчётов",
        theme::ui(15.0, 600),
        TEXT_DIM.resolve(),
        Align2::CENTER_CENTER,
    );
    theme::paint_line(
        painter,
        Rect::from_center_size(
            pos2(rect.center().x, rect.center().y + 18.0),
            vec2(rect.width().min(460.0), 22.0),
        ),
        "Добавьте расчёт кнопкой «+» — пин появится здесь автоматически",
        theme::ui(12.0, 400),
        TEXT_FAINT.resolve(),
        Align2::CENTER_CENTER,
    );
}

fn paint_pin(
    painter: &Painter,
    rect: Rect,
    card: &PinCard,
    zoom: f32,
    hovered: bool,
    selected: bool,
    show_pencil: bool,
) {
    let mode = mode_of(card.kind);
    let radius = (RADIUS_LG as f32 * zoom).max(4.0);
    let fill = if hovered || selected {
        HOVER.resolve()
    } else {
        CARD.resolve()
    };
    painter.rect(
        rect,
        radius,
        fill,
        Stroke::new(
            if selected { 1.6 } else { 1.0 },
            if selected {
                theme::mode_accent(mode)
            } else if hovered {
                CARD_BORDER.resolve()
            } else {
                theme::with_alpha(CARD_BORDER.resolve(), 180)
            },
        ),
        StrokeKind::Inside,
    );
    // Мягкая светлая кромка сверху, как у карточек.
    painter.line_segment(
        [
            pos2(rect.left() + radius, rect.top() + 0.5),
            pos2(rect.right() - radius, rect.top() + 0.5),
        ],
        Stroke::new(1.0, theme::CARD_TOP_HIGHLIGHT.resolve()),
    );

    let padding = 12.0 * zoom;
    let icon_rect = Rect::from_center_size(
        pos2(rect.left() + padding + 8.0 * zoom, rect.top() + 20.0 * zoom),
        vec2(16.0 * zoom, 16.0 * zoom),
    );
    icons::paint(
        painter,
        icon_rect,
        Icon::from_mode(mode),
        theme::mode_accent(mode),
    );

    let title_left = rect.left() + 36.0 * zoom;
    let title_right = rect.right() - 66.0 * zoom;
    theme::paint_line(
        painter,
        Rect::from_min_max(
            pos2(title_left, rect.top() + 8.0 * zoom),
            pos2(title_right, rect.top() + 28.0 * zoom),
        ),
        &card.title,
        theme::ui(13.5 * zoom, 600),
        if selected {
            theme::mode_text(mode)
        } else {
            TEXT.resolve()
        },
        Align2::LEFT_CENTER,
    );
    theme::paint_line(
        painter,
        Rect::from_min_max(
            pos2(title_left, rect.top() + 28.0 * zoom),
            pos2(rect.right() - 14.0 * zoom, rect.top() + 45.0 * zoom),
        ),
        card.kind.label(),
        theme::ui(10.5 * zoom, 400),
        TEXT_FAINT.resolve(),
        Align2::LEFT_CENTER,
    );

    if let Some(result) = &card.key_result {
        let shift = if card.dirty { 10.0 * zoom } else { 0.0 };
        if card.dirty {
            painter.circle_filled(
                pos2(rect.left() + padding + 2.0 * zoom, rect.top() + 62.0 * zoom),
                (3.0 * zoom).max(1.5),
                WARNING.resolve(),
            );
        }
        theme::paint_line(
            painter,
            Rect::from_min_max(
                pos2(rect.left() + padding + shift, rect.top() + 51.0 * zoom),
                pos2(rect.right() - padding, rect.top() + 73.0 * zoom),
            ),
            result,
            theme::mono(11.5 * zoom, 500),
            theme::mode_text(mode),
            Align2::LEFT_CENTER,
        );
    } else {
        if card.dirty {
            painter.circle_filled(
                pos2(rect.left() + padding + 2.0 * zoom, rect.top() + 62.0 * zoom),
                (3.0 * zoom).max(1.5),
                WARNING.resolve(),
            );
        }
        theme::paint_line(
            painter,
            Rect::from_min_max(
                pos2(rect.left() + padding, rect.top() + 51.0 * zoom),
                pos2(rect.right() - padding, rect.top() + 73.0 * zoom),
            ),
            "Нет результата",
            theme::ui(11.5 * zoom, 400),
            TEXT_FAINT.resolve(),
            Align2::LEFT_CENTER,
        );
    }

    if !card.open {
        let chip = Rect::from_min_size(
            pos2(rect.right() - 57.0 * zoom, rect.top() + 82.0 * zoom),
            vec2(45.0 * zoom, 17.0 * zoom),
        );
        painter.rect_filled(
            chip,
            (4.0 * zoom).max(2.0),
            theme::with_alpha(TEXT_FAINT.resolve(), 26),
        );
        theme::paint_line(
            painter,
            chip,
            "закрыт",
            theme::ui(9.5 * zoom, 500),
            TEXT_FAINT.resolve(),
            Align2::CENTER_CENTER,
        );
    }

    let pin_rect = Rect::from_center_size(
        pos2(rect.right() - 18.0 * zoom, rect.top() + 20.0 * zoom),
        vec2(14.0 * zoom, 14.0 * zoom),
    );
    icons::paint(
        painter,
        pin_rect,
        Icon::Pin,
        if selected {
            theme::mode_accent(mode)
        } else {
            TEXT_FAINT.resolve()
        },
    );
    if show_pencil {
        let pencil_rect = Rect::from_center_size(
            pos2(rect.right() - 46.0 * zoom, rect.top() + 20.0 * zoom),
            vec2(14.0 * zoom, 14.0 * zoom),
        );
        icons::paint(painter, pencil_rect, Icon::Pencil, TEXT_DIM.resolve());
    }
}

fn pin_tooltip(card: &PinCard) -> String {
    let state = if card.open {
        "открыт"
    } else {
        "закрыт"
    };
    match &card.key_result {
        Some(result) => format!("{}\n{} · {state}\n{result}", card.title, card.kind.label()),
        None => format!("{}\n{} · {state}", card.title, card.kind.label()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let root =
            std::env::temp_dir().join(format!("cibaria-canvas-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        root
    }

    fn amino(id: &str) -> DocumentEntry {
        let mut entry = DocumentEntry::new(DocumentKind::Amino, id);
        entry.id = id.to_string();
        entry
    }

    fn bread(id: &str) -> DocumentEntry {
        let mut entry = DocumentEntry::new(DocumentKind::Bread, id);
        entry.id = id.to_string();
        entry
    }

    #[test]
    fn canvas_roundtrip_keeps_pins_and_view() {
        let root = temp_dir("roundtrip");
        let mut canvas = Canvas::default();
        canvas.pins.push(Pin {
            document_id: "a".into(),
            x: 12.0,
            y: 34.0,
        });
        canvas.pins.push(Pin {
            document_id: "b".into(),
            x: 280.0,
            y: 40.0,
        });
        canvas.view.zoom = 1.3;
        canvas.view.pan_x = -12.0;
        canvas.view.pan_y = 8.0;
        canvas.view.mode = CanvasMode::Canvas;
        canvas.save(&root).unwrap();

        let (loaded, found) = Canvas::load(&root);
        assert!(found);
        assert_eq!(loaded, canvas);
        assert!(!root.join("canvas.json.tmp").exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn corrupt_canvas_falls_back_to_default() {
        let root = temp_dir("corrupt");
        fs::write(root.join(CANVAS_FILE), "{not json").unwrap();
        let (canvas, found) = Canvas::load(&root);
        assert!(!found);
        assert_eq!(canvas.view.mode, CanvasMode::Tabs);
        assert_eq!(canvas.view.zoom, 1.0);

        fs::write(
            root.join(CANVAS_FILE),
            r#"{"format":"другой","version":1,"pins":[],"view":{}}"#,
        )
        .unwrap();
        let (_, found) = Canvas::load(&root);
        assert!(!found);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn auto_layout_is_deterministic() {
        let root = temp_dir("layout");
        let documents = vec![amino("a"), bread("b"), amino("c"), bread("d")];
        let (mut first, _) = Canvas::load(&root);
        assert!(first.sync(&documents));
        let mut second = Canvas::default();
        assert!(second.sync(&documents));

        assert_eq!(first.pins, second.pins);
        assert_eq!(
            first.pins[0],
            Pin {
                document_id: "a".into(),
                x: AMINO_X,
                y: PINS_TOP,
            }
        );
        assert_eq!(
            first.pins[1],
            Pin {
                document_id: "b".into(),
                x: BREAD_X,
                y: PINS_TOP,
            }
        );
        assert_eq!(
            first.pins[2],
            Pin {
                document_id: "c".into(),
                x: AMINO_X,
                y: PINS_TOP + PIN_HEIGHT + PIN_GAP_Y,
            }
        );
        assert_eq!(
            first.pins[3],
            Pin {
                document_id: "d".into(),
                x: BREAD_X,
                y: PINS_TOP + PIN_HEIGHT + PIN_GAP_Y,
            }
        );
        assert!(
            !first.sync(&documents),
            "повторная раскладка не меняет пины"
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn orphan_pins_are_purged() {
        let root = temp_dir("orphans");
        let mut canvas = Canvas::default();
        canvas.pins.push(Pin {
            document_id: "ghost".into(),
            x: 10.0,
            y: 10.0,
        });
        canvas.pins.push(Pin {
            document_id: "a".into(),
            x: 0.0,
            y: PINS_TOP,
        });
        canvas.pins.push(Pin {
            document_id: "a".into(),
            x: 0.0,
            y: 300.0,
        });
        let documents = vec![amino("a")];
        assert!(canvas.sync(&documents));
        assert_eq!(canvas.pins.len(), 1);
        assert_eq!(canvas.pins[0].document_id, "a");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn zoom_clamps_and_reset_centers() {
        let mut canvas = Canvas::default();
        assert!(canvas.set_zoom(5.0));
        assert_eq!(canvas.view.zoom, 2.0);
        assert!(canvas.set_zoom(0.1));
        assert_eq!(canvas.view.zoom, 0.5);
        assert!(canvas.zoom_by(1));
        assert_eq!(canvas.view.zoom, 0.6);
        canvas.view.pan_x = 99.0;
        canvas.view.pan_y = 99.0;
        canvas.center_content(vec2(1000.0, 700.0), vec2(524.0, 164.0));
        assert_eq!(canvas.view.zoom, 1.0);
        assert!((canvas.view.pan_x - 218.0).abs() < 0.001);
        assert!((canvas.view.pan_y - 248.0).abs() < 0.001);
        assert_eq!(canvas.zoom_percent(), 100);
    }
}
