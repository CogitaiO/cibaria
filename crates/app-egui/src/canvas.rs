//! Полотно рабочей папки: пины расчётов, масштаб и режим просмотра.
//!
//! `canvas.json` лежит в корне папки отдельно от манифеста. Пин — это
//! координата расчёта из манифеста, а не отдельная сущность: имя, тип и
//! результат всегда берутся из документа. Если файла нет или он повреждён,
//! пины раскладываются автоматически; осиротевшие записи вычищаются.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use eframe::egui::{
    self, pos2, vec2, Align2, Color32, Painter, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder,
};
use serde::{Deserialize, Serialize};
use workspace_core::{DocumentEntry, DocumentKind};

use crate::icons::{self, Icon};
use crate::motion;
use crate::theme::{
    self, Mode, ACCENT, ACCENT_TEXT, CARD, CARD_BORDER, EDGE_COLOR, GROUP_BORDER, GROUP_FILL,
    GROUP_HEADER, HOVER, PRESSED, RADIUS, RADIUS_LG, RADIUS_SM, TEXT, TEXT_DIM, TEXT_FAINT,
    WARNING,
};

pub const CANVAS_FILE: &str = "canvas.json";
pub const CANVAS_FORMAT: &str = "cibaria-canvas";
pub const CANVAS_VERSION: u32 = 2;

pub const MIN_ZOOM: f32 = 0.5;
pub const MAX_ZOOM: f32 = 2.0;
pub const ZOOM_STEP: f32 = 0.1;

pub const PIN_WIDTH: f32 = 248.0;
pub const PIN_HEIGHT: f32 = 112.0;
pub const PIN_GAP_X: f32 = 28.0;
pub const PIN_GAP_Y: f32 = 16.0;
pub const PINS_TOP: f32 = 52.0;
pub const GROUP_WIDTH: f32 = 360.0;
pub const GROUP_HEIGHT: f32 = 240.0;
pub const GROUP_MIN_WIDTH: f32 = 220.0;
pub const GROUP_MIN_HEIGHT: f32 = 140.0;
pub const EDGE_NOTE_MAX_CHARS: usize = 280;
const HEADER_HEIGHT: f32 = 30.0;
const CANVAS_PADDING: f32 = 20.0;
const DRAG_THRESHOLD: f32 = 4.0;
const GROUP_HEADER_HEIGHT: f32 = 32.0;
const GROUP_RESIZE_SIZE: f32 = 14.0;
const EDGE_HIT_TOLERANCE: f32 = 6.0;
const EDGE_LABEL_MIN_ZOOM: f32 = 0.7;
const EDGE_SAMPLES: usize = 28;
const EMPTY_GROUP_TITLE: &str = "Группа";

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
    /// Группа — только визуальная рамка; на расчёт и документ не влияет.
    #[serde(default)]
    pub group_id: Option<String>,
}

/// Визуальная рамка на полотне. Не папка и не документ: название — подпись.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub id: String,
    pub title: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Group {
    pub fn rect(&self) -> Rect {
        Rect::from_min_size(pos2(self.x, self.y), vec2(self.w, self.h))
    }
}

/// Связь-заметка между двумя пинами. Не вычисление и не зависимость:
/// заметка ничего не передаёт в расчёты.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Edge {
    pub id: String,
    pub from: String,
    pub to: String,
    #[serde(default)]
    pub note: String,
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
    pub groups: Vec<Group>,
    #[serde(default)]
    pub edges: Vec<Edge>,
    #[serde(default)]
    pub view: View,
}

impl Default for Canvas {
    fn default() -> Self {
        Self {
            format: CANVAS_FORMAT.to_string(),
            version: CANVAS_VERSION,
            pins: Vec::new(),
            groups: Vec::new(),
            edges: Vec::new(),
            view: View::default(),
        }
    }
}

impl Canvas {
    /// Читает `canvas.json`. Второй элемент — был ли найден валидный файл:
    /// при `false` вызывающий может один раз центрировать новую раскладку.
    /// Версии 1 и 2 читаются; файл при загрузке не перезаписывается.
    pub fn load(root: &Path) -> (Self, bool) {
        let path = root.join(CANVAS_FILE);
        let Ok(data) = fs::read(&path) else {
            return (Self::default(), false);
        };
        let Ok(mut canvas) = serde_json::from_slice::<Self>(&data) else {
            return (Self::default(), false);
        };
        if canvas.format != CANVAS_FORMAT || !(1..=CANVAS_VERSION).contains(&canvas.version) {
            return (Self::default(), false);
        }
        canvas.version = CANVAS_VERSION;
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
    /// в манифесте. Заодно чистит группы и связи. Возвращает `true`, если
    /// что-то изменилось.
    pub fn sync(&mut self, documents: &[DocumentEntry]) -> bool {
        let before = self.clone();
        let known: HashSet<String> = documents.iter().map(|entry| entry.id.clone()).collect();
        let mut seen = HashSet::new();
        self.pins
            .retain(|pin| known.contains(&pin.document_id) && seen.insert(pin.document_id.clone()));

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
                group_id: None,
            });
        }
        self.sanitize();
        *self != before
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
            .chain(self.groups.iter().map(|group| group.x + group.w))
            .fold(PIN_WIDTH, f32::max);
        let height = self
            .pins
            .iter()
            .map(|pin| pin.y + PIN_HEIGHT)
            .chain(self.groups.iter().map(|group| group.y + group.h))
            .fold(PINS_TOP, f32::max);
        vec2(width, height)
    }

    /// Сбрасывает членство пинов в группах и убирает связи, которые больше
    /// не могут быть нарисованы. Пустые пользовательские группы остаются:
    /// это заготовки.
    fn sanitize(&mut self) {
        self.view.zoom = clamp_zoom(self.view.zoom);
        if !self.view.pan_x.is_finite() || !self.view.pan_y.is_finite() {
            self.view = View {
                zoom: self.view.zoom,
                mode: self.view.mode,
                ..View::default()
            };
        }

        let mut seen_pins = HashSet::new();
        self.pins.retain(|pin| {
            !pin.document_id.trim().is_empty()
                && pin.x.is_finite()
                && pin.y.is_finite()
                && seen_pins.insert(pin.document_id.clone())
        });

        let mut group_ids = HashSet::new();
        self.groups.retain_mut(|group| {
            if group.id.trim().is_empty()
                || !group_ids.insert(group.id.clone())
                || !group.x.is_finite()
                || !group.y.is_finite()
                || !group.w.is_finite()
                || !group.h.is_finite()
            {
                return false;
            }
            group.w = group.w.max(GROUP_MIN_WIDTH);
            group.h = group.h.max(GROUP_MIN_HEIGHT);
            if group.title.trim().is_empty() {
                group.title = EMPTY_GROUP_TITLE.to_string();
            }
            true
        });

        for pin in &mut self.pins {
            if pin
                .group_id
                .as_ref()
                .is_some_and(|id| !group_ids.contains(id))
            {
                pin.group_id = None;
            }
        }

        let pin_ids: HashSet<String> = self
            .pins
            .iter()
            .map(|pin| pin.document_id.clone())
            .collect();
        let mut edge_ids = HashSet::new();
        let mut pairs = HashSet::new();
        self.edges.retain_mut(|edge| {
            if edge.id.trim().is_empty()
                || !edge_ids.insert(edge.id.clone())
                || edge.from == edge.to
                || !pin_ids.contains(&edge.from)
                || !pin_ids.contains(&edge.to)
            {
                return false;
            }
            let pair = if edge.from < edge.to {
                (edge.from.clone(), edge.to.clone())
            } else {
                (edge.to.clone(), edge.from.clone())
            };
            if !pairs.insert(pair) {
                return false;
            }
            if edge.note.chars().count() > EDGE_NOTE_MAX_CHARS {
                edge.note = edge.note.chars().take(EDGE_NOTE_MAX_CHARS).collect();
            }
            true
        });
    }

    pub fn group(&self, id: &str) -> Option<&Group> {
        self.groups.iter().find(|group| group.id == id)
    }

    /// Сдвигает группу и все её пины. Чужие пины остаются на месте.
    pub fn move_group(&mut self, id: &str, dx: f32, dy: f32) -> bool {
        let Some(group) = self.groups.iter_mut().find(|group| group.id == id) else {
            return false;
        };
        group.x += dx;
        group.y += dy;
        for pin in &mut self.pins {
            if pin.group_id.as_deref() == Some(id) {
                pin.x += dx;
                pin.y += dy;
            }
        }
        true
    }

    /// Членство по центру пина: верхняя группа (последняя в списке).
    pub fn assign_pin_group(&mut self, document_id: &str) -> bool {
        let Some(index) = self
            .pins
            .iter()
            .position(|pin| pin.document_id == document_id)
        else {
            return false;
        };
        let pin = &self.pins[index];
        let center = pos2(pin.x + PIN_WIDTH * 0.5, pin.y + PIN_HEIGHT * 0.5);
        let group_id = self
            .groups
            .iter()
            .rev()
            .find(|group| group.rect().contains(center))
            .map(|group| group.id.clone());
        if self.pins[index].group_id != group_id {
            self.pins[index].group_id = group_id;
            true
        } else {
            false
        }
    }

    /// Создаёт связь или возвращает id уже существующей для этой пары.
    /// Направление не важно: между парой пинов только одна связь.
    pub fn link(&mut self, from: &str, to: &str) -> Option<String> {
        if from == to {
            return None;
        }
        let known = |id: &str| self.pins.iter().any(|pin| pin.document_id == id);
        if !known(from) || !known(to) {
            return None;
        }
        if let Some(edge) = self.edges.iter().find(|edge| {
            (edge.from == from && edge.to == to) || (edge.from == to && edge.to == from)
        }) {
            return Some(edge.id.clone());
        }
        let id = new_canvas_id("e");
        self.edges.push(Edge {
            id: id.clone(),
            from: from.to_string(),
            to: to.to_string(),
            note: String::new(),
        });
        Some(id)
    }

    pub fn edge_note_mut(&mut self, id: &str) -> Option<&mut String> {
        self.edges
            .iter_mut()
            .find(|edge| edge.id == id)
            .map(|edge| &mut edge.note)
    }

    /// Удаляет группу, оставляя пины и расчёты на местах.
    pub fn remove_group(&mut self, id: &str) -> bool {
        let before = self.groups.len();
        self.groups.retain(|group| group.id != id);
        if self.groups.len() == before {
            return false;
        }
        for pin in &mut self.pins {
            if pin.group_id.as_deref() == Some(id) {
                pin.group_id = None;
            }
        }
        true
    }

    pub fn remove_edge(&mut self, id: &str) -> bool {
        let before = self.edges.len();
        self.edges.retain(|edge| edge.id != id);
        self.edges.len() != before
    }
}

