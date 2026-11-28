//! Модальное окно «О Cibaria»: версия, шрифты и лицензии.

use eframe::egui::{self, vec2, Color32, Id, Rect, RichText, Sense, Stroke, StrokeKind, Ui};

use crate::icons::{self, Icon};
use crate::motion;
use crate::theme::{self, ACCENT_TEXT, CARD, CARD_BORDER, TEXT, TEXT_DIM, TEXT_FAINT};

fn open_id() -> Id {
    Id::unique("cibaria-about-open")
}

fn opened_at_id() -> Id {
    Id::unique("cibaria-about-opened-at")
}

pub fn open(ctx: &egui::Context) {
    let now = ctx.input(|input| input.time) as f32;
    ctx.data_mut(|data| {
        data.insert_temp(open_id(), true);
        data.insert_temp(opened_at_id(), now);
    });
    ctx.request_repaint();
}

pub fn ui(ctx: &egui::Context) {
    let is_open = ctx.data(|data| data.get_temp::<bool>(open_id()).unwrap_or(false));
    if !is_open {
        return;
    }
    let opened_at = ctx.data(|data| data.get_temp::<f32>(opened_at_id()).unwrap_or(0.0));
    let now = ctx.input(|input| input.time) as f32;
    let progress = if motion::enabled() {
        ((now - opened_at) / motion::OVERLAY).clamp(0.0, 1.0)
    } else {
        1.0
    };
    if progress < 1.0 {
        ctx.request_repaint();
    }

    let mut close = false;
    let modal = egui::Modal::new(Id::unique("cibaria-about"))
        .backdrop_color(Color32::from_black_alpha(150))
        .frame(theme::card_frame().inner_margin(24).shadow(egui::Shadow {
            offset: [0, 4],
            blur: 20,
            spread: 0,
            color: Color32::from_black_alpha(80),
        }))
        .show(ctx, |ui| {
            ui.set_width(540.0);
            ui.set_opacity(progress);
            ui.add_space((1.0 - progress) * 8.0);
            about_body(ui);
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if ui.add(theme::primary("Закрыть")).clicked() {
                    close = true;
                }
            });
        });
    if modal.should_close() || close {
        ctx.data_mut(|data| data.insert_temp(open_id(), false));
        ctx.request_repaint();
    }
}

fn about_body(ui: &mut Ui) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::hover());
        ui.painter().rect(
            rect,
            16.0,
            CARD.resolve(),
            Stroke::new(1.0, CARD_BORDER.resolve()),
            StrokeKind::Inside,
        );
        icons::paint(
            ui.painter(),
            Rect::from_center_size(rect.center(), vec2(40.0, 40.0)),
            Icon::Wheat,
            ACCENT_TEXT.resolve(),
        );
        ui.add_space(14.0);
        ui.vertical(|ui| {
            ui.label(
                RichText::new("Cibaria")
                    .font(theme::display(34.0))
                    .color(ACCENT_TEXT),
            );
            ui.label(
                RichText::new(format!("Версия {}", env!("CARGO_PKG_VERSION")))
                    .font(theme::mono(12.0, 400))
                    .color(TEXT_FAINT),
            );
        });
    });
    ui.add_space(14.0);
    ui.label(
        RichText::new("Расчёты состава и выхода: КРАС и БЦ, BreadCalc.")
            .font(theme::ui(14.0, 500))
            .color(TEXT),
    );
    ui.label(
        RichText::new(
            "Локальное приложение для лабораторных расчётов. Рабочие папки — обычные \
             каталоги, данные не покидают компьютер.",
        )
        .font(theme::ui(12.5, 400))
        .color(TEXT_DIM),
    );
    ui.add_space(12.0);
    ui.separator();
    ui.add_space(8.0);
    ui.label(
        RichText::new("ШРИФТЫ")
            .font(theme::ui(11.0, 600))
            .color(TEXT_FAINT),
    );
    for (name, role) in [
        ("Manrope", "интерфейс, 400/500/600"),
        ("Literata", "заголовки и «Cibaria», 600"),
        ("IBM Plex Mono", "числа, формулы и таблицы, 400/500"),
    ] {
        ui.horizontal(|ui| {
            ui.label(RichText::new(name).font(theme::ui(12.5, 500)).color(TEXT));
            ui.label(
                RichText::new(role)
                    .font(theme::ui(12.0, 400))
                    .color(TEXT_FAINT),
            );
        });
    }
    ui.add_space(8.0);
    ui.label(
        RichText::new("Шрифты распространяются по SIL Open Font License 1.1.")
            .font(theme::ui(12.0, 400))
            .color(TEXT_FAINT),
    );
    ui.add_space(6.0);
    egui::CollapsingHeader::new(RichText::new("Тексты лицензий").font(theme::ui(12.5, 500)))
        .id_salt("about-licenses")
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("about-license-scroll")
                .max_height(220.0)
                .show(ui, |ui| {
                    for (title, text) in [
                        (
                            "Manrope — OFL 1.1",
                            include_str!("../../../assets/fonts/OFL-Manrope.txt"),
                        ),
                        (
                            "Literata — OFL 1.1",
                            include_str!("../../../assets/fonts/OFL-Literata.txt"),
                        ),
                        (
                            "IBM Plex Mono — OFL 1.1",
                            include_str!("../../../assets/fonts/OFL-IBMPlexMono.txt"),
                        ),
                    ] {
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(title)
                                .font(theme::ui(11.5, 600))
                                .color(TEXT_DIM),
                        );
                        ui.label(
                            RichText::new(text)
                                .font(theme::mono(10.0, 400))
                                .color(TEXT_FAINT),
                        );
                    }
                });
        });
}
