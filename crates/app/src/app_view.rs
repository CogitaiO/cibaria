//! Корневое представление: форма ввода, пресеты, таблица AC, КРАС/БЦ, отчёт.
//!
//! Оформление — только через токены (см. [`crate::tokens`]), как требует
//! перенесённая дизайн-система PhotoCraft.

use std::time::Duration;

use amino_core::{
    calculate, format_report, presets, report::default_report_name, CalcResult, Input, Preset,
    ALL_AC,
};
use gpui::{
    div, font, prelude::*, px, rgb, rgba, App, ClipboardItem, Context, Div, ElementId, Font,
    FontWeight, FocusHandle, KeyDownEvent, SharedString, Window,
};

use crate::tokens::{
    fmt1, fmt_num, mono_font, parse_num, timestamp, ACCENT, ACCENT_BORDER, ACCENT_SOFT,
    ACCENT_TEXT, CANVAS, CARD, CARD_BORDER, CHROME, DANGER, DANGER_SOFT, DOCK, FIELD,
    FIELD_BORDER, HOVER, PRIMARY_BG, PRIMARY_HOVER, PRIMARY_PRESSED, PRIMARY_TEXT, PRESSED,
    RADIUS, RADIUS_LG, RADIUS_SM, SEPARATOR, TEXT, TEXT_DIM, TEXT_FAINT, WARNING, WARNING_SOFT,
};

struct Field {
    label: &'static str,
    placeholder: &'static str,
    /// Числовые поля набираются моноширинным шрифтом (правило типографики).
    numeric: bool,
    value: String,
    /// Позиция каретки в символах (не байтах).
    caret: usize,
    handle: FocusHandle,
    error: Option<SharedString>,
}

impl Field {
    fn new(label: &'static str, placeholder: &'static str, numeric: bool, cx: &mut App) -> Self {
        Self {
            label,
            placeholder,
            numeric,
            value: String::new(),
            caret: 0,
            handle: cx.focus_handle(),
            error: None,
        }
    }

    fn set_value(&mut self, v: String) {
        self.value = v;
        self.caret = self.value.chars().count();
    }

    fn len_chars(&self) -> usize {
        self.value.chars().count()
    }

    fn byte_pos(&self, n: usize) -> usize {
        self.value
            .char_indices()
            .nth(n)
            .map(|(i, _)| i)
            .unwrap_or_else(|| self.value.len())
    }

    fn insert_char(&mut self, ch: char) {
        let pos = self.byte_pos(self.caret);
        self.value.insert(pos, ch);
        self.caret += 1;
    }

    fn insert_str(&mut self, s: &str) {
        for ch in s.chars() {
            if !ch.is_control() && ch != '\n' && ch != '\r' {
                self.insert_char(ch);
            }
        }
    }

    fn backspace(&mut self) {
        if self.caret == 0 {
            return;
        }
        let chars: Vec<char> = self.value.chars().collect();
        let mut v: String = chars[..self.caret - 1].iter().collect();
        v.extend(chars[self.caret..].iter());
        self.value = v;
        self.caret -= 1;
    }

    fn delete(&mut self) {
        if self.caret >= self.len_chars() {
            return;
        }
        let chars: Vec<char> = self.value.chars().collect();
        let mut v: String = chars[..self.caret].iter().collect();
        v.extend(chars[self.caret + 1..].iter());
        self.value = v;
    }
}

pub struct Calculator {
    fields: Vec<Field>,
    presets: Vec<Preset>,
    /// Пресет, загруженный в форму (None, если пользователь редактировал сам).
    active_preset: Option<usize>,
    result: Option<CalcResult>,
    /// Последние расчёты, свежие в начале списка.
    history: Vec<CalcResult>,
    banner: Option<SharedString>,
    status: Option<SharedString>,
    mono: Option<Font>,
}