pub fn clamp_zoom(zoom: f32) -> f32 {
    if zoom.is_finite() {
        (zoom.clamp(MIN_ZOOM, MAX_ZOOM) * 100.0).round() / 100.0
    } else {
        1.0
    }
}

static NEXT_CANVAS_ID: AtomicU64 = AtomicU64::new(1);

/// Непрозрачный id группы или связи: время + счётчик, без новых зависимостей.
fn new_canvas_id(prefix: &str) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    let sequence = NEXT_CANVAS_ID.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}-{nanos:x}-{sequence:x}")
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

/// Выбор на полотне: пин, группа или связь.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CanvasSelection {
    Pin(String),
    Group(String),
    Edge(String),
}

struct GroupRename {
    id: String,
    name: String,
    error: Option<String>,
    focus: bool,
    opened_at: Instant,
}

struct EdgeEdit {
    id: String,
    note: String,
    focus: bool,
    opened_at: Instant,
}

/// Состояние полотна, которое живёт только в текущем сеансе.
#[derive(Default)]
pub struct CanvasUiState {
    selected: Option<CanvasSelection>,
    link_from: Option<String>,
    /// Новая или сброшенная раскладка центрируется при следующем кадре.
    pub needs_center: bool,
    group_rename: Option<GroupRename>,
    edge_edit: Option<EdgeEdit>,
    delete_group: Option<(String, Instant)>,
    delete_edge: Option<(String, Instant)>,
    /// Центрирование по Ctrl+0 — действие пользователя, его нужно сохранить.
    center_dirty: bool,
}

impl CanvasUiState {
    pub fn new(needs_center: bool) -> Self {
        Self {
            needs_center,
            ..Self::default()
        }
    }

    /// Запросить центрирование; `persist` — сохранять ли новый вид.
    pub fn request_center(&mut self, persist: bool) {
        self.needs_center = true;
        self.center_dirty = persist;
    }

    /// Открыт ли диалог полотна: глобальные Ctrl+S/Enter должны молчать.
    pub fn modal_open(&self) -> bool {
        self.group_rename.is_some()
            || self.edge_edit.is_some()
            || self.delete_group.is_some()
            || self.delete_edge.is_some()
    }

    pub fn selected_pin(&self) -> Option<&str> {
        match &self.selected {
            Some(CanvasSelection::Pin(id)) => Some(id),
            _ => None,
        }
    }

    fn selected_group(&self) -> Option<&str> {
        match &self.selected {
            Some(CanvasSelection::Group(id)) => Some(id),
            _ => None,
        }
    }

    fn selected_edge(&self) -> Option<&str> {
        match &self.selected {
            Some(CanvasSelection::Edge(id)) => Some(id),
            _ => None,
        }
    }

    fn begin_group_rename(&mut self, canvas: &Canvas, id: &str) {
        let Some(group) = canvas.group(id) else {
            return;
        };
        self.selected = Some(CanvasSelection::Group(id.to_string()));
        self.group_rename = Some(GroupRename {
            id: id.to_string(),
            name: group.title.clone(),
            error: None,
            focus: true,
            opened_at: Instant::now(),
        });
    }

    fn begin_edge_edit(&mut self, canvas: &Canvas, id: &str) {
        let Some(edge) = canvas.edges.iter().find(|edge| edge.id == id) else {
            return;
        };
        self.selected = Some(CanvasSelection::Edge(id.to_string()));
        self.edge_edit = Some(EdgeEdit {
            id: id.to_string(),
            note: edge.note.clone(),
            focus: true,
            opened_at: Instant::now(),
        });
    }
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
        // Автоцентрирование при открытии — не правка пользователя. Ctrl+0
        // ставит center_dirty, и тогда новый вид сохраняется.
        changed = std::mem::take(&mut ui_state.center_dirty);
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
    let to_canvas = |pos: egui::Pos2| pos2((pos.x - origin.x) / zoom, (pos.y - origin.y) / zoom);

    let painter = ui.painter().with_clip_rect(canvas_rect);
    painter.rect_filled(canvas_rect, 0.0, theme::CANVAS.resolve());
    paint_grid(&painter, canvas_rect, origin, zoom);

    let mut action = CanvasAction::None;
    let pin_rects: Vec<(String, Rect)> = canvas
        .pins
        .iter()
        .filter_map(|pin| {
            pins.iter().any(|card| card.id == pin.document_id).then(|| {
                (
                    pin.document_id.clone(),
                    Rect::from_min_size(
                        to_screen(pin.x, pin.y),
                        vec2(PIN_WIDTH * zoom, PIN_HEIGHT * zoom),
                    ),
                )
            })
        })
        .collect();
    let pin_map: HashMap<String, Rect> = pin_rects
        .iter()
        .map(|(id, rect)| (id.clone(), *rect))
        .collect();
    let groups = canvas.groups.clone();
    let group_headers: Vec<Rect> = groups
        .iter()
        .map(|group| {
            let rect = Rect::from_min_size(
                to_screen(group.x, group.y),
                vec2(group.w * zoom, group.h * zoom),
            );
            Rect::from_min_size(rect.min, vec2(rect.width(), GROUP_HEADER_HEIGHT * zoom))
        })
        .collect();

