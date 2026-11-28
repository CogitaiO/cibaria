//! Оболочка приложения: переключатель работ и общий верхний бар.
//! Добавление новой лабораторной — новый режим `Mode` + отдельная view.

use gpui::{div, prelude::*, px, rgb, App, Context, ElementId, Entity, FontWeight, Window};

use crate::app_view::Calculator;
use crate::bread::BreadView;
use crate::tokens::{
    ACCENT_TEXT, CANVAS, CARD, CARD_BORDER, CHROME, HOVER, PRESSED, RADIUS_SM, SEPARATOR, TEXT,
    TEXT_FAINT,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Amino,
    Bread,
}

pub struct AppRoot {
    mode: Mode,
    amino: Entity<Calculator>,
    bread: Entity<BreadView>,
}

impl AppRoot {
    pub fn new(cx: &mut App) -> Self {
        let amino = cx.new(|cx| Calculator::new(cx));
        let bread = cx.new(|cx| BreadView::new(cx));
        Self { mode: Mode::Amino, amino, bread }
    }

    fn tab(
        &self,
        mode: Mode,
        title: &'static str,
        subtitle: &'static str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let selected = self.mode == mode;
        let mut tab = div()
            .id(ElementId::Name(format!("tab-{title}").into()))
            .flex()
            .flex_col()
            .gap_0p5()
            .px_3()
            .py_1p5()
            .rounded(px(RADIUS_SM))
            .hover(|mut s| {
                s.mouse_cursor = Some(gpui::CursorStyle::PointingHand);
                s.bg(rgb(HOVER))
            })
            .active(|s| s.bg(rgb(PRESSED)))
            .on_click(cx.listener(move |this, _e, _w, cx| {
                this.mode = mode;
                cx.notify();
            }))
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(if selected { TEXT } else { TEXT_FAINT }))
                    .child(title),
            )
            .child(div().text_xs().text_color(rgb(TEXT_FAINT)).child(subtitle));
        if selected {
            tab = tab
                .bg(rgb(CARD))
                .border_1()
                .border_color(rgb(CARD_BORDER));
        }
        tab
    }
}

impl Render for AppRoot {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(CANVAS))
            .text_color(rgb(TEXT))
            .child(
                div()
                    .h(px(50.0))
                    .flex_shrink_0()
                    .px_4()
                    .flex()
                    .items_center()
                    .gap_4()
                    .bg(rgb(CHROME))
                    .border_b_1()
                    .border_color(rgb(SEPARATOR))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(ACCENT_TEXT))
                                    .child("Лабораторные расчёты"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(TEXT_FAINT))
                                    .child("коллекция работ"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(self.tab(Mode::Amino, "КРАС и БЦ", "Работа 16 · белок сырья", cx))
                            .child(self.tab(Mode::Bread, "BreadCalc", "выход хлеба · (4)–(15)", cx)),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .when(self.mode == Mode::Amino, |d| d.child(self.amino.clone()))
                    .when(self.mode == Mode::Bread, |d| d.child(self.bread.clone())),
            )
    }
}
