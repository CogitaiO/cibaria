//! Векторные иконки Cibaria и кнопка-иконка с клавиатурным фокусом.

use eframe::egui::{
    self, pos2, vec2, Color32, Painter, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui,
    WidgetInfo,
};

use crate::motion;
use crate::theme::{self, ACCENT, DANGER, HOVER, PRESSED, TEXT, TEXT_DIM, TEXT_FAINT};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Folder,
    Plus,
    Save,
    Report,
    Theme,
    Trash,
    Close,
    ChevronRight,
    ChevronDown,
    Pencil,
    Search,
    Molecule,
    Wheat,
    Flask,
    Pin,
    Tabs,
    Reset,
    Check,
    Info,
    Alert,
}

impl Icon {
    pub const fn from_mode(mode: theme::Mode) -> Self {
        match mode {
            theme::Mode::Amino => Self::Molecule,
            theme::Mode::Bread => Self::Wheat,
            theme::Mode::Lab => Self::Flask,
        }
    }
}

/// Рисует иконку в квадрате `rect`. Толщина штриха — 1.5 px в сетке 16 px.
pub fn paint(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let scale = rect.width().min(rect.height()) / 16.0;
    let p = |x: f32, y: f32| pos2(rect.left() + x * scale, rect.top() + y * scale);
    let stroke = Stroke::new((1.5 * scale).max(1.0), color);
    let line = |points: &[(f32, f32)]| {
        let points: Vec<_> = points.iter().map(|(x, y)| p(*x, *y)).collect();
        painter.add(Shape::line(points, stroke));
    };
    let segment = |a: (f32, f32), b: (f32, f32)| {
        painter.line_segment([p(a.0, a.1), p(b.0, b.1)], stroke);
    };
    let circle = |x: f32, y: f32, r: f32| {
        painter.circle_stroke(p(x, y), r * scale, stroke);
    };
    let dot = |x: f32, y: f32, r: f32| {
        painter.circle_filled(p(x, y), r * scale, color);
    };

    match icon {
        Icon::Folder => {
            line(&[
                (2.0, 4.5),
                (6.2, 4.5),
                (7.6, 6.5),
                (14.0, 6.5),
                (14.0, 13.0),
                (2.0, 13.0),
                (2.0, 4.5),
            ]);
        }
        Icon::Plus => {
            segment((8.0, 3.0), (8.0, 13.0));
            segment((3.0, 8.0), (13.0, 8.0));
        }
        Icon::Save => {
            line(&[
                (3.0, 2.5),
                (11.5, 2.5),
                (13.0, 4.0),
                (13.0, 13.5),
                (3.0, 13.5),
                (3.0, 2.5),
            ]);
            line(&[(5.5, 2.5), (5.5, 6.5), (10.5, 6.5), (10.5, 2.5)]);
            line(&[(5.5, 13.5), (5.5, 9.5), (10.5, 9.5), (10.5, 13.5)]);
        }
        Icon::Report => {
            line(&[
                (4.0, 2.0),
                (9.5, 2.0),
                (12.0, 4.5),
                (12.0, 14.0),
                (4.0, 14.0),
                (4.0, 2.0),
            ]);
            line(&[(9.5, 2.0), (9.5, 4.5), (12.0, 4.5)]);
            segment((6.0, 7.2), (10.0, 7.2));
            segment((6.0, 9.6), (10.0, 9.6));
            segment((6.0, 12.0), (8.6, 12.0));
        }
        Icon::Theme => {
            circle(8.0, 8.0, 5.6);
            dot(6.2, 6.0, 1.0);
            dot(10.0, 6.0, 1.0);
            dot(8.2, 10.2, 1.0);
        }
        Icon::Trash => {
            segment((2.8, 4.5), (13.2, 4.5));
            line(&[(6.2, 4.5), (6.2, 2.6), (9.8, 2.6), (9.8, 4.5)]);
            line(&[(4.4, 4.5), (5.2, 13.6), (10.8, 13.6), (11.6, 4.5)]);
            segment((6.8, 6.8), (7.1, 11.5));
            segment((9.2, 6.8), (8.9, 11.5));
        }
        Icon::Close => {
            segment((4.2, 4.2), (11.8, 11.8));
            segment((11.8, 4.2), (4.2, 11.8));
        }
        Icon::ChevronRight => line(&[(6.0, 3.5), (10.5, 8.0), (6.0, 12.5)]),
        Icon::ChevronDown => line(&[(3.5, 6.0), (8.0, 10.5), (12.5, 6.0)]),
        Icon::Pencil => {
            line(&[
                (3.0, 12.9),
                (3.7, 9.6),
                (10.8, 2.5),
                (13.5, 5.2),
                (6.4, 12.3),
                (3.0, 12.9),
            ]);
            segment((9.6, 3.7), (12.3, 6.4));
            segment((3.7, 9.6), (6.4, 12.3));
        }
        Icon::Search => {
            circle(7.0, 7.0, 4.2);
            segment((10.1, 10.1), (13.4, 13.4));
        }
        Icon::Molecule => {
            let mut points = Vec::with_capacity(6);
            for index in 0..6 {
                let angle =
                    std::f32::consts::TAU * index as f32 / 6.0 - std::f32::consts::TAU / 12.0;
                points.push((8.0 + angle.cos() * 4.2, 8.0 + angle.sin() * 4.2));
            }
            let points: Vec<_> = points.into_iter().map(|(x, y)| p(x, y)).collect();
            painter.add(Shape::closed_line(points, stroke));
            circle(8.0, 8.0, 1.5);
            dot(12.4, 6.1, 1.2);
            dot(5.9, 11.4, 1.2);
        }
        Icon::Wheat => {
            segment((8.0, 14.2), (8.0, 5.2));
            for y in [6.2, 8.6, 11.0] {
                line(&[(8.0, y + 0.2), (6.2, y - 1.5)]);
                line(&[(8.0, y + 0.2), (9.8, y - 1.5)]);
            }
            line(&[(8.0, 5.2), (8.0, 3.0)]);
            line(&[(8.0, 5.0), (6.8, 3.2)]);
            line(&[(8.0, 5.0), (9.2, 3.2)]);
        }
        Icon::Flask => {
            line(&[(8.0, 2.4), (8.0, 7.0)]);
            line(&[(6.2, 2.4), (9.8, 2.4)]);
            line(&[(8.0, 7.0), (3.4, 13.2)]);
            line(&[(8.0, 7.0), (12.6, 13.2)]);
            line(&[(4.6, 10.4), (11.4, 10.4)]);
            line(&[(3.4, 13.2), (12.6, 13.2)]);
        }
        Icon::Pin => {
            // Канцелярская кнопка: шляпка, юбка и игла.
            segment((6.0, 2.6), (10.0, 2.6));
            segment((6.0, 2.6), (6.8, 6.0));
            segment((10.0, 2.6), (9.2, 6.0));
            segment((5.0, 6.0), (11.0, 6.0));
            segment((8.0, 6.0), (8.0, 12.8));
            segment((6.8, 12.8), (9.2, 12.8));
        }
        Icon::Tabs => {
            line(&[
                (2.5, 5.2),
                (10.6, 5.2),
                (10.6, 13.2),
                (2.5, 13.2),
                (2.5, 5.2),
            ]);
            line(&[(5.2, 2.8), (13.5, 2.8), (13.5, 10.6)]);
        }
        Icon::Reset => {
            let start = -0.55_f32;
            let sweep = std::f32::consts::TAU * 0.78;
            let points: Vec<(f32, f32)> = (0..=20)
                .map(|index| {
                    let angle = start + sweep * index as f32 / 20.0;
                    (8.0 + 4.4 * angle.cos(), 8.0 + 4.4 * angle.sin())
                })
                .collect();
            line(&points);
            let tip = (8.0 + 4.4 * start.cos(), 8.0 + 4.4 * start.sin());
            segment(tip, (tip.0 - 2.1, tip.1 - 0.2));
            segment(tip, (tip.0 - 0.2, tip.1 + 2.1));
        }
        Icon::Check => line(&[(3.0, 8.4), (6.5, 11.8), (13.0, 4.2)]),
        Icon::Info => {
            circle(8.0, 8.0, 5.6);
            segment((8.0, 7.2), (8.0, 11.2));
            dot(8.0, 4.9, 0.9);
        }
        Icon::Alert => {
            line(&[(8.0, 2.4), (14.0, 13.4), (2.0, 13.4), (8.0, 2.4)]);
            segment((8.0, 6.4), (8.0, 9.6));
            dot(8.0, 11.4, 0.9);
        }
    }
}

