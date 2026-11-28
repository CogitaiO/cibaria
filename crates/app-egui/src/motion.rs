//! Тайминги и общий выключатель анимаций.
//!
//! Все длительности собраны здесь; при `reduce_motion` они становятся нулевыми,
//! поэтому интерфейс меняется мгновенно, а не «дёргается».

use std::sync::atomic::{AtomicBool, Ordering};

/// Наведение на кнопку или строку.
pub const HOVER: f32 = 0.12;
/// Мягкое нажатие.
pub const PRESS: f32 = 0.08;
/// Переезд индикатора вкладок.
pub const TABS: f32 = 0.18;
/// Появление и исчезновение тостов и модалок.
pub const OVERLAY: f32 = 0.20;
/// Пересчёт чисел, полос и сегментов.
pub const RECALC: f32 = 0.22;
/// Одно мягкое подсвечивание лимитирующей аминокислоты.
pub const LIMIT_GLOW: f32 = 0.60;
/// Подсветка строки таблицы после клика по графику (пакет B).
#[allow(dead_code)]
pub const CHART_HIGHLIGHT: f32 = 1.20;
/// Сколько живёт тост «успех» или «информация».
pub const TOAST_HOLD: f32 = 2.50;
/// Сколько живёт тост-ошибка.
pub const TOAST_ERROR_HOLD: f32 = 5.00;

static ENABLED: AtomicBool = AtomicBool::new(true);

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

pub fn set_enabled(enabled: bool) {
    ENABLED.store(enabled, Ordering::Relaxed);
}

/// Длительность с учётом «Уменьшить анимацию».
pub fn duration(base: f32) -> f32 {
    if enabled() {
        base
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reduce_motion_zeroes_custom_durations() {
        let previous = enabled();
        set_enabled(false);
        assert_eq!(duration(RECALC), 0.0);
        assert_eq!(duration(TABS), 0.0);
        set_enabled(previous);
        assert!(duration(RECALC) > 0.0);
    }
}