impl Calculator {
    pub fn new(cx: &mut App) -> Self {
        let mut fields = Vec::with_capacity(10);
        fields.push(Field::new("Сырьё", "например, Горох", false, cx));
        fields.push(Field::new("Белок m_b, г/100 г", "20,5", true, cx));
        for acid in ALL_AC {
            fields.push(Field::new(acid.name_ru(), "0", true, cx));
        }
        let mut this = Self {
            fields,
            presets: presets(),
            active_preset: None,
            result: None,
            history: Vec::new(),
            banner: None,
            status: None,
            mono: mono_font(cx).map(font),
        };
        // Стартовый пример — горох из табл. 38: приложение сразу показывает
        // корректный расчёт (КРАС 50,9 %, БЦ 49,1 %).
        let pea = this.presets[0].input.clone();
        this.active_preset = Some(0);
        this.fill_fields(&pea);
        this.recalc();
        this
    }

    // ── расчёт ────────────────────────────────────────────────────────────

    fn read_input(&mut self) -> Option<Input> {
        let name = self.fields[0].value.trim().to_string();

        let mb_raw = self.fields[1].value.clone();
        let Some(mb) = parse_num(&mb_raw) else {
            self.fields[1].error = Some(input_error(&mb_raw, "должно быть больше 0").into());
            return None;
        };
        if mb <= 0.0 {
            self.fields[1].error = Some("должно быть больше 0".into());
            return None;
        }

        let mut amounts = [0.0f64; 8];
        let mut ok = true;
        for (i, f) in self.fields.iter_mut().enumerate().skip(2) {
            let raw = f.value.clone();
            match parse_num(&raw) {
                Some(v) if v >= 0.0 => amounts[i - 2] = v,
                Some(_) => {
                    f.error = Some("не может быть отрицательным".into());
                    ok = false;
                }
                None => {
                    f.error = Some(placeholder_error(&raw).into());
                    ok = false;
                }
            }
        }
        if !ok {
            return None;
        }

        Some(Input {
            name,
            protein_per_100g: mb,
            amounts_mg_per_100g: amounts,
        })
    }

    fn recalc(&mut self) {
        for f in &mut self.fields {
            f.error = None;
        }
        self.banner = None;

        let Some(input) = self.read_input() else {
            self.result = None;
            self.banner = Some("Проверьте подсвеченные поля".into());
            return;
        };

        match calculate(&input) {
            Ok(r) => {
                let fresh = self.history.first().map(|h| h.input.clone()) != Some(input.clone());
                self.result = Some(r.clone());
                if fresh {
                    self.history.insert(0, r);
                    self.history.truncate(12);
                }
            }
            Err(e) => {
                self.result = None;
                self.banner = Some(e.to_string().into());
            }
        }
    }

    // ── действия ──────────────────────────────────────────────────────────

    fn fill_fields(&mut self, inp: &Input) {
        self.fields[0].set_value(inp.name.clone());
        self.fields[1].set_value(fmt_num(inp.protein_per_100g));
        for (i, &a) in inp.amounts_mg_per_100g.iter().enumerate() {
            self.fields[2 + i].set_value(fmt_num(a));
        }
    }

    fn load_preset(&mut self, idx: usize, cx: &mut Context<Self>) {
        let inp = self.presets[idx].input.clone();
        self.active_preset = Some(idx);
        self.fill_fields(&inp);
        self.recalc();
        self.flash(format!("Пресет загружен: {}", inp.name).into(), cx);
    }

    fn restore_history(&mut self, idx: usize, cx: &mut Context<Self>) {
        let Some(inp) = self.history.get(idx).map(|r| r.input.clone()) else {
            return;
        };
        self.active_preset = None;
        self.fill_fields(&inp);
        self.recalc();
        cx.notify();
    }

    fn reset(&mut self, cx: &mut Context<Self>) {
        for f in &mut self.fields {
            f.set_value(String::new());
            f.error = None;
        }
        self.active_preset = None;
        self.result = None;
        self.banner = None;
        self.status = None;
        cx.notify();
    }

    fn copy_report(&mut self, cx: &mut Context<Self>) {
        let Some(r) = &self.result else {
            self.banner = Some("Сначала появится результат расчёта".into());
            cx.notify();
            return;
        };
        cx.write_to_clipboard(ClipboardItem::new_string(format_report(r)));
        self.flash("Отчёт скопирован в буфер обмена".into(), cx);
    }