/// IconButton: отдельная hit-area, Tab-фокус, Enter/Space (через egui),
/// подсказка и disabled-состояние.
pub struct IconButton<'a> {
    icon: Icon,
    tooltip: &'a str,
    size: f32,
    selected: bool,
    enabled: bool,
    danger: bool,
    show_background: bool,
}

impl<'a> IconButton<'a> {
    pub fn new(icon: Icon, tooltip: &'a str) -> Self {
        Self {
            icon,
            tooltip,
            size: 18.0,
            selected: false,
            enabled: true,
            danger: false,
            show_background: true,
        }
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    #[allow(dead_code)] // часть контракта IconButton
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }

    /// Без подложки — для плотных строк и вкладок.
    pub fn bare(mut self) -> Self {
        self.show_background = false;
        self
    }
}

impl egui::Widget for IconButton<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let enabled = self.enabled && ui.is_enabled();
        if !enabled {
            ui.scope(|ui| {
                ui.disable();
                self.body(ui, false)
            })
            .inner
        } else {
            self.body(ui, true)
        }
    }
}

impl IconButton<'_> {
    fn body(self, ui: &mut Ui, enabled: bool) -> Response {
        let hit = (self.size + 10.0).max(28.0);
        let (rect, response) = ui.allocate_exact_size(vec2(hit, hit), Sense::click());
        response.widget_info(|| {
            let mut info = WidgetInfo::labeled(egui::Role::Button, enabled, self.tooltip);
            info.selected = self.selected.then_some(true);
            info
        });
        let hovered = enabled && response.hovered();
        let pressed = enabled && response.is_pointer_button_down_on();
        let hover_t = ui.ctx().animate_bool_with_time(
            response.id.with("hover"),
            hovered,
            motion::duration(motion::HOVER),
        );
        let press_t = ui.ctx().animate_bool_with_time(
            response.id.with("press"),
            pressed,
            motion::duration(motion::PRESS),
        );

        if self.show_background {
            let base = if self.selected {
                let accent = ACCENT.resolve();
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 44)
            } else if hovered {
                HOVER.resolve()
            } else {
                Color32::TRANSPARENT
            };
            let fill = if pressed {
                theme::lerp_color(base, PRESSED.resolve(), press_t)
            } else {
                base
            };
            let strength = if self.selected {
                1.0
            } else {
                hover_t.max(press_t)
            };
            let alpha = (fill.a() as f32 * strength) as u8;
            if alpha > 0 {
                let tinted = Color32::from_rgba_unmultiplied(fill.r(), fill.g(), fill.b(), alpha);
                ui.painter().rect_filled(rect, theme::RADIUS_SM, tinted);
            }
        }
        if response.has_focus() {
            ui.painter().rect_stroke(
                rect.shrink(1.0),
                theme::RADIUS_SM,
                Stroke::new(1.0, ACCENT.resolve()),
                StrokeKind::Inside,
            );
        }

        let base = if self.danger {
            TEXT_FAINT.resolve()
        } else {
            TEXT_DIM.resolve()
        };
        let color = if !enabled {
            base.linear_multiply(0.45)
        } else if self.danger && (hovered || response.has_focus()) {
            DANGER.resolve()
        } else if hovered || response.has_focus() {
            if self.danger {
                DANGER.resolve()
            } else {
                TEXT.resolve()
            }
        } else if self.selected {
            TEXT.resolve()
        } else {
            base
        };
        let icon_rect = Rect::from_center_size(rect.center(), vec2(self.size, self.size));
        paint(ui.painter(), icon_rect, self.icon, color);

        if enabled {
            response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(self.tooltip)
        } else {
            response
        }
    }
}
