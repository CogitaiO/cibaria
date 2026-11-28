//! Лабораторные расчёты — десктоп-приложение (Rust + gpui).
//!
//! Режимы: Работа 16 (КРАС и БЦ белка сырья) и BreadCalc (выход хлеба).

mod app_view;
mod bread;
mod shell;
mod tokens;
mod window_frame;

use gpui::{
    px, size, App, AppContext, Application, Bounds, TitlebarOptions, WindowBounds,
    WindowDecorations, WindowOptions,
};
use shell::AppRoot;

fn main() {
    Application::new().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1280.0), px(820.0)), cx);
        // GNOME Wayland не предоставляет серверное оформление окон.
        let client_decorations = cx.compositor_name() == "Wayland";
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("Лабораторные расчёты — Work 16 · BreadCalc".into()),
                    ..Default::default()
                }),
                window_min_size: Some(size(px(1080.0), px(700.0))),
                window_decorations: client_decorations.then_some(WindowDecorations::Client),
                ..Default::default()
            },
            |window, cx| {
                cx.new(|cx| {
                    if client_decorations {
                        cx.observe_window_appearance(window, |_, window, _| window.refresh())
                            .detach();
                    }
                    AppRoot::new(cx)
                })
            },
        )
        .unwrap();
        cx.activate(true);
    });
}