    let toolbar_rect = Rect::from_min_size(
        pos2(canvas_rect.left() + 16.0, canvas_rect.bottom() - 54.0),
        vec2(116.0, 38.0),
    );
    let zoom_rect = Rect::from_min_size(
        pos2(canvas_rect.right() - 184.0, canvas_rect.bottom() - 50.0),
        vec2(170.0, 36.0),
    );
    let over_pin_or_panel = |pos: egui::Pos2| {
        pin_rects.iter().any(|(_, rect)| rect.contains(pos))
            || group_headers.iter().any(|rect| rect.contains(pos))
            || toolbar_rect.contains(pos)
            || zoom_rect.contains(pos)
    };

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

    if pins.is_empty() && canvas.groups.is_empty() {
        paint_empty(&painter, canvas_rect);
    }

    // ── Группы: рамка позади пинов, тянется только за шапку ──────────────
    for group in &groups {
        let rect = Rect::from_min_size(
            to_screen(group.x, group.y),
            vec2(group.w * zoom, group.h * zoom),
        );
        if !canvas_rect.intersects(rect) {
            continue;
        }
        let selected = matches!(
            &ui_state.selected,
            Some(CanvasSelection::Group(id)) if id == &group.id
        );
        let header_rect =
            Rect::from_min_size(rect.min, vec2(rect.width(), GROUP_HEADER_HEIGHT * zoom));
        let header_id = ui.make_persistent_id(("canvas-group", group.id.as_str()));
        let header = ui.interact(
            header_rect,
            header_id.with("header"),
            Sense::click_and_drag(),
        );
        header.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, &group.title)
        });
        let hovered = header.hovered();
        paint_group(
            &painter,
            rect,
            zoom,
            selected,
            hovered,
            ui_state.link_from.is_some(),
        );
        if header.has_focus() {
            painter.rect_stroke(
                header_rect.shrink(1.0),
                (RADIUS_SM as f32 * zoom).clamp(4.0, 10.0),
                Stroke::new(1.0, ACCENT.resolve()),
                StrokeKind::Inside,
            );
        }

        if header.clicked() || header.drag_started() {
            ui_state.selected = Some(CanvasSelection::Group(group.id.clone()));
        }
        if header.dragged() {
            canvas.move_group(
                &group.id,
                header.drag_delta().x / zoom,
                header.drag_delta().y / zoom,
            );
        }
        if header.drag_stopped() {
            changed = true;
        }
        if header.double_clicked() {
            ui_state.begin_group_rename(canvas, &group.id);
        }

        let mut menu_rename = false;
        let mut menu_delete = false;
        header.context_menu(|ui| {
            ui.set_min_width(190.0);
            if ui.button("Переименовать").clicked() {
                menu_rename = true;
                ui.close();
            }
            if ui.button("Удалить группу…").clicked() {
                menu_delete = true;
                ui.close();
            }
        });
        if menu_rename {
            ui_state.begin_group_rename(canvas, &group.id);
        }
        if menu_delete {
            ui_state.selected = Some(CanvasSelection::Group(group.id.clone()));
            ui_state.delete_group = Some((group.id.clone(), Instant::now()));
        }

        let header = if theme::paint_line(
            &painter,
            header_rect.shrink2(vec2(10.0 * zoom, 0.0)),
            &group.title,
            theme::ui((13.0 * zoom).clamp(9.0, 14.0), 600),
            if selected {
                ACCENT_TEXT.resolve()
            } else {
                TEXT.resolve()
            },
            Align2::LEFT_CENTER,
        ) {
            header.on_hover_text(&group.title)
        } else {
            header
        };
        header.on_hover_cursor(egui::CursorIcon::Grab);

        let handle = (GROUP_RESIZE_SIZE * zoom).max(10.0);
        let handle_rect = Rect::from_center_size(
            pos2(rect.right() - handle * 0.5, rect.bottom() - handle * 0.5),
            vec2(handle, handle),
        );
        let resize = ui.interact(
            handle_rect,
            header_id.with("resize"),
            Sense::click_and_drag(),
        );
        resize.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Button, true, "Изменить размер группы")
        });
        paint_group_handle(&painter, handle_rect, selected);
        if resize.dragged() {
            let delta = resize.drag_delta() / zoom;
            if let Some(target) = canvas.groups.iter_mut().find(|g| g.id == group.id) {
                target.w = (target.w + delta.x).max(GROUP_MIN_WIDTH);
                target.h = (target.h + delta.y).max(GROUP_MIN_HEIGHT);
            }
        }
        if resize.drag_stopped() {
            changed = true;
        }
        resize
            .on_hover_cursor(egui::CursorIcon::ResizeNwSe)
            .on_hover_text("Потяните, чтобы изменить размер группы");
    }

    // ── Связи-заметки: пунктир без стрелок, подпись в середине ───────────
    let mut edge_views: Vec<EdgeView> = Vec::new();
    for edge in &canvas.edges {
        let (Some(from), Some(to)) = (pin_map.get(&edge.from), pin_map.get(&edge.to)) else {
            continue;
        };
        let start = rect_edge_point(*from, to.center());
        let end = rect_edge_point(*to, from.center());
        let points = edge_curve_points(start, end);
        let hovered = pointer.is_some_and(|pos| {
            !over_pin_or_panel(pos) && distance_to_polyline(&points, pos) <= EDGE_HIT_TOLERANCE
        });
        let selected = matches!(
            &ui_state.selected,
            Some(CanvasSelection::Edge(id)) if id == &edge.id
        );
        edge_views.push(EdgeView {
            id: edge.id.clone(),
            note: edge.note.clone(),
            mid: quad_point(start, end, 0.5),
            points,
            start,
            end,
            hovered,
            selected,
        });
    }

    for edge in &edge_views {
        let color = if edge.selected {
            ACCENT.resolve()
        } else if edge.hovered {
            ACCENT_TEXT.resolve()
        } else {
            EDGE_COLOR.resolve()
        };
        let stroke = Stroke::new(if edge.selected { 1.8 } else { 1.4 }, color);
        let dash = (7.0 * zoom).clamp(4.0, 10.0);
        let gap = (5.0 * zoom).clamp(3.0, 8.0);
        painter.extend(egui::Shape::dashed_line(&edge.points, stroke, dash, gap));
        let dot = (2.5 * zoom).max(1.5);
        painter.circle_filled(edge.start, dot, color);
        painter.circle_filled(edge.end, dot, color);

        if zoom >= EDGE_LABEL_MIN_ZOOM && !edge.note.trim().is_empty() {
            let font = theme::ui((10.5 * zoom).clamp(9.0, 12.0), 400);
            // Подпись не должна уезжать под карточки: её ширина ограничена
            // свободным промежутком, а сама она сдвинута вбок от пунктира,
            // чтобы линия оставалась видимой.
            let free = edge.start.distance(edge.end);
            let width = (free - 10.0).clamp(48.0, (190.0 * zoom).clamp(90.0, 220.0));
            let delta = edge.end - edge.start;
            let normal = if delta.length() > 0.001 {
                vec2(-delta.y, delta.x) / delta.length()
            } else {
                vec2(0.0, -1.0)
            };
            let center = edge.mid + normal * (14.0 * zoom.max(0.7));
            let label_rect = Rect::from_center_size(center, vec2(width, 17.0 * zoom.max(1.0)));
            painter.rect_filled(
                label_rect,
                (4.0 * zoom).clamp(2.0, 6.0),
                theme::with_alpha(CARD.resolve(), 236),
            );
            theme::paint_line(
                &painter,
                label_rect.shrink2(vec2(5.0, 0.0)),
                &edge.note,
                font,
                if edge.selected {
                    ACCENT_TEXT.resolve()
                } else {
                    TEXT_DIM.resolve()
                },
                Align2::CENTER_CENTER,
            );
        }

        let menu_id = ui.make_persistent_id(("canvas-edge-menu", edge.id.as_str()));
        if edge.hovered {
            if !edge.note.trim().is_empty() {
                if let Some(pos) = pointer {
                    ui.interact(
                        Rect::from_center_size(pos, vec2(1.0, 1.0)),
                        ui.make_persistent_id(("canvas-edge-tip", edge.id.as_str())),
                        Sense::hover(),
                    )
                    .on_hover_text(&edge.note);
                }
            }
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            let primary_clicked = ui.input(|input| input.pointer.primary_clicked());
            if primary_clicked {
                ui_state.selected = Some(CanvasSelection::Edge(edge.id.clone()));
            }
            if ui.input(|input| {
                input
                    .pointer
                    .button_double_clicked(egui::PointerButton::Primary)
            }) {
                ui_state.begin_edge_edit(canvas, &edge.id);
            }
            if ui.input(|input| {
                input
                    .pointer
                    .button_double_clicked(egui::PointerButton::Primary)
            }) {
                ui_state.begin_edge_edit(canvas, &edge.id);
            }
            if ui.input(|input| input.pointer.secondary_clicked()) {
                ui_state.selected = Some(CanvasSelection::Edge(edge.id.clone()));
                egui::Popup::open_id(ui.ctx(), menu_id);
            }
        }

        if egui::Popup::is_id_open(ui.ctx(), menu_id) {
            let mut menu_edit = false;
            let mut menu_delete = false;
            egui::Popup::new(
                menu_id,
                ui.ctx().clone(),
                egui::PopupAnchor::PointerFixed,
                ui.layer_id(),
            )
            .kind(egui::PopupKind::Menu)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.set_min_width(190.0);
                if ui.button("Изменить заметку").clicked() {
                    menu_edit = true;
                    ui.close();
                }
                if ui.button("Удалить связь…").clicked() {
                    menu_delete = true;
                    ui.close();
                }
            });
            if menu_edit {
                ui_state.begin_edge_edit(canvas, &edge.id);
            }
            if menu_delete {
                ui_state.delete_edge = Some((edge.id.clone(), Instant::now()));
            }
        }
    }

    // ── Пины: клик открывает, drag двигает, ПКМ даёт меню ───────────────
    let mut order: Vec<&PinCard> = pins.iter().collect();
    // Выбранный (перетаскиваемый) пин рисуется последним и оказывается
    // поверх остальных карточек.
    order.sort_by_key(|card| {
        usize::from(matches!(
            &ui_state.selected,
            Some(CanvasSelection::Pin(id)) if id == &card.id
        ))
    });
    let groups_menu: Vec<(String, String)> = canvas
        .groups
        .iter()
        .map(|group| (group.id.clone(), group.title.clone()))
        .collect();
    for card in order {
        let Some(pin) = canvas.pins.iter().find(|pin| pin.document_id == card.id) else {
            continue;
        };
        let pin_group = pin.group_id.clone();
        let pos = to_screen(pin.x, pin.y);
        let rect = Rect::from_min_size(pos, vec2(PIN_WIDTH * zoom, PIN_HEIGHT * zoom));
        if !canvas_rect.intersects(rect) {
            continue;
        }
        let id = ui.make_persistent_id(("canvas-pin", card.id.as_str()));
        let response = ui.interact(rect, id, Sense::click_and_drag());
        let selected = matches!(
            &ui_state.selected,
            Some(CanvasSelection::Pin(id)) if id == &card.id
        );
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, &card.title)
        });
        if response.has_focus() || response.drag_started() {
            ui_state.selected = Some(CanvasSelection::Pin(card.id.clone()));
        }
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
            ui_state.selected = Some(CanvasSelection::Pin(card.id.clone()));
        }
        if response.drag_stopped() {
            canvas.assign_pin_group(&card.id);
            changed = true;
        }

        if response.secondary_clicked() {
            ui_state.selected = Some(CanvasSelection::Pin(card.id.clone()));
        }
        let mut menu_open = false;
        let mut menu_rename = false;
        let mut menu_link = false;
        let mut menu_group: Option<Option<String>> = None;
        response.context_menu(|ui| {
            ui.set_min_width(200.0);
            if ui.button("Открыть").clicked() {
                menu_open = true;
                ui.close();
            }
            if ui.button("Переименовать").clicked() {
                menu_rename = true;
                ui.close();
            }
            if ui.button("Связать с…").clicked() {
                menu_link = true;
                ui.close();
            }
            if groups_menu.is_empty() {
                if pin_group.is_some() && ui.button("Без группы").clicked() {
                    menu_group = Some(None);
                    ui.close();
                }
            } else {
                ui.menu_button("В группу →", |ui| {
                    if pin_group.is_some() && ui.button("Без группы").clicked() {
                        menu_group = Some(None);
                        ui.close();
                    }
                    for (group_id, title) in &groups_menu {
                        let current = pin_group.as_deref() == Some(group_id.as_str());
                        if ui.selectable_label(current, title).clicked() {
                            menu_group = Some(Some(group_id.clone()));
                            ui.close();
                        }
                    }
                });
            }
        });

        let link_from = ui_state.link_from.clone();
        if response.clicked() {
            if let Some(from) = link_from {
                if from != card.id {
                    if let Some(edge_id) = canvas.link(&from, &card.id) {
                        ui_state.link_from = None;
                        ui_state.begin_edge_edit(canvas, &edge_id);
                        changed = true;
                    }
                }
            } else if on_pencil {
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
        if menu_link {
            ui_state.selected = Some(CanvasSelection::Pin(card.id.clone()));
            ui_state.link_from = Some(card.id.clone());
        }
        if let Some(group) = menu_group {
            if let Some(pin) = canvas
                .pins
                .iter_mut()
                .find(|pin| pin.document_id == card.id)
            {
                if pin.group_id != group {
                    pin.group_id = group;
                    changed = true;
                }
            }
        }

        let hovered = response.hovered();
        paint_pin(&painter, rect, card, zoom, hovered, selected, show_pencil);
        if let CanvasAction::Open(_) | CanvasAction::Rename(_) = action {
            // Действие уже выбрано; подсказку не показываем, чтобы меню не
            // перекрывалось.
        } else {
            response
                .on_hover_cursor(if ui_state.link_from.is_some() {
                    egui::CursorIcon::Crosshair
                } else {
                    egui::CursorIcon::Grab
                })
                .on_hover_text(pin_tooltip(card));
        }
    }

    // Режим связи: линия от исходного пина к курсору.
    if let Some(from) = &ui_state.link_from {
        if let (Some(rect), Some(pos)) = (pin_map.get(from), pointer) {
            let start = rect_edge_point(*rect, pos);
            painter.extend(egui::Shape::dashed_line(
                &[start, pos],
                Stroke::new(1.5, ACCENT.resolve()),
                7.0,
                5.0,
            ));
            painter.circle_filled(pos, 3.0, ACCENT.resolve());
            let hint = Rect::from_center_size(
                pos2(canvas_rect.center().x, canvas_rect.top() + 24.0),
                vec2(430.0, 28.0),
            );
            painter.rect_filled(hint, RADIUS_SM, CARD.resolve());
            theme::paint_line(
                &painter,
                hint,
                "Свяжите с другим пином · Esc — отмена",
                theme::ui(11.5, 500),
                ACCENT_TEXT.resolve(),
                Align2::CENTER_CENTER,
            );
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }
    }
    if ui_state.link_from.is_some() && background.clicked() {
        ui_state.link_from = None;
    }

    // ── Панель полотна: новая группа ────────────────────────────────────
    let mut add_group = false;
    ui.scope_builder(UiBuilder::new().max_rect(toolbar_rect), |ui| {
        egui::Frame::NONE
            .fill(CARD.resolve())
            .stroke(Stroke::new(1.0, CARD_BORDER.resolve()))
            .corner_radius(RADIUS)
            .inner_margin(egui::Margin::symmetric(6, 4))
            .show(ui, |ui| {
                if ui
                    .add(theme::secondary("+ Группа"))
                    .on_hover_text("Новая группа в центре видимой области")
                    .clicked()
                {
                    add_group = true;
                }
            });
    });
    if add_group {
        let center = to_canvas(canvas_rect.center());
        let id = new_canvas_id("g");
        canvas.groups.push(Group {
            id: id.clone(),
            title: EMPTY_GROUP_TITLE.to_string(),
            x: center.x - GROUP_WIDTH * 0.5,
            y: center.y - GROUP_HEIGHT * 0.5,
            w: GROUP_WIDTH,
            h: GROUP_HEIGHT,
        });
        ui_state.selected = Some(CanvasSelection::Group(id));
        ui_state.link_from = None;
        changed = true;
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

    // ── Клавиатура: Escape, Delete, F2 ──────────────────────────────────
    let escape = ui.input(|input| input.key_pressed(egui::Key::Escape));
    if escape && !ui_state.modal_open() {
        if ui_state.link_from.take().is_none() {
            ui_state.selected = None;
        }
    }
    if background.clicked() && ui_state.link_from.is_none() {
        ui_state.selected = None;
    }
    if !ui_state.modal_open() && !ui.ctx().egui_wants_keyboard_input() {
        if ui.input(|input| input.key_pressed(egui::Key::Delete)) {
            match ui_state.selected.clone() {
                Some(CanvasSelection::Group(id)) => {
                    ui_state.delete_group = Some((id, Instant::now()));
                }
                Some(CanvasSelection::Edge(id)) => {
                    ui_state.delete_edge = Some((id, Instant::now()));
                }
                _ => {}
            }
        }
        if ui.input(|input| input.key_pressed(egui::Key::F2)) {
            if let Some(id) = ui_state.selected_group().map(str::to_owned) {
                ui_state.begin_group_rename(canvas, &id);
            }
        }
    }

    // ── Диалоги полотна ─────────────────────────────────────────────────
    changed |= group_rename_ui(ui, canvas, ui_state);
    changed |= edge_edit_ui(ui, canvas, ui_state);
    changed |= delete_group_ui(ui, canvas, ui_state);
    changed |= delete_edge_ui(ui, canvas, ui_state);

    CanvasResult { action, changed }
}

struct EdgeView {
    id: String,
    note: String,
    mid: egui::Pos2,
    points: Vec<egui::Pos2>,
    start: egui::Pos2,
    end: egui::Pos2,
    hovered: bool,
    selected: bool,
}

fn paint_group(
    painter: &Painter,
    rect: Rect,
    zoom: f32,
    selected: bool,
    hovered: bool,
    linking: bool,
) {
    let radius = (RADIUS_LG as f32 * zoom).clamp(6.0, 22.0);
    let border = if selected {
        Stroke::new(1.6, ACCENT.resolve())
    } else if linking {
        Stroke::new(1.0, theme::with_alpha(ACCENT.resolve(), 90))
    } else if hovered {
        Stroke::new(1.0, ACCENT_TEXT.resolve())
    } else {
        Stroke::new(1.0, GROUP_BORDER.resolve())
    };
    painter.rect(
        rect,
        radius,
        GROUP_FILL.resolve(),
        border,
        StrokeKind::Inside,
    );
    let header_height = (GROUP_HEADER_HEIGHT * zoom).min(rect.height());
    let header = Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + header_height));
    painter.rect_filled(
        header,
        egui::CornerRadius {
            nw: radius.round() as u8,
            ne: radius.round() as u8,
            sw: 0,
            se: 0,
        },
        GROUP_HEADER.resolve(),
    );
}