    fn save_report(&mut self, cx: &mut Context<Self>) {
        let Some(r) = self.result.clone() else {
            self.banner = Some("Сначала появится результат расчёта".into());
            cx.notify();
            return;
        };
        let text = format_report(&r);
        let fname = default_report_name(&timestamp());
        let home = std::env::var_os("HOME")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from("."));
        let rx = cx.prompt_for_new_path(&home, Some(&fname));
        cx.spawn(async move |this, cx| {
            let path = rx.await.ok().and_then(|res| res.ok()).flatten();
            let Some(path) = path else {
                let _ = this.update(cx, |v, cx| {
                    v.status = Some("Сохранение отменено".into());
                    cx.notify();
                });
                return;
            };
            let res = std::fs::write(&path, &text);
            let _ = this.update(cx, move |v, cx| {
                v.status = Some(match res {
                    Ok(_) => format!("Отчёт сохранён: {}", path.display()).into(),
                    Err(e) => format!("Не удалось сохранить: {e}").into(),
                });
                cx.notify();
            });
        })
        .detach();
    }

    fn flash(&mut self, msg: SharedString, cx: &mut Context<Self>) {
        self.status = Some(msg);
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_secs(5))
                .await;
            let _ = this.update(cx, |v, cx| {
                v.status = None;
                cx.notify();
            });
        })
        .detach();
    }

    // ── ввод с клавиатуры ─────────────────────────────────────────────────

    fn on_field_key(
        &mut self,
        idx: usize,
        e: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ks = &e.keystroke;
        let key = ks.key.as_str();
        let mods = &ks.modifiers;

        if mods.platform {
            return;
        }
        if mods.control {
            match key {
                "s" => self.save_report(cx),
                "v" => {
                    if let Some(text) = cx.read_from_clipboard().and_then(|it| it.text()) {
                        let before = self.fields[idx].value.clone();
                        self.fields[idx].insert_str(&text);
                        if self.fields[idx].value != before {
                            self.active_preset = None;
                            self.recalc();
                            cx.notify();
                        }
                    }
                }
                _ => {}
            }
            return;
        }
        if mods.alt {
            return;
        }

        match key {
            "backspace" => {
                self.fields[idx].backspace();
            }
            "delete" => {
                self.fields[idx].delete();
            }
            "left" => {
                self.fields[idx].caret = self.fields[idx].caret.saturating_sub(1);
                cx.notify();
                return;
            }
            "right" => {
                let len = self.fields[idx].len_chars();
                if self.fields[idx].caret < len {
                    self.fields[idx].caret += 1;
                }
                cx.notify();
                return;
            }
            "home" => {
                self.fields[idx].caret = 0;
                cx.notify();
                return;
            }
            "end" => {
                let len = self.fields[idx].len_chars();
                self.fields[idx].caret = len;
                cx.notify();
                return;
            }
            "return" | "enter" => {
                self.recalc();
                let next = (idx + 1).min(self.fields.len() - 1);
                let h = self.fields[next].handle.clone();
                window.focus(&h);
                cx.notify();
                return;
            }
            "escape" => {
                window.blur();
                return;
            }
            _ => {
                let Some(ch) = ks.key_char.as_deref().and_then(|s| s.chars().next()) else {
                    return;
                };
                if ch.is_control() {
                    return;
                }
                self.fields[idx].insert_char(ch);
            }
        }
        // Любое изменение значения пересчитываем сразу: формулы дешёвые,
        // а таблица и КРАС/БЦ обновляются «на лету».
        self.active_preset = None;
        self.recalc();
        cx.notify();
    }

    // ── отрисовка ─────────────────────────────────────────────────────────

    /// Стиль для чисел: моноширинный шрифт, если он найден в системе.
    fn numeric(&self, d: gpui::Div) -> gpui::Div {
        match &self.mono {
            Some(f) => d.font(f.clone()),
            None => d,
        }
    }

    fn render_field(&self, idx: usize, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let f = &self.fields[idx];
        let focused = f.handle.is_focused(window);
        let border = if f.error.is_some() {
            rgb(DANGER)
        } else if focused {
            rgba(ACCENT_BORDER)
        } else {
            rgb(FIELD_BORDER)
        };
        let chars: Vec<char> = f.value.chars().collect();
        let caret = f.caret.min(chars.len());
        let before: String = chars[..caret].iter().collect();
        let after: String = chars[caret..].iter().collect();
        let placeholder = f.placeholder;
        let handle = f.handle.clone();
        let empty = chars.is_empty();
        let numeric = f.numeric;
        let mono = self.mono.clone();

        div()
            .flex()
            .flex_col()
            .gap_1()
            .min_w_0()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .truncate()
                            .text_color(rgb(TEXT_DIM))
                            .child(f.label),
                    )
                    .when_some(f.error.clone(), |d, err| {
                        d.child(div().text_xs().text_color(rgb(DANGER)).child(err))
                    }),
            )
            .child(
                div()
                    .id(ElementId::Name(format!("field-{idx}").into()))
                    .h(px(36.0))
                    .px_3()
                    .flex()
                    .items_center()
                    .rounded(px(RADIUS))
                    .border_1()
                    .border_color(border)
                    .bg(rgb(FIELD))
                    .text_color(rgb(TEXT))
                    .text_base()
                    .focusable()
                    .track_focus(&handle)
                    .on_click(cx.listener(move |this, _e, window, _cx| {
                        let h = this.fields[idx].handle.clone();
                        window.focus(&h);
                    }))
                    .on_key_down(cx.listener(move |this, e, window, cx| {
                        this.on_field_key(idx, e, window, cx)
                    }))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .overflow_hidden()
                            .when(numeric, |d| {
                                if let Some(f) = &mono {
                                    d.font(f.clone())
                                } else {
                                    d
                                }
                            })
                            .when(empty && !focused, |d| {
                                d.child(div().text_color(rgb(TEXT_FAINT)).child(placeholder))
                            })
                            .when(!empty || focused, |d| {
                                d.child(before.clone())
                                    .when(focused, |inner| {
                                        inner.child(
                                            div()
                                                .w(px(1.5))
                                                .h(px(18.0))
                                                .bg(rgb(ACCENT)),
                                        )
                                    })
                                    .child(after.clone())
                            }),
                    ),
            )
    }

    fn list_row(
        &self,
        id: &'static str,
        idx: usize,
        selected: bool,
        title: SharedString,
        note: SharedString,
        on_click: impl Fn(&mut Calculator, &mut Context<Calculator>) + 'static,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut row = div()
            .id(ElementId::Name(format!("{id}-{idx}").into()))
            .flex()
            .flex_col()
            .gap_0p5()
            .px_3()
            .py_2()
            .rounded(px(RADIUS_SM))
            .hover(pointer_hover(HOVER))
            .active(|s| s.bg(rgb(PRESSED)))
            .on_click(cx.listener(move |this, _e, _w, cx| on_click(this, cx)));
        if selected {
            row = row.bg(rgba(ACCENT_SOFT)).border_1().border_color(rgba(ACCENT_BORDER));
        }
        let title_color = if selected { ACCENT_TEXT } else { TEXT };
        row.child(
            div()
                .text_sm()
                .truncate()
                .text_color(rgb(title_color))
                .child(title),
        )
        .child(
            div()
                .text_xs()
                .truncate()
                .text_color(rgb(TEXT_FAINT))
                .child(note),
        )
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut preset_btns = Vec::new();
        for (i, p) in self.presets.iter().enumerate() {
            preset_btns.push(self.list_row(
                "preset",
                i,
                self.active_preset == Some(i),
                p.name.into(),
                p.note.into(),
                move |this, cx| this.load_preset(i, cx),
                cx,
            ));
        }

        let mut history_rows = Vec::new();
        for (i, h) in self.history.iter().take(8).enumerate() {
            history_rows.push(self.list_row(
                "hist",
                i,
                false,
                h.input.name.clone().into(),
                format!(
                    "КРАС {} · БЦ {} · {}",
                    fmt1(h.kras),
                    fmt1(h.bc),
                    h.limiting.name_ru()
                )
                .into(),
                move |this, cx| this.restore_history(i, cx),
                cx,
            ));
        }

        div()
            .id(ElementId::Name("sidebar-scroll".into()))
            .w(px(280.0))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .bg(rgb(DOCK))
            .border_r_1()
            .border_color(rgb(CARD_BORDER))
            .overflow_y_scroll()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .text_2xl()
                            .font_weight(FontWeight::BOLD)
                            .child(div().text_color(rgb(ACCENT_TEXT)).child("КРАС"))
                            .child(div().text_color(rgb(TEXT)).child("· БЦ")),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_FAINT))
                            .child("Работа 16 · аминокислотный скор и биологическая ценность белка сырья"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(section_title("Пресеты"))
                    .children(preset_btns),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(section_title("История расчётов"))
                    .when(history_rows.is_empty(), |d| {
                        d.child(
                            div()
                                .text_xs()
                                .text_color(rgb(TEXT_FAINT))
                                .px_3()
                                .child("последние расчёты появятся здесь"),
                        )
                    })
                    .children(history_rows),
            )
    }

    fn results(&self) -> Div {
        let mut col = div().flex_1().min_w_0().flex().flex_col().gap_3();

        col = col.when_some(self.banner.clone(), |d, b| {
            d.child(
                div()
                    .px_4()
                    .py_2p5()
                    .rounded(px(RADIUS))
                    .bg(rgba(DANGER_SOFT))
                    .text_color(rgb(DANGER))
                    .text_sm()
                    .child(b),
            )
        });

        let Some(r) = self.result.clone() else {
            return col.child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_lg()
                                    .text_color(rgb(TEXT_DIM))
                                    .child("Заполните исходные данные — результат появится здесь"),
                            )
                            .child(
                                self.numeric(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(TEXT_FAINT))
                                        .child("AC = A_ki / A_кс · 100     КРАС = Σ(AC_i − AC_min) / 8     БЦ = 100 − КРАС"),
                                ),
                            ),
                    ),
            );
        };

        col = col.child(
            div()
                .flex()
                .gap_3()
                .child(self.stat_card("КРАС", fmt1(r.kras).into(), "%", "средний избыток скоров"))
                .child(self.stat_card("БЦ", fmt1(r.bc).into(), "%", "биологическая ценность")),
        );

        col = col.child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .px_4()
                .py_3()
                .rounded(px(RADIUS))
                .bg(rgba(WARNING_SOFT))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(WARNING))
                        .child("ЛИМИТИРУЮЩАЯ"),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(TEXT))
                        .child(format!("{} — AC {} %", r.limiting.name_ru(), fmt1(r.ac_min))),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .justify_end()
                        .text_sm()
                        .truncate()
                        .text_color(rgb(TEXT_DIM))
                        .child(r.verdict()),
                ),
        );

        col = col.child(self.render_table(&r));
        col
    }

    fn stat_card(&self, label: &'static str, value: SharedString, unit: &'static str, hint: &'static str) -> Div {
        div()
            .flex_1()
            .flex()
            .flex_col()
            .gap_1p5()
            .p_5()
            .rounded(px(RADIUS_LG))
            .border_1()
            .border_color(rgb(CARD_BORDER))
            .bg(rgb(CARD))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(TEXT_DIM))
                            .child(label),
                    )
                    .child(div().text_xs().text_color(rgb(TEXT_FAINT)).child(unit)),
            )
            .child(
                div()
                    .flex()
                    .items_end()
                    .gap_2()
                    .child(
                        self.numeric(
                            div()
                                .text_size(px(38.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(ACCENT_TEXT))
                                .child(value),
                        ),
                    )
                    .child(div().pb_1().text_xs().text_color(rgb(TEXT_FAINT)).child(hint)),
            )
    }

    fn render_table(&self, r: &CalcResult) -> Div {
        let mut rows = Vec::new();
        for e in r.entries.iter() {
            let (label, value) = if e.limiting {
                (rgb(WARNING), rgb(WARNING))
            } else {
                (rgb(TEXT), rgb(TEXT))
            };
            let bar_w = ((e.ac / 200.0).clamp(0.0, 1.0) * 110.0) as f32;
            let fill = if e.ac < 100.0 { rgb(WARNING) } else { rgb(ACCENT) };
            let row = div()
                .flex()
                .items_center()
                .gap_3()
                .px_2()
                .py_1p5()
                .rounded(px(RADIUS_SM))
                .when(e.limiting, |d| d.bg(rgba(WARNING_SOFT)))
                .child(
                    div()
                        .w(px(170.0))
                        .flex_shrink_0()
                        .text_sm()
                        .truncate()
                        .text_color(label)
                        .child(format!("{}{}", e.acid.name_ru(), if e.limiting { " *" } else { "" })),
                )
                .child(
                    self.numeric(
                        div()
                            .w(px(90.0))
                            .flex_shrink_0()
                            .text_sm()
                            .text_color(rgb(TEXT_FAINT))
                            .child(format!("{:.0}", e.a_ni)),
                    ),
                )
                .child(
                    self.numeric(
                        div()
                            .w(px(64.0))
                            .flex_shrink_0()
                            .text_sm()
                            .text_color(rgb(TEXT_DIM))
                            .child(fmt1(e.a_ki)),
                    ),
                )
                .child(
                    self.numeric(
                        div()
                            .w(px(64.0))
                            .flex_shrink_0()
                            .text_sm()
                            .font_weight(if e.limiting {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(value)
                            .child(fmt1(e.ac)),
                    ),
                )
                .child(
                    div()
                        .w(px(110.0))
                        .h(px(6.0))
                        .flex_shrink_0()
                        .rounded(px(3.0))
                        .bg(rgb(SEPARATOR))
                        .child(div().w(px(bar_w)).h_full().rounded(px(3.0)).bg(fill)),
                );
            rows.push(row);
        }

        div()
            .flex()
            .flex_col()
            .gap_1()
            .p_5()
            .rounded(px(RADIUS_LG))
            .border_1()
            .border_color(rgb(CARD_BORDER))
            .bg(rgb(CARD))
            .child(
                div()
                    .flex()
                    .gap_3()
                    .px_2()
                    .pb_1p5()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(TEXT_FAINT))
                    .child(div().w(px(170.0)).child("АМИНОКИСЛОТА"))
                    .child(div().w(px(90.0)).child("A_NI, МГ/100 Г"))
                    .child(div().w(px(64.0)).child("A_KI"))
                    .child(div().w(px(64.0)).child("AC, %"))
                    .child(div().w(px(110.0)).child("ШКАЛА 0–200 %")),
            )
            .children(rows)
            .child(
                div()
                    .pt_1p5()
                    .text_xs()
                    .text_color(rgb(TEXT_FAINT))
                    .child("* лимитирующая аминокислота — минимальный скор; подсвечена янтарным"),
            )
    }

    fn main_view(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let name_and_protein = div()
            .flex()
            .flex_col()
            .gap_3()
            .child(self.render_field(0, window, cx))
            .child(self.render_field(1, window, cx));

        let amounts = div().grid().grid_cols(2).gap_3().children(
            (2..self.fields.len()).map(|i| self.render_field(i, window, cx)),
        );

        div()
            .id(ElementId::Name("main-scroll".into()))
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_4()
            .p_5()
            .overflow_y_scroll()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_xl()
                                    .font_weight(FontWeight::BOLD)
                                    .child("Расчёт КРАС и БЦ"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(TEXT_FAINT))
                                    .child("Методика ФАО/ВОЗ · таблица идеального белка · n = 8 незаменимых аминокислот"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(ghost_btn("Сбросить", cx, |this, cx| this.reset(cx)))
                            .child(primary_btn("Рассчитать", cx, |this, cx| {
                                this.recalc();
                                cx.notify();
                            }))
                            .child(ghost_btn("Копировать", cx, |this, cx| {
                                this.copy_report(cx)
                            }))
                            .child(outline_btn("Сохранить .txt", cx, |this, cx| {
                                this.save_report(cx)
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_4()
                    .items_start()
                    .child(
                        div()
                            .w(px(420.0))
                            .flex_shrink_0()
                            .flex()
                            .flex_col()
                            .gap_4()
                            .p_5()
                            .rounded(px(RADIUS_LG))
                            .border_1()
                            .border_color(rgb(CARD_BORDER))
                            .bg(rgb(CARD))
                            .child(section_title("Исходные данные"))
                            .child(name_and_protein)
                            .child(amounts),
                    )
                    .child(self.results()),
            )
    }

    fn footer(&self) -> impl IntoElement {
        div()
            .h(px(36.0))
            .flex_shrink_0()
            .px_5()
            .flex()
            .items_center()
            .justify_between()
            .bg(rgb(CHROME))
            .border_t_1()
            .border_color(rgb(CARD_BORDER))
            .text_xs()
            .text_color(rgb(TEXT_FAINT))
            .child(
                "Enter — пересчёт и следующий ввод · Tab — переходы · Ctrl+S — сохранить отчёт · Ctrl+V — вставить",
            )
            .when_some(self.status.clone(), |d, s| {
                d.child(div().text_color(rgb(ACCENT_TEXT)).child(s))
            })
    }
}

// ── мелкие элементы оформления ─────────────────────────────────────────────

/// Курсор-указатель для кликабельных элементов (в gpui задаётся полем стиля).
fn pointer_hover(bg: u32) -> impl FnOnce(gpui::StyleRefinement) -> gpui::StyleRefinement {
    move |mut s| {
        s.mouse_cursor = Some(gpui::CursorStyle::PointingHand);
        s.bg(rgb(bg))
    }
}

fn section_title(label: &'static str) -> impl IntoElement {
    div()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(TEXT_FAINT))
        .child(label)
}

fn primary_btn(label: &'static str, cx: &mut Context<Calculator>, f: impl Fn(&mut Calculator, &mut Context<Calculator>) + 'static) -> impl IntoElement {
    div()
        .id(ElementId::Name(format!("btn-{label}").into()))
        .px_4()
        .py_2()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(RADIUS))
        .bg(rgb(PRIMARY_BG))
        .text_color(rgb(PRIMARY_TEXT))
        .text_sm()
        .font_weight(FontWeight::SEMIBOLD)
        .hover(pointer_hover(PRIMARY_HOVER))
        .active(|s| s.bg(rgb(PRIMARY_PRESSED)))
        .on_click(cx.listener(move |this, _e, _w, cx| f(this, cx)))
        .child(label)
}

fn outline_btn(label: &'static str, cx: &mut Context<Calculator>, f: impl Fn(&mut Calculator, &mut Context<Calculator>) + 'static) -> impl IntoElement {
    div()
        .id(ElementId::Name(format!("btn-{label}").into()))
        .px_4()
        .py_2()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(RADIUS))
        .border_1()
        .border_color(rgba(ACCENT_BORDER))
        .text_color(rgb(ACCENT_TEXT))
        .text_sm()
        .font_weight(FontWeight::SEMIBOLD)
        .hover(|mut s| {
            s.mouse_cursor = Some(gpui::CursorStyle::PointingHand);
            s.bg(rgba(ACCENT_SOFT))
        })
        .on_click(cx.listener(move |this, _e, _w, cx| f(this, cx)))
        .child(label)
}

