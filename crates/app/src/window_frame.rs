use gpui::{
    div, prelude::*, px, rgb, CursorStyle, Decorations, Div, MouseButton, ResizeEdge, Stateful,
    Tiling, Window,
};

use crate::tokens::{CHROME, HOVER, PRESSED, RADIUS_SM, TEXT};

const RESIZE_WIDTH: f32 = 5.0;

fn client_tiling(window: &Window) -> Option<Tiling> {
    match window.window_decorations() {
        Decorations::Client { tiling } if !window.is_fullscreen() => Some(tiling),
        _ => None,
    }
}

pub fn decorate(content: Div, window: &Window) -> Div {
    let Some(tiling) = client_tiling(window) else {
        return content.size_full();
    };

    use ResizeEdge::*;
    div()
        .size_full()
        .flex()
        .flex_col()
        .bg(rgb(CHROME))
        .when(!tiling.top, |d| {
            d.child(resize_row([TopLeft, Top, TopRight], tiling))
        })
        .child(
            div()
                .flex()
                .flex_1()
                .min_h_0()
                .when(!tiling.left, |d| {
                    d.child(resize_handle(Left).w(px(RESIZE_WIDTH)))
                })
                .child(content.flex_1().min_w_0())
                .when(!tiling.right, |d| {
                    d.child(resize_handle(Right).w(px(RESIZE_WIDTH)))
                }),
        )
        .when(!tiling.bottom, |d| {
            d.child(resize_row([BottomLeft, Bottom, BottomRight], tiling))
        })
}

fn resize_row([left, edge, right]: [ResizeEdge; 3], tiling: Tiling) -> Div {
    div()
        .flex()
        .flex_shrink_0()
        .h(px(RESIZE_WIDTH))
        .when(!tiling.left, |d| {
            d.child(resize_handle(left).w(px(RESIZE_WIDTH)))
        })
        .child(resize_handle(edge).flex_1())
        .when(!tiling.right, |d| {
            d.child(resize_handle(right).w(px(RESIZE_WIDTH)))
        })
}

fn resize_handle(edge: ResizeEdge) -> Div {
    use CursorStyle::*;
    use ResizeEdge::*;
    let cursor = match edge {
        Top | Bottom => ResizeUpDown,
        Left | Right => ResizeLeftRight,
        TopLeft | BottomRight => ResizeUpLeftDownRight,
        TopRight | BottomLeft => ResizeUpRightDownLeft,
    };

    div()
        .flex_shrink_0()
        .cursor(cursor)
        .on_mouse_down(MouseButton::Left, move |_, window, _| {
            window.start_window_resize(edge);
        })
}

pub fn drag_area(area: Div, window: &Window) -> Div {
    if client_tiling(window).is_none() {
        return area;
    }

    let controls = window.window_controls();
    area.h_full()
        .on_mouse_down(MouseButton::Left, move |event, window, _| {
            if controls.maximize && event.click_count == 2 {
                window.zoom_window();
            } else {
                window.start_window_move();
            }
        })
        .when(controls.window_menu, |d| {
            d.on_mouse_down(MouseButton::Right, |event, window, _| {
                window.show_window_menu(event.position);
            })
        })
}

pub fn add_controls(bar: Div, window: &Window) -> Div {
    if client_tiling(window).is_none() {
        return bar;
    }

    let controls = window.window_controls();
    let (zoom_icon, zoom_label) = if window.is_maximized() {
        ("❐", "Восстановить размер")
    } else {
        ("□", "Развернуть")
    };

    let buttons = div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap_1()
        .when(controls.minimize, |d| {
            d.child(control(
                "window-minimize",
                "−",
                "Свернуть",
                |window| window.minimize_window(),
            ))
        })
        .when(controls.maximize, |d| {
            d.child(control(
                "window-maximize",
                zoom_icon,
                zoom_label,
                |window| window.zoom_window(),
            ))
        })
        .child(control(
            "window-close",
            "×",
            "Закрыть",
            Window::remove_window,
        ));

    bar.child(drag_area(div().flex_1().min_w_0(), window))
        .child(buttons)
}

fn control(
    id: &'static str,
    icon: &'static str,
    label: &'static str,
    action: fn(&mut Window),
) -> Stateful<Div> {
    div()
        .id(id)
        .size(px(32.0))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(RADIUS_SM))
        .cursor_pointer()
        .text_color(rgb(TEXT))
        .hover(|s| s.bg(rgb(HOVER)))
        .active(|s| s.bg(rgb(PRESSED)))
        .on_click(move |event, window, _| {
            if event.standard_click() {
                action(window);
            }
        })
        .tooltip(move |_, cx| cx.new(|_| ControlTooltip(label)).into())
        .child(icon)
}

struct ControlTooltip(&'static str);

impl Render for ControlTooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_2()
            .py_1()
            .rounded(px(RADIUS_SM))
            .bg(rgb(CHROME))
            .text_sm()
            .text_color(rgb(TEXT))
            .child(self.0)
    }
}