fn paint_group_handle(painter: &Painter, rect: Rect, selected: bool) {
    let color = if selected {
        ACCENT.resolve()
    } else {
        GROUP_BORDER.resolve()
    };
    let stroke = Stroke::new(1.2, color);
    for inset in [rect.width() * 0.32, rect.width() * 0.16] {
        let grip = rect.shrink(inset);
        painter.line_segment(
            [
                pos2(grip.left(), grip.bottom()),
                pos2(grip.right(), grip.top()),
            ],
            stroke,
        );
    }
}

/// Пересечение отрезка «центр → toward» с рамкой пина: связь начинается
/// на краю карточки, а не под ней.
fn rect_edge_point(rect: Rect, toward: egui::Pos2) -> egui::Pos2 {
    let center = rect.center();
    let delta = toward - center;
    if delta.length_sq() < 1e-6 {
        return center;
    }
    let tx = if delta.x.abs() > 1e-6 {
        rect.width() * 0.5 / delta.x.abs()
    } else {
        f32::INFINITY
    };
    let ty = if delta.y.abs() > 1e-6 {
        rect.height() * 0.5 / delta.y.abs()
    } else {
        f32::INFINITY
    };
    center + delta * tx.min(ty)
}

/// Квадратичная кривая связи: середины хватает, чтобы линия не шла по
/// прямой между карточками.
fn quad_point(start: egui::Pos2, end: egui::Pos2, t: f32) -> egui::Pos2 {
    let mid = start + (end - start) * 0.5;
    let delta = end - start;
    let length = delta.length();
    let normal = if length > 0.001 {
        vec2(-delta.y, delta.x) / length
    } else {
        vec2(0.0, -1.0)
    };
    let control = mid + normal * (length * 0.10).min(36.0);
    let one = 1.0 - t;
    egui::pos2(
        start.x * one * one + control.x * 2.0 * one * t + end.x * t * t,
        start.y * one * one + control.y * 2.0 * one * t + end.y * t * t,
    )
}

