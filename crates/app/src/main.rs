//! Лабораторные расчёты — десктоп-приложение (Rust + gpui).
//!
//! Режимы: Работа 16 (КРАС и БЦ белка сырья) и BreadCalc (выход хлеба).

mod app_view;
mod bread;
mod shell;
mod tokens;

use gpui::{
    px, size, App, AppContext, Application, Bounds, TitlebarOptions, WindowBounds, WindowOptions,
};
use shell::AppRoot;

fn main() {
    Application::new().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1280.0), px(820.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("Лабораторные расчёты — Work 16 · BreadCalc".into()),
                    ..Default::default()
                }),
                window_min_size: Some(size(px(1080.0), px(700.0))),
                ..Default::default()
            },
            |_, cx| cx.new(|cx| AppRoot::new(cx)),
        )
        .unwrap();
        cx.activate(true);
    });
}
