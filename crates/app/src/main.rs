//! amino-calc — десктоп-приложение Работы 16 (Rust + gpui).

mod app_view;
mod tokens;

use app_view::Calculator;
use gpui::{
    px, size, App, AppContext, Application, Bounds, TitlebarOptions, WindowBounds, WindowOptions,
};

fn main() {
    Application::new().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1220.0), px(790.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("КРАС и БЦ — Работа 16".into()),
                    ..Default::default()
                }),
                window_min_size: Some(size(px(1024.0), px(660.0))),
                ..Default::default()
            },
            |_, cx| cx.new(|cx| Calculator::new(cx)),
        )
        .unwrap();
        cx.activate(true);
    });
}