fn edge_curve_points(start: egui::Pos2, end: egui::Pos2) -> Vec<egui::Pos2> {
    (0..=EDGE_SAMPLES)
        .map(|step| quad_point(start, end, step as f32 / EDGE_SAMPLES as f32))
        .collect()
}

fn point_segment_distance(point: egui::Pos2, a: egui::Pos2, b: egui::Pos2) -> f32 {
    let ab = b - a;
    let length_sq = ab.length_sq();
    if length_sq <= 1e-6 {
        return point.distance(a);
    }
    let t = ((point - a).dot(ab) / length_sq).clamp(0.0, 1.0);
    point.distance(a + ab * t)
}

fn distance_to_polyline(points: &[egui::Pos2], point: egui::Pos2) -> f32 {
    points
        .windows(2)
        .map(|pair| point_segment_distance(point, pair[0], pair[1]))
        .fold(f32::INFINITY, f32::min)
}

fn group_rename_ui(ui: &mut Ui, canvas: &mut Canvas, state: &mut CanvasUiState) -> bool {
    let Some(mut rename) = state.group_rename.take() else {
        return false;
    };
    let mut changed = false;
    let mut save = false;
    let mut cancel = false;
    let progress = theme::overlay_progress(rename.opened_at);
    if progress < 1.0 {
        ui.ctx().request_repaint();
    }
    let modal = egui::Modal::new(egui::Id::unique(("canvas-group-rename", &rename.id)))
        .frame(theme::modal_frame())
        .backdrop_color(Color32::from_black_alpha(150))
        .show(ui.ctx(), |ui| {
            ui.set_width(420.0);
            ui.set_opacity(progress);
            ui.label(egui::RichText::new("Переименовать группу").font(theme::display(22.0)));
            ui.add_space(8.0);
            let response = ui.add(
                egui::TextEdit::singleline(&mut rename.name)
                    .desired_width(f32::INFINITY)
                    .hint_text(EMPTY_GROUP_TITLE),
            );
            if rename.focus {
                response.request_focus();
                rename.focus = false;
            }
            if let Some(error) = &rename.error {
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(error)
                        .font(theme::ui(12.0, 400))
                        .color(theme::DANGER),
                );
            }
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if ui.add(theme::primary("Сохранить")).clicked() {
                    save = true;
                }
                if ui.add(theme::action("Отмена")).clicked() {
                    cancel = true;
                }
            });
            if ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                save = true;
            }
        });
    if modal.should_close() {
        cancel = true;
    }
    if save {
        let name = rename.name.trim().to_string();
        if name.is_empty() {
            rename.error = Some("Название группы не может быть пустым".into());
        } else if let Some(group) = canvas.groups.iter_mut().find(|group| group.id == rename.id) {
            group.title = name;
            changed = true;
            cancel = true;
        } else {
            cancel = true;
        }
    }
    if !cancel {
        state.group_rename = Some(rename);
    }
    changed
}