fn ghost_btn(label: &'static str, cx: &mut Context<Calculator>, f: impl Fn(&mut Calculator, &mut Context<Calculator>) + 'static) -> impl IntoElement {
    div()
        .id(ElementId::Name(format!("btn-{label}").into()))
        .px_4()
        .py_2()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(RADIUS))
        .text_color(rgb(TEXT_DIM))
        .text_sm()
        .hover(|mut s| {
            s.mouse_cursor = Some(gpui::CursorStyle::PointingHand);
            s.bg(rgb(HOVER)).text_color(rgb(TEXT))
        })
        .active(|s| s.bg(rgb(PRESSED)))
        .on_click(cx.listener(move |this, _e, _w, cx| f(this, cx)))
        .child(label)
}

/// Сообщение для пустого/некорректного числового поля.
fn placeholder_error(raw: &str) -> &'static str {
    if raw.trim().is_empty() {
        "—"
    } else {
        "не число"
    }
}

fn input_error(raw: &str, if_nonpositive: &'static str) -> &'static str {
    if raw.trim().is_empty() {
        "введите значение"
    } else if parse_num(raw).is_none() {
        "не число"
    } else {
        if_nonpositive
    }
}

impl Render for Calculator {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(CANVAS))
            .text_color(rgb(TEXT))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(self.sidebar(cx))
                    .child(self.main_view(window, cx)),
            )
            .child(self.footer())
    }
}
