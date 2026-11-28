//! Короткие уведомления в правом нижнем углу.
//!
//! Очередь чистых функций (`ToastQueue`) отделена от отрисовки: тайминги
//! можно проверить без egui. Repaint запрашивается только пока тост жив.

use std::cell::RefCell;
use std::time::Duration;

use eframe::egui::{
    self, pos2, vec2, Align2, Color32, Id, Rect, Sense, Shadow, Stroke, StrokeKind, Ui,
};

use crate::icons::{self, Icon};
use crate::motion;
use crate::theme::{self, ACCENT_TEXT, CARD_BORDER, DANGER, DANGER_BG, DOCK, TEXT, TEXT_FAINT};

const MAX_TOASTS: usize = 3;
const WIDTH: f32 = 286.0;
const HEIGHT: f32 = 46.0;
const GAP: f32 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Success,
    Info,
    Error,
}

impl Kind {
    pub const fn total_life(self) -> f32 {
        match self {
            Self::Success | Self::Info => motion::TOAST_HOLD,
            Self::Error => motion::TOAST_ERROR_HOLD,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ToastItem {
    pub text: String,
    pub kind: Kind,
    pub born: f32,
}

#[derive(Default, Debug)]
pub struct ToastQueue {
    items: Vec<ToastItem>,
}

impl ToastQueue {
    pub fn push(&mut self, text: impl Into<String>, kind: Kind, now: f32) -> bool {
        let text = text.into();
        if text.trim().is_empty() {
            return false;
        }
        if let Some(existing) = self.items.iter_mut().find(|item| item.text == text) {
            existing.born = now;
            existing.kind = kind;
            return false;
        }
        if self.items.len() >= MAX_TOASTS {
            self.items.remove(0);
        }
        self.items.push(ToastItem {
            text,
            kind,
            born: now,
        });
        true
    }

    pub fn prune(&mut self, now: f32) {
        self.items.retain(|item| {
            let age = (now - item.born).max(0.0);
            age < item.kind.total_life()
        });
    }

    pub fn items(&self) -> &[ToastItem] {
        &self.items
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn click_remove(&mut self, index: usize) {
        if index < self.items.len() {
            self.items.remove(index);
        }
    }
}

/// 0…1: прозрачность с плавным появлением и исчезновением.
pub fn alpha(item: &ToastItem, now: f32) -> f32 {
    if !motion::enabled() {
        return 1.0;
    }
    let fade = motion::OVERLAY;
    let age = (now - item.born).max(0.0);
    let total = item.kind.total_life();
    let fade_in = (age / fade).clamp(0.0, 1.0);
    let fade_out = ((total - age) / fade).clamp(0.0, 1.0);
    fade_in.min(fade_out)
}

/// 0…1: остаток жизни для тонкой полоски таймера.
pub fn remaining(item: &ToastItem, now: f32) -> f32 {
    let age = (now - item.born).max(0.0);
    (1.0 - age / item.kind.total_life()).clamp(0.0, 1.0)
}

thread_local! {
    static TOASTS: RefCell<ToastQueue> = RefCell::new(ToastQueue::default());
}

fn now(ctx: &egui::Context) -> f32 {
    ctx.input(|input| input.time) as f32
}

pub fn success(ctx: &egui::Context, text: impl Into<String>) {
    push(ctx, text, Kind::Success);
}

pub fn info(ctx: &egui::Context, text: impl Into<String>) {
    push(ctx, text, Kind::Info);
}

pub fn error(ctx: &egui::Context, text: impl Into<String>) {
    push(ctx, text, Kind::Error);
}

fn push(ctx: &egui::Context, text: impl Into<String>, kind: Kind) {
    let now = now(ctx);
    let added = TOASTS.with(|queue| queue.borrow_mut().push(text, kind, now));
    if added {
        ctx.request_repaint();
    }
}

fn icon_for(kind: Kind) -> Icon {
    match kind {
        Kind::Success => Icon::Check,
        Kind::Info => Icon::Info,
        Kind::Error => Icon::Alert,
    }
}

fn colors(kind: Kind) -> (Color32, Color32, Color32) {
    match kind {
        Kind::Success => (
            ACCENT_TEXT.resolve(),
            DOCK.resolve(),
            theme::ACCENT.resolve(),
        ),
        Kind::Info => (
            ACCENT_TEXT.resolve(),
            DOCK.resolve(),
            theme::ACCENT.resolve(),
        ),
        Kind::Error => (DANGER.resolve(), DANGER_BG.resolve(), DANGER.resolve()),
    }
}

/// Рисует очередь над нижней панелью. `bottom_offset` — высота панели.
pub fn ui(ctx: &egui::Context, bottom_offset: f32) {
    let now = now(ctx);
    TOASTS.with(|queue| {
        let mut queue = queue.borrow_mut();
        queue.prune(now);
        if queue.is_empty() {
            return;
        }
        let count = queue.len();
        let total_height = count as f32 * HEIGHT + (count.saturating_sub(1)) as f32 * GAP;
        let area = egui::Area::new(Id::unique("cibaria-toasts"))
            .order(egui::Order::Middle)
            .anchor(Align2::RIGHT_BOTTOM, vec2(-16.0, -(16.0 + bottom_offset)))
            .interactable(true);
        let response = area.show(ctx, |ui| {
            ui.set_width(WIDTH);
            ui.set_height(total_height);
            ui.spacing_mut().item_spacing = vec2(0.0, GAP);
            let mut remove = None;
            for (index, item) in queue.items().iter().enumerate() {
                if toast_ui(ui, item, now) {
                    remove = Some(index);
                }
            }
            remove
        });
        if let Some(index) = response.inner {
            queue.click_remove(index);
            ctx.request_repaint();
        }

        // Пока тост жив, обновляем таймер и затухание; после — тишина.
        ctx.request_repaint_after(Duration::from_millis(33));
    });
}

fn toast_ui(ui: &mut Ui, item: &ToastItem, now: f32) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(WIDTH, HEIGHT), Sense::click());
    let alpha = alpha(item, now);
    let (fg, bg, bar) = colors(item.kind);
    let opacity = |color: Color32| {
        Color32::from_rgba_unmultiplied(
            color.r(),
            color.g(),
            color.b(),
            (color.a() as f32 * alpha) as u8,
        )
    };

    ui.painter().add(
        Shadow {
            offset: [0, 2],
            blur: 8,
            spread: 0,
            color: opacity(Color32::from_black_alpha(50)),
        }
        .as_shape(rect, theme::RADIUS),
    );
    ui.painter().rect(
        rect,
        theme::RADIUS,
        opacity(bg),
        Stroke::new(1.0, opacity(CARD_BORDER.resolve())),
        StrokeKind::Inside,
    );
    ui.painter().rect_filled(
        Rect::from_min_size(rect.min, vec2(3.0, rect.height())),
        theme::RADIUS,
        opacity(bar),
    );

    let icon_rect =
        Rect::from_center_size(pos2(rect.left() + 24.0, rect.center().y), vec2(18.0, 18.0));
    icons::paint(ui.painter(), icon_rect, icon_for(item.kind), opacity(fg));
    let text_rect = Rect::from_min_max(
        pos2(rect.left() + 42.0, rect.top() + 5.0),
        pos2(rect.right() - 34.0, rect.bottom() - 5.0),
    );
    let elided = theme::paint_line(
        ui.painter(),
        text_rect,
        &item.text,
        theme::ui(13.0, 500),
        opacity(TEXT.resolve()),
        Align2::LEFT_CENTER,
    );
    let close_rect =
        Rect::from_center_size(pos2(rect.right() - 18.0, rect.center().y), vec2(18.0, 18.0));
    icons::paint(
        ui.painter(),
        close_rect.shrink(3.0),
        Icon::Close,
        opacity(TEXT_FAINT.resolve()),
    );
    let bar_rect = Rect::from_min_max(
        pos2(rect.left() + 1.0, rect.bottom() - 2.0),
        pos2(rect.right() - 1.0, rect.bottom()),
    );
    ui.painter()
        .rect_filled(bar_rect, 1.0, opacity(CARD_BORDER.resolve()));
    let progress = remaining(item, now);
    ui.painter().rect_filled(
        Rect::from_min_size(bar_rect.min, vec2(bar_rect.width() * progress, 2.0)),
        1.0,
        opacity(bar),
    );

    let response = response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(if elided {
            format!("{}\nНажмите, чтобы закрыть", item.text)
        } else {
            "Нажмите, чтобы закрыть".to_string()
        });
    response.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queue_is_capped_and_deduplicated() {
        let mut queue = ToastQueue::default();
        assert!(queue.push("Сохранено", Kind::Success, 0.0));
        assert!(!queue.push("Сохранено", Kind::Success, 1.0));
        assert_eq!(queue.len(), 1);
        queue.push("Отчёт готов", Kind::Success, 1.0);
        queue.push("Скопировано", Kind::Info, 1.0);
        queue.push("Ошибка", Kind::Error, 1.0);
        assert_eq!(queue.len(), MAX_TOASTS);
        assert_eq!(queue.items()[0].text, "Отчёт готов");
    }

    #[test]
    fn lifetimes_prune_after_deadline() {
        assert_eq!(Kind::Success.total_life(), 2.5);
        assert_eq!(Kind::Error.total_life(), 5.0);
        let mut queue = ToastQueue::default();
        queue.push("ok", Kind::Success, 0.0);
        queue.prune(2.4);
        assert_eq!(queue.len(), 1);
        queue.prune(2.6);
        assert!(queue.is_empty());
    }

    #[test]
    fn fade_and_timer_are_bounded() {
        let item = ToastItem {
            text: "x".into(),
            kind: Kind::Success,
            born: 0.0,
        };
        assert!((0.0..=1.0).contains(&alpha(&item, 0.0)));
        assert!((0.0..=1.0).contains(&alpha(&item, 1.25)));
        assert_eq!(remaining(&item, 0.0), 1.0);
        assert_eq!(remaining(&item, 10.0), 0.0);
    }
}