fn edge_edit_ui(ui: &mut Ui, canvas: &mut Canvas, state: &mut CanvasUiState) -> bool {
    let Some(mut edit) = state.edge_edit.take() else {
        return false;
    };
    let mut changed = false;
    let mut save = false;
    let mut cancel = false;
    let progress = theme::overlay_progress(edit.opened_at);
    if progress < 1.0 {
        ui.ctx().request_repaint();
    }
    let modal = egui::Modal::new(egui::Id::unique(("canvas-edge-edit", &edit.id)))
        .frame(theme::modal_frame())
        .backdrop_color(Color32::from_black_alpha(150))
        .show(ui.ctx(), |ui| {
            ui.set_width(460.0);
            ui.set_opacity(progress);
            ui.label(egui::RichText::new("Заметка к связи").font(theme::display(22.0)));
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new("Связь — это только заметка. Она не влияет на расчёты.")
                    .font(theme::ui(12.0, 400))
                    .color(TEXT_DIM),
            );
            ui.add_space(8.0);
            let response = ui.add(
                egui::TextEdit::multiline(&mut edit.note)
                    .desired_rows(4)
                    .desired_width(f32::INFINITY)
                    .char_limit(EDGE_NOTE_MAX_CHARS)
                    .hint_text("Например: одинаковое сырьё или общая партия"),
            );
            if edit.focus {
                response.request_focus();
                edit.focus = false;
            }
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(format!(
                    "{}/{}",
                    edit.note.chars().count(),
                    EDGE_NOTE_MAX_CHARS
                ))
                .font(theme::mono(10.5, 400))
                .color(TEXT_FAINT),
            );
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui.add(theme::primary("Сохранить")).clicked() {
                    save = true;
                }
                if ui.add(theme::action("Отмена")).clicked() {
                    cancel = true;
                }
            });
            if ui.input(|input| input.modifiers.command && input.key_pressed(egui::Key::Enter)) {
                save = true;
            }
        });
    if modal.should_close() {
        cancel = true;
    }
    if save {
        if let Some(note) = canvas.edge_note_mut(&edit.id) {
            *note = std::mem::take(&mut edit.note);
            changed = true;
        }
        cancel = true;
    }
    if !cancel {
        state.edge_edit = Some(edit);
    }
    changed
}

fn delete_group_ui(ui: &mut Ui, canvas: &mut Canvas, state: &mut CanvasUiState) -> bool {
    let Some((id, opened_at)) = state.delete_group.take() else {
        return false;
    };
    let mut changed = false;
    match theme::confirm_modal(
        ui.ctx(),
        "canvas-delete-group",
        "Удалить группу?",
        "Расчёты и пины останутся на местах.",
        "Удалить",
        opened_at,
    ) {
        theme::ConfirmAction::Confirmed => {
            changed = canvas.remove_group(&id);
            if state.selected_group() == Some(id.as_str()) {
                state.selected = None;
            }
        }
        theme::ConfirmAction::Cancelled => {}
        theme::ConfirmAction::Open => {
            state.delete_group = Some((id, opened_at));
        }
    }
    changed
}

fn delete_edge_ui(ui: &mut Ui, canvas: &mut Canvas, state: &mut CanvasUiState) -> bool {
    let Some((id, opened_at)) = state.delete_edge.take() else {
        return false;
    };
    let mut changed = false;
    match theme::confirm_modal(
        ui.ctx(),
        "canvas-delete-edge",
        "Удалить связь?",
        "Заметка будет потеряна.",
        "Удалить",
        opened_at,
    ) {
        theme::ConfirmAction::Confirmed => {
            changed = canvas.remove_edge(&id);
            if state.selected_edge() == Some(id.as_str()) {
                state.selected = None;
            }
        }
        theme::ConfirmAction::Cancelled => {}
        theme::ConfirmAction::Open => {
            state.delete_edge = Some((id, opened_at));
        }
    }
    changed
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

    fn pin(id: &str, x: f32, y: f32) -> Pin {
        Pin {
            document_id: id.to_string(),
            x,
            y,
            group_id: None,
        }
    }

    fn group(id: &str, title: &str, x: f32, y: f32) -> Group {
        Group {
            id: id.to_string(),
            title: title.to_string(),
            x,
            y,
            w: GROUP_WIDTH,
            h: GROUP_HEIGHT,
        }
    }

    fn edge(id: &str, from: &str, to: &str, note: &str) -> Edge {
        Edge {
            id: id.to_string(),
            from: from.to_string(),
            to: to.to_string(),
            note: note.to_string(),
        }
    }

    fn card(id: &str) -> PinCard {
        PinCard {
            id: id.to_string(),
            title: format!("Расчёт {id}"),
            kind: DocumentKind::Amino,
            key_result: None,
            dirty: false,
            open: true,
        }
    }

    #[test]
    fn canvas_v2_roundtrip_keeps_groups_edges_and_notes() {
        let root = temp_dir("roundtrip");
        let mut canvas = Canvas::default();
        let mut first = pin("a", 12.0, 34.0);
        first.group_id = Some("g-1".into());
        canvas.pins.push(first);
        canvas.pins.push(pin("b", 280.0, 40.0));
        canvas.groups.push(group("g-1", "Сырьё", 0.0, 0.0));
        canvas
            .edges
            .push(edge("e-1", "a", "b", "общая партия муки"));
        canvas.view.zoom = 1.3;
        canvas.view.pan_x = -12.0;
        canvas.view.pan_y = 8.0;
        canvas.view.mode = CanvasMode::Canvas;
        canvas.save(&root).unwrap();

        let (loaded, found) = Canvas::load(&root);
        assert!(found);
        assert_eq!(loaded, canvas);
        assert_eq!(loaded.version, 2);
        assert_eq!(loaded.pins[0].group_id.as_deref(), Some("g-1"));
        assert_eq!(loaded.edges[0].note, "общая партия муки");
        assert!(!root.join("canvas.json.tmp").exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn v1_canvas_loads_without_rewrite_and_saves_as_v2() {
        let root = temp_dir("v1");
        let v1 = r#"{
            "format": "cibaria-canvas",
            "version": 1,
            "pins": [{"document_id": "a", "x": 10.0, "y": 20.0}],
            "view": {"zoom": 1.0, "pan_x": 0.0, "pan_y": 0.0, "mode": "canvas"}
        }"#;
        fs::write(root.join(CANVAS_FILE), v1).unwrap();
        let before = fs::read(root.join(CANVAS_FILE)).unwrap();

        let (loaded, found) = Canvas::load(&root);
        assert!(found);
        assert_eq!(
            fs::read(root.join(CANVAS_FILE)).unwrap(),
            before,
            "load не пишет файл"
        );
        assert_eq!(loaded.version, CANVAS_VERSION);
        assert_eq!(loaded.pins.len(), 1);
        assert_eq!(loaded.pins[0].group_id, None);
        assert!(loaded.groups.is_empty());
        assert!(loaded.edges.is_empty());

        loaded.save(&root).unwrap();
        let saved: serde_json::Value =
            serde_json::from_slice(&fs::read(root.join(CANVAS_FILE)).unwrap()).unwrap();
        assert_eq!(saved["version"], 2);
        assert!(saved["groups"].is_array());
        assert!(saved["edges"].is_array());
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
            r#"{"format":"cibaria-canvas","version":9,"pins":[],"view":{}}"#,
        )
        .unwrap();
        let (_, found) = Canvas::load(&root);
        assert!(!found);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn sanitize_drops_orphans_bad_edges_and_keeps_empty_groups() {
        let mut canvas = Canvas::default();
        canvas.pins.push(pin("a", 0.0, 0.0));
        canvas.pins.push(pin("a", 0.0, 300.0));
        canvas.pins.push(pin("ghost", 10.0, 10.0));
        canvas.pins[0].group_id = Some("g-missing".into());
        canvas.pins[1].group_id = Some("g-1".into());
        canvas.groups.push(Group {
            id: "g-1".into(),
            title: "  ".into(),
            x: 0.0,
            y: 0.0,
            w: 10.0,
            h: 10.0,
        });
        canvas
            .groups
            .push(group("g-empty", "Заготовка", 900.0, 900.0));
        canvas.edges.push(edge("e-1", "a", "ghost", "осиротевшая"));
        canvas.edges.push(edge("e-2", "a", "a", "петля"));
        canvas.edges.push(edge("e-3", "a", "ghost", "дубль"));
        canvas.edges.push(edge("e-4", "a", "nope", "нет пина"));

        canvas.sync(&[amino("a")]);

        assert_eq!(canvas.pins.len(), 1);
        assert_eq!(canvas.pins[0].document_id, "a");
        assert_eq!(canvas.pins[0].group_id, None, "чужой group_id сброшен");
        assert_eq!(canvas.groups.len(), 2, "пустая группа выживает");
        assert_eq!(canvas.groups[0].title, EMPTY_GROUP_TITLE);
        assert!(canvas.groups[0].w >= GROUP_MIN_WIDTH);
        assert!(canvas.groups[0].h >= GROUP_MIN_HEIGHT);
        assert!(canvas.edges.is_empty(), "связи без пинов удалены");
    }

    #[test]
    fn sanitize_keeps_one_edge_per_unordered_pair() {
        let mut canvas = Canvas::default();
        canvas.pins.push(pin("a", 0.0, 0.0));
        canvas.pins.push(pin("b", 300.0, 0.0));
        canvas.edges.push(edge("e-1", "a", "b", "первая заметка"));
        canvas.edges.push(edge("e-2", "b", "a", "дубликат"));
        canvas.sync(&[amino("a"), amino("b")]);
        assert_eq!(canvas.edges.len(), 1);
        assert_eq!(canvas.edges[0].id, "e-1");
        assert_eq!(canvas.edges[0].note, "первая заметка");
    }

    #[test]
    fn notes_roundtrip_empty_and_max_length() {
        let root = temp_dir("notes");
        let mut canvas = Canvas::default();
        canvas.pins.push(pin("a", 0.0, 0.0));
        canvas.pins.push(pin("b", 300.0, 0.0));
        canvas.pins.push(pin("c", 600.0, 0.0));
        let long: String = "я".repeat(EDGE_NOTE_MAX_CHARS);
        canvas.edges.push(edge("e-1", "a", "b", ""));
        canvas.edges.push(edge("e-2", "b", "c", &long));
        canvas.save(&root).unwrap();
        let (loaded, found) = Canvas::load(&root);
        assert!(found);
        assert_eq!(loaded.edges.len(), 2);
        assert_eq!(loaded.edges[0].note, "");
        assert_eq!(loaded.edges[1].note, long);
        let _ = fs::remove_dir_all(root);

        let mut canvas = Canvas::default();
        canvas.pins.push(pin("a", 0.0, 0.0));
        canvas.pins.push(pin("b", 300.0, 0.0));
        let too_long: String = "x".repeat(EDGE_NOTE_MAX_CHARS + 40);
        canvas.edges.push(edge("e-1", "a", "b", &too_long));
        canvas.sync(&[amino("a"), amino("b")]);
        assert_eq!(canvas.edges[0].note.chars().count(), EDGE_NOTE_MAX_CHARS);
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
        assert_eq!(first.pins[0], pin("a", AMINO_X, PINS_TOP));
        assert_eq!(first.pins[1], pin("b", BREAD_X, PINS_TOP));
        assert_eq!(
            first.pins[2],
            pin("c", AMINO_X, PINS_TOP + PIN_HEIGHT + PIN_GAP_Y)
        );
        assert_eq!(
            first.pins[3],
            pin("d", BREAD_X, PINS_TOP + PIN_HEIGHT + PIN_GAP_Y)
        );
        assert!(
            !first.sync(&documents),
            "повторная раскладка не меняет пины"
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn orphan_pins_are_purged() {
        let mut canvas = Canvas::default();
        canvas.pins.push(pin("ghost", 10.0, 10.0));
        canvas.pins.push(pin("a", 0.0, PINS_TOP));
        canvas.pins.push(pin("a", 0.0, 300.0));
        assert!(canvas.sync(&[amino("a")]));
        assert_eq!(canvas.pins.len(), 1);
        assert_eq!(canvas.pins[0].document_id, "a");
    }

    #[test]
    fn moving_group_moves_only_its_pins() {
        let mut canvas = Canvas::default();
        canvas.pins.push(pin("a", 10.0, 20.0));
        canvas.pins.push(pin("b", 30.0, 40.0));
        canvas.pins.push(pin("c", 500.0, 600.0));
        canvas.pins[0].group_id = Some("g-1".into());
        canvas.pins[1].group_id = Some("g-1".into());
        canvas.pins[2].group_id = Some("g-2".into());
        canvas.groups.push(group("g-1", "Первая", 0.0, 0.0));
        canvas.groups.push(group("g-2", "Вторая", 480.0, 580.0));

        assert!(canvas.move_group("g-1", 12.0, -7.0));
        assert_eq!(canvas.groups[0].x, 12.0);
        assert_eq!(canvas.groups[0].y, -7.0);
        assert_eq!(canvas.pins[0].x, 22.0);
        assert_eq!(canvas.pins[0].y, 13.0);
        assert_eq!(canvas.pins[1].x, 42.0);
        assert_eq!(canvas.pins[1].y, 33.0);
        assert_eq!(canvas.pins[2].x, 500.0, "чужой пин не двигается");
        assert_eq!(canvas.pins[2].y, 600.0);
        assert_eq!(canvas.groups[1].x, 480.0);
    }

    #[test]
    fn drop_membership_uses_pin_center_and_topmost_group() {
        let mut canvas = Canvas::default();
        canvas.pins.push(pin("a", 0.0, 0.0));
        canvas.groups.push(group("bottom", "Нижняя", 0.0, 0.0));
        canvas.groups.push(group("top", "Верхняя", 100.0, 0.0));

        assert!(canvas.assign_pin_group("a"));
        assert_eq!(canvas.pins[0].group_id.as_deref(), Some("top"));
        assert!(!canvas.assign_pin_group("a"), "повторный drop не меняет");

        canvas.pins[0].x = 2000.0;
        canvas.pins[0].y = 2000.0;
        assert!(canvas.assign_pin_group("a"));
        assert_eq!(canvas.pins[0].group_id, None);
    }

    #[test]
    fn one_edge_per_pair_and_no_self_links() {
        let mut canvas = Canvas::default();
        canvas.pins.push(pin("a", 0.0, 0.0));
        canvas.pins.push(pin("b", 300.0, 0.0));
        canvas.pins.push(pin("c", 600.0, 0.0));

        let first = canvas.link("a", "b").unwrap();
        let again = canvas.link("b", "a").unwrap();
        assert_eq!(first, again);
        assert_eq!(canvas.edges.len(), 1);
        assert!(canvas.link("a", "a").is_none());
        assert!(canvas.link("a", "missing").is_none());
        assert!(canvas.link("a", "c").is_some());
        assert_eq!(canvas.edges.len(), 2);
    }

    #[test]
    fn edge_hit_test_follows_the_curve() {
        let start = pos2(0.0, 100.0);
        let end = pos2(200.0, 100.0);
        let points = edge_curve_points(start, end);
        let mid = quad_point(start, end, 0.5);
        assert!(distance_to_polyline(&points, mid) <= 0.5);
        assert!(distance_to_polyline(&points, pos2(100.0, 0.0)) > EDGE_HIT_TOLERANCE);
        let edge_start = rect_edge_point(
            Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 50.0)),
            pos2(200.0, 25.0),
        );
        assert!((edge_start.x - 100.0).abs() < 0.001);
    }

    #[test]
    fn canvas_ui_smoke_with_group_and_edge_handles_clicks() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut canvas = Canvas::default();
        canvas.pins.push(pin("a", 40.0, 120.0));
        canvas.pins.push(pin("b", 420.0, 120.0));
        canvas.pins[0].group_id = Some("g-1".into());
        canvas.groups.push(group("g-1", "Сырьё", 10.0, 90.0));
        canvas.edges.push(edge("e-1", "a", "b", "общая партия"));
        let cards = vec![card("a"), card("b")];
        let mut state = CanvasUiState::new(false);
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 820.0));

        // Кадр 1: наводим курсор на шапку группы (origin 20,20).
        let header = pos2(20.0 + 10.0 + 100.0, 20.0 + 90.0 + 16.0);
        let input = egui::RawInput {
            screen_rect: Some(screen),
            events: vec![egui::Event::PointerMoved(header)],
            ..Default::default()
        };
        let output = ctx.run_ui(input, |ui| {
            let _ = super::ui(ui, &mut canvas, &mut state, &cards);
        });
        output.drop_without_applying_deltas();

        // Кадр 2: нажатие.
        let input = egui::RawInput {
            screen_rect: Some(screen),
            events: vec![egui::Event::PointerButton {
                pos: header,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Default::default(),
            }],
            ..Default::default()
        };
        let output = ctx.run_ui(input, |ui| {
            let _ = super::ui(ui, &mut canvas, &mut state, &cards);
        });
        output.drop_without_applying_deltas();

        // Кадр 3: отпускание — шапка выбирает группу.
        let input = egui::RawInput {
            screen_rect: Some(screen),
            events: vec![egui::Event::PointerButton {
                pos: header,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Default::default(),
            }],
            ..Default::default()
        };
        let output = ctx.run_ui(input, |ui| {
            let _ = super::ui(ui, &mut canvas, &mut state, &cards);
        });
        output.drop_without_applying_deltas();

        assert_eq!(
            state.selected,
            Some(CanvasSelection::Group("g-1".into())),
            "клик по шапке выбирает группу"
        );
        assert_eq!(canvas.groups.len(), 1);
        assert_eq!(canvas.edges.len(), 1);
        assert_eq!(canvas.pins.len(), 2);
    }

    fn run_canvas_frame(
        ctx: &egui::Context,
        canvas: &mut Canvas,
        state: &mut CanvasUiState,
        cards: &[PinCard],
        screen: Rect,
        events: Vec<egui::Event>,
    ) -> bool {
        let mut changed = false;
        let input = egui::RawInput {
            screen_rect: Some(screen),
            events,
            ..Default::default()
        };
        let output = ctx.run_ui(input, |ui| {
            let result = super::ui(ui, canvas, state, cards);
            changed = result.changed;
        });
        output.drop_without_applying_deltas();
        changed
    }

    fn press(pos: egui::Pos2) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: Default::default(),
        }
    }

    fn release(pos: egui::Pos2) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: Default::default(),
        }
    }

    #[test]
    fn canvas_ui_drag_group_moves_only_its_pins() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut canvas = Canvas::default();
        canvas.pins.push(pin("a", 40.0, 120.0));
        canvas.pins.push(pin("b", 500.0, 120.0));
        canvas.pins[0].group_id = Some("g-1".into());
        canvas.groups.push(group("g-1", "Сырьё", 10.0, 90.0));
        let cards = vec![card("a"), card("b")];
        let mut state = CanvasUiState::new(false);
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 820.0));
        let header = pos2(30.0 + 180.0, 110.0 + 16.0);

        let mut changed = false;
        changed |= run_canvas_frame(
            &ctx,
            &mut canvas,
            &mut state,
            &cards,
            screen,
            vec![egui::Event::PointerMoved(header)],
        );
        changed |= run_canvas_frame(
            &ctx,
            &mut canvas,
            &mut state,
            &cards,
            screen,
            vec![press(header)],
        );
        changed |= run_canvas_frame(
            &ctx,
            &mut canvas,
            &mut state,
            &cards,
            screen,
            vec![egui::Event::PointerMoved(header + vec2(40.0, 20.0))],
        );
        changed |= run_canvas_frame(
            &ctx,
            &mut canvas,
            &mut state,
            &cards,
            screen,
            vec![release(header + vec2(40.0, 20.0))],
        );

        assert!(changed, "перетаскивание сохраняется");
        assert!((canvas.groups[0].x - 50.0).abs() < 0.01);
        assert!((canvas.groups[0].y - 110.0).abs() < 0.01);
        assert!((canvas.pins[0].x - 80.0).abs() < 0.01);
        assert!((canvas.pins[0].y - 140.0).abs() < 0.01);
        assert_eq!(canvas.pins[1].x, 500.0, "чужой пин не двигается");
        assert_eq!(canvas.pins[1].y, 120.0);
    }

    #[test]
    fn canvas_ui_resize_group_keeps_pins() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut canvas = Canvas::default();
        canvas.pins.push(pin("a", 40.0, 120.0));
        canvas.pins[0].group_id = Some("g-1".into());
        canvas.groups.push(group("g-1", "Сырьё", 10.0, 90.0));
        let cards = vec![card("a")];
        let mut state = CanvasUiState::new(false);
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 820.0));
        let handle = pos2(30.0 + 360.0 - 7.0, 110.0 + 240.0 - 7.0);

        run_canvas_frame(
            &ctx,
            &mut canvas,
            &mut state,
            &cards,
            screen,
            vec![egui::Event::PointerMoved(handle)],
        );
        run_canvas_frame(
            &ctx,
            &mut canvas,
            &mut state,
            &cards,
            screen,
            vec![press(handle)],
        );
        run_canvas_frame(
            &ctx,
            &mut canvas,
            &mut state,
            &cards,
            screen,
            vec![egui::Event::PointerMoved(handle + vec2(60.0, 40.0))],
        );
        run_canvas_frame(
            &ctx,
            &mut canvas,
            &mut state,
            &cards,
            screen,
            vec![release(handle + vec2(60.0, 40.0))],
        );

        assert!((canvas.groups[0].w - 420.0).abs() < 0.01);
        assert!((canvas.groups[0].h - 280.0).abs() < 0.01);
        assert_eq!(canvas.pins[0].x, 40.0, "ресайз не двигает пины");
        assert_eq!(canvas.pins[0].y, 120.0);
        assert_eq!(canvas.pins[0].group_id.as_deref(), Some("g-1"));
    }

    #[test]
    fn canvas_ui_drag_pin_out_of_group_clears_membership() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut canvas = Canvas::default();
        canvas.pins.push(pin("a", 40.0, 120.0));
        canvas.pins[0].group_id = Some("g-1".into());
        canvas.groups.push(group("g-1", "Сырьё", 10.0, 90.0));
        let cards = vec![card("a")];
        let mut state = CanvasUiState::new(false);
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 820.0));
        let center = pos2(
            20.0 + 40.0 + PIN_WIDTH * 0.5,
            20.0 + 120.0 + PIN_HEIGHT * 0.5,
        );
        let outside = center + vec2(600.0, 300.0);

        run_canvas_frame(
            &ctx,
            &mut canvas,
            &mut state,
            &cards,
            screen,
            vec![egui::Event::PointerMoved(center)],
        );
        run_canvas_frame(
            &ctx,
            &mut canvas,
            &mut state,
            &cards,
            screen,
            vec![press(center)],
        );
        run_canvas_frame(
            &ctx,
            &mut canvas,
            &mut state,
            &cards,
            screen,
            vec![egui::Event::PointerMoved(outside)],
        );
        run_canvas_frame(
            &ctx,
            &mut canvas,
            &mut state,
            &cards,
            screen,
            vec![release(outside)],
        );

        assert_eq!(
            canvas.pins[0].group_id, None,
            "пин, вытянутый из группы, теряет членство"
        );
        assert!(canvas.pins[0].x > 400.0, "пин переехал");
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
