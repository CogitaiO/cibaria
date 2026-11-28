//! «BreadCalc» — расчёт выхода хлебобулочных изделий по формулам методички.
//! Второй режим приложения: рецептура, параметры, группы и пошаговый отчёт.

use std::collections::HashMap;
use std::time::Duration;

use bread_core::{
    aggregates, default_model, format_number, plain_report, printable_html, presets, CalcResult, Document,
    Ingredient, Inputs, Model, Param, Preset,
};
use gpui::{
    div, font, prelude::*, px, rgb, rgba, App, ClipboardItem, Context, Div, ElementId, Font,
    FontWeight, FocusHandle, KeyDownEvent, SharedString, Window,
};

use crate::tokens::{
    parse_num, timestamp, ACCENT, ACCENT_BORDER, ACCENT_SOFT, ACCENT_TEXT, CANVAS, CARD,
    CARD_BORDER, CHROME, DANGER, DANGER_SOFT, DOCK, FIELD, FIELD_BORDER, HOVER, PRIMARY_BG,
    PRIMARY_HOVER, PRIMARY_PRESSED, PRIMARY_TEXT, PRESSED, RADIUS, RADIUS_LG, RADIUS_SM,
    SEPARATOR, TEXT, TEXT_DIM, TEXT_FAINT, WARNING,
};

// ── редактируемая ячейка ───────────────────────────────────────────────────

struct Cell {
    value: String,
    caret: usize,
    handle: FocusHandle,
}

impl Cell {
    fn new(cx: &mut App) -> Self {
        Self { value: String::new(), caret: 0, handle: cx.focus_handle() }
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

    fn insert(&mut self, ch: char) {
        let pos = self.byte_pos(self.caret);
        self.value.insert(pos, ch);
        self.caret += 1;
    }

    fn insert_str(&mut self, s: &str) {
        for ch in s.chars() {
            if !ch.is_control() && ch != '\n' && ch != '\r' {
                self.insert(ch);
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

struct Row {
    name: Cell,
    mass: Cell,
    moisture: Cell,
}

impl Row {
    fn from_ingredient(ing: &Ingredient, cx: &mut App) -> Self {
        let mut name = Cell::new(cx);
        name.set_value(ing.name.clone());
        let mut mass = Cell::new(cx);
        mass.set_value(format_number(ing.mass));
        let mut moisture = Cell::new(cx);
        moisture.set_value(format_number(ing.moisture));
        Self { name, mass, moisture }
    }

    fn empty(cx: &mut App) -> Self {
        Self { name: Cell::new(cx), mass: Cell::new(cx), moisture: Cell::new(cx) }
    }
}

struct ParamCell {
    param: Param,
    cell: Cell,
}

pub struct BreadView {
    presets: Vec<Preset>,
    model: Model,
    preset_idx: Option<usize>,
    name: Cell,
    rows: Vec<Row>,
    params: Vec<ParamCell>,
    groups: Vec<(String, bool)>,
    result: Option<CalcResult>,
    report: Option<String>,
    banner: Option<SharedString>,
    status: Option<SharedString>,
    /// (строка, поле) с ошибкой ввода: 0 — имя, 1 — масса, 2 — влажность.
    row_errors: Vec<(usize, u8)>,
    param_errors: Vec<usize>,
    mono: Option<Font>,
}

impl BreadView {
    pub fn new(cx: &mut App) -> Self {
        let model = default_model();
        let params = model
            .params
            .iter()
            .map(|p| ParamCell { param: p.clone(), cell: Cell::new(cx) })
            .collect();
        let groups = model.groups().into_iter().map(|g| (g, false)).collect();
        let mut this = Self {
            presets: presets(),
            model,
            preset_idx: None,
            name: Cell::new(cx),
            rows: Vec::new(),
            params,
            groups,
            result: None,
            report: None,
            banner: None,
            status: None,
            row_errors: Vec::new(),
            param_errors: Vec::new(),
            mono: crate::tokens::mono_font(cx).map(font),
        };
        this.load_preset(0, cx);
        this
    }

    // ── данные ────────────────────────────────────────────────────────────

    fn load_preset(&mut self, idx: usize, cx: &mut App) {
        let preset = self.presets[idx].clone();
        self.preset_idx = Some(idx);
        self.name.set_value(preset.name.to_string());
        self.rows = preset
            .recipe
            .iter()
            .map(|ing| Row::from_ingredient(ing, cx))
            .collect();
        for pc in &mut self.params {
            let v = preset
                .overrides
                .get(&pc.param.id)
                .copied()
                .unwrap_or(pc.param.value);
            pc.cell.set_value(format_number(v));
        }
        self.groups = self
            .model
            .groups()
            .into_iter()
            .map(|g| {
                let on = preset.groups.get(&g).copied().unwrap_or(false);
                (g, on)
            })
            .collect();
        self.recalc();
    }

    fn read_state(&mut self) -> Option<(Vec<Ingredient>, Inputs)> {
        self.row_errors.clear();
        self.param_errors.clear();

        let mut items = Vec::with_capacity(self.rows.len());
        for (i, row) in self.rows.iter().enumerate() {
            let name = row.name.value.trim().to_string();
            if name.is_empty() {
                self.row_errors.push((i, 0));
            }
            let Some(mass) = parse_num(&row.mass.value) else {
                self.row_errors.push((i, 1));
                continue;
            };
            if mass < 0.0 {
                self.row_errors.push((i, 1));
            }
            let Some(moisture) = parse_num(&row.moisture.value) else {
                self.row_errors.push((i, 2));
                continue;
            };
            if !(0.0..=100.0).contains(&moisture) {
                self.row_errors.push((i, 2));
            }
            items.push(Ingredient { name, mass, moisture });
        }

        let mut params = HashMap::new();
        for (i, pc) in self.params.iter().enumerate() {
            match parse_num(&pc.cell.value) {
                Some(v) => {
                    params.insert(pc.param.id.clone(), v);
                }
                None => self.param_errors.push(i),
            }
        }

        if !self.row_errors.is_empty() || !self.param_errors.is_empty() {
            return None;
        }
        let (mc, sum_mw) = aggregates(&items);
        let groups = self.groups.iter().cloned().collect();
        Some((
            items,
            Inputs { mc, sum_mw, cnt: self.rows.len(), params, groups },
        ))
    }

    fn recalc(&mut self) {
        self.banner = None;
        if self.rows.is_empty() {
            self.result = None;
            self.report = None;
            self.banner = Some("Рецептура пуста — добавьте хотя бы один вид сырья".into());
            return;
        }
        let Some((items, inputs)) = self.read_state() else {
            self.result = None;
            self.report = None;
            self.banner = Some("Проверьте подсвеченные поля".into());
            return;
        };
        if inputs.mc <= 0.0 {
            self.result = None;
            self.report = None;
            self.banner = Some("Суммарная масса сырья должна быть больше нуля".into());
            return;
        }
        match self.model.calculate(&inputs) {
            Ok(res) => {
                let name = self.name.value.trim().to_string();
                self.report = Some(plain_report(&name, &items, &self.model, &inputs, &res));
                self.result = Some(res);
            }
            Err(e) => {
                self.result = None;
                self.report = None;
                self.banner = Some(e.into());
            }
        }
    }

    // ── действия ──────────────────────────────────────────────────────────

    fn add_row(&mut self, cx: &mut Context<Self>) {
        self.rows.push(Row::empty(cx));
        self.preset_idx = None;
        self.recalc();
        cx.notify();
    }

    fn remove_row(&mut self, idx: usize, cx: &mut Context<Self>) {
        if idx < self.rows.len() {
            self.rows.remove(idx);
            self.preset_idx = None;
            self.recalc();
            cx.notify();
        }
    }

    fn toggle_group(&mut self, idx: usize, cx: &mut Context<Self>) {
        if let Some(g) = self.groups.get_mut(idx) {
            g.1 = !g.1;
        }
        self.recalc();
        cx.notify();
    }

    fn copy_report(&mut self, cx: &mut Context<Self>) {
        let Some(report) = self.report.clone() else {
            self.banner = Some("Сначала выполните расчёт".into());
            cx.notify();
            return;
        };
        cx.write_to_clipboard(ClipboardItem::new_string(report));
        self.flash("Отчёт скопирован в буфер обмена".into(), cx);
    }

    fn save_report(&mut self, cx: &mut Context<Self>) {
        let Some(report) = self.report.clone() else {
            self.banner = Some("Сначала выполните расчёт".into());
            cx.notify();
            return;
        };
        let fname = format!("raschet_{}.txt", timestamp());
        let home = std::env::var_os("HOME")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from("."));
        let rx = cx.prompt_for_new_path(&home, Some(&fname));
        cx.spawn(async move |this, cx| {
            let path = rx.await.ok().and_then(|r| r.ok()).flatten();
            let Some(path) = path else {
                let _ = this.update(cx, |v, cx| {
                    v.status = Some("Сохранение отменено".into());
                    cx.notify();
                });
                return;
            };
            let res = std::fs::write(&path, &report);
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

    fn save_report_html(&mut self, cx: &mut Context<Self>) {
        let Some(report) = self.report.clone() else {
            self.banner = Some("Сначала выполните расчёт".into());
            cx.notify();
            return;
        };
        let html = printable_html(&report);
        let fname = format!("raschet_{}.html", timestamp());
        let home = std::env::var_os("HOME")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from("."));
        let rx = cx.prompt_for_new_path(&home, Some(&fname));
        cx.spawn(async move |this, cx| {
            let path = rx.await.ok().and_then(|r| r.ok()).flatten();
            let Some(path) = path else { return };
            let res = std::fs::write(&path, &html);
            let _ = this.update(cx, move |v, cx| {
                v.status = Some(match res {
                    Ok(_) => format!("HTML сохранён: {}", path.display()).into(),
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
            cx.background_executor().timer(Duration::from_secs(5)).await;
            let _ = this.update(cx, |v, cx| {
                v.status = None;
                cx.notify();
            });
        })
        .detach();
    }

    fn doc_save(&mut self, cx: &mut Context<Self>) {
        // Сохранение рецептуры в JSON (формат совместим с Go-версией).
        let Some((items, inputs)) = self.read_state() else {
            self.banner = Some("Исправьте поля перед сохранением".into());
            cx.notify();
            return;
        };
        let doc = Document {
            version: bread_core::recipe::DOCUMENT_VERSION,
            name: self.name.value.trim().to_string(),
            ingredients: items,
            parameters: inputs.params,
            groups: inputs.groups,
        };
        let fname = format!("recipe_{}.json", timestamp());
        let home = std::env::var_os("HOME")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from("."));
        let rx = cx.prompt_for_new_path(&home, Some(&fname));
        cx.spawn(async move |this, cx| {
            let path = rx.await.ok().and_then(|r| r.ok()).flatten();
            let Some(path) = path else { return };
            let mut buf = Vec::new();
            let res = doc
                .write(&mut buf)
                .and_then(|_| std::fs::write(&path, buf).map_err(|e| e.to_string()));
            let _ = this.update(cx, move |v, cx| {
                v.status = Some(match res {
                    Ok(_) => format!("Рецептура сохранена: {}", path.display()).into(),
                    Err(e) => format!("Не удалось сохранить: {e}").into(),
                });
                cx.notify();
            });
        })
        .detach();
    }

    // ── клавиатура ────────────────────────────────────────────────────────

    fn cell_key(
        &mut self,
        target: CellTarget,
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
                        let cell = self.cell_mut(target);
                        let before = cell.value.clone();
                        cell.insert_str(&text);
                        if cell.value != before {
                            self.preset_idx = None;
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

        let changed = match key {
            "backspace" => {
                self.cell_mut(target).backspace();
                true
            }
            "delete" => {
                self.cell_mut(target).delete();
                true
            }
            "left" => {
                let c = self.cell_mut(target);
                c.caret = c.caret.saturating_sub(1);
                false
            }
            "right" => {
                let c = self.cell_mut(target);
                let len = c.len_chars();
                if c.caret < len {
                    c.caret += 1;
                }
                false
            }
            "home" => {
                self.cell_mut(target).caret = 0;
                false
            }
            "end" => {
                let c = self.cell_mut(target);
                c.caret = c.len_chars();
                false
            }
            "return" | "enter" => {
                self.recalc();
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
                self.cell_mut(target).insert(ch);
                true
            }
        };
        if changed {
            self.preset_idx = None;
            self.recalc();
        }
        cx.notify();
    }

    fn cell_mut(&mut self, target: CellTarget) -> &mut Cell {
        match target {
            CellTarget::Name => &mut self.name,
            CellTarget::RowName(i) => &mut self.rows[i].name,
            CellTarget::RowMass(i) => &mut self.rows[i].mass,
            CellTarget::RowMoisture(i) => &mut self.rows[i].moisture,
            CellTarget::Param(i) => &mut self.params[i].cell,
        }
    }

    fn cell_ref(&self, target: CellTarget) -> &Cell {
        match target {
            CellTarget::Name => &self.name,
            CellTarget::RowName(i) => &self.rows[i].name,
            CellTarget::RowMass(i) => &self.rows[i].mass,
            CellTarget::RowMoisture(i) => &self.rows[i].moisture,
            CellTarget::Param(i) => &self.params[i].cell,
        }
    }

    fn input_box(
        &self,
        id: ElementId,
        target: CellTarget,
        placeholder: &'static str,
        numeric: bool,
        error: bool,
        width: Option<f32>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let cell = self.cell_ref(target);
        let focused = cell.handle.is_focused(window);
        let border = if error {
            rgb(DANGER)
        } else if focused {
            rgba(ACCENT_BORDER)
        } else {
            rgb(FIELD_BORDER)
        };
        let chars: Vec<char> = cell.value.chars().collect();
        let caret = cell.caret.min(chars.len());
        let before: String = chars[..caret].iter().collect();
        let after: String = chars[caret..].iter().collect();
        let empty = chars.is_empty();
        let handle = cell.handle.clone();
        let mono = self.mono.clone();

        let mut box_ = div()
            .id(id)
            .h(px(32.0))
            .px_2()
            .flex()
            .items_center()
            .rounded(px(RADIUS_SM))
            .border_1()
            .border_color(border)
            .bg(rgb(FIELD))
            .text_color(rgb(TEXT))
            .text_sm()
            .focusable()
            .track_focus(&handle)
            .on_click(cx.listener(move |this, _e, window, _cx| {
                let h = this.cell_ref(target).handle.clone();
                window.focus(&h);
            }))
            .on_key_down(cx.listener(move |this, e, window, cx| {
                this.cell_key(target, e, window, cx)
            }));
        if let Some(w) = width {
            box_ = box_.w(px(w));
        } else {
            box_ = box_.w_full();
        }
        box_.child(
            div()
                .flex()
                .items_center()
                .overflow_hidden()
                .when(numeric && mono.is_some(), |d| d.font(mono.clone().unwrap()))
                .when(empty && !focused, |d| {
                    d.child(div().text_color(rgb(TEXT_FAINT)).child(placeholder))
                })
                .when(!empty || focused, |d| {
                    d.child(before.clone())
                        .when(focused, |inner| {
                            inner.child(div().w(px(1.5)).h(px(16.0)).bg(rgb(ACCENT)))
                        })
                        .child(after.clone())
                }),
        )
    }
}

#[derive(Clone, Copy)]
enum CellTarget {
    Name,
    RowName(usize),
    RowMass(usize),
    RowMoisture(usize),
    Param(usize),
}

// ── отрисовка ──────────────────────────────────────────────────────────────

impl BreadView {
    fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut buttons = Vec::new();
        for (i, p) in self.presets.iter().enumerate() {
            let selected = self.preset_idx == Some(i);
            let mut row = div()
                .id(ElementId::Name(format!("bread-preset-{i}").into()))
                .flex()
                .flex_col()
                .gap_0p5()
                .px_3()
                .py_2()
                .rounded(px(RADIUS_SM))
                .hover(|mut s| {
                    s.mouse_cursor = Some(gpui::CursorStyle::PointingHand);
                    s.bg(rgb(HOVER))
                })
                .active(|s| s.bg(rgb(PRESSED)))
                .on_click(cx.listener(move |this, _e, _w, cx| { this.load_preset(i, cx); cx.notify(); }));
            if selected {
                row = row.bg(rgba(ACCENT_SOFT)).border_1().border_color(rgba(ACCENT_BORDER));
            }
            buttons.push(
                row.child(
                    div()
                        .text_sm()
                        .truncate()
                        .text_color(rgb(if selected { ACCENT_TEXT } else { TEXT }))
                        .child(p.name),
                )
                .child(div().text_xs().truncate().text_color(rgb(TEXT_FAINT)).child(p.desc)),
            );
        }

        let mut finals = Vec::new();
        if let Some(res) = &self.result {
            for (id, _) in [("Bres", "выход изделия"), ("SuhYield", "выход сухариков")] {
                if let Some(v) = res.value(id) {
                    finals.push(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .px_3()
                            .py_2()
                            .rounded(px(RADIUS_SM))
                            .bg(rgb(CARD))
                            .child(div().text_xs().text_color(rgb(TEXT_FAINT)).child(id))
                            .child(
                                self.numeric(div().text_sm().text_color(rgb(ACCENT_TEXT)).child(
                                    format!("{} кг", fmt2(v)),
                                )),
                            ),
                    );
                }
            }
        }

        div()
            .id(ElementId::Name("bread-sidebar".into()))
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
                            .text_2xl()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(ACCENT_TEXT))
                            .child("BreadCalc"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_FAINT))
                            .child("выход изделия по формулам (4)–(15) методички"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(section_title("Пресеты"))
                    .children(buttons),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(section_title("Итоги"))
                    .when(finals.is_empty(), |d| {
                        d.child(
                            div()
                                .px_3()
                                .text_xs()
                                .text_color(rgb(TEXT_FAINT))
                                .child("рассчитайте рецептуру"),
                        )
                    })
                    .children(finals),
            )
    }

    fn numeric(&self, d: Div) -> Div {
        match &self.mono {
            Some(f) => d.font(f.clone()),
            None => d,
        }
    }

    fn recipe_card(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut rows = Vec::new();
        for (i, row) in self.rows.iter().enumerate() {
            let row_ok = |field: u8| !self.row_errors.contains(&(i, field));
            let mut delete = div()
                .id(ElementId::Name(format!("bread-del-{i}").into()))
                .w(px(28.0))
                .h(px(32.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(RADIUS_SM))
                .text_color(rgb(TEXT_FAINT))
                .hover(|mut s| {
                    s.mouse_cursor = Some(gpui::CursorStyle::PointingHand);
                    s.bg(rgb(DANGER_SOFT)).text_color(rgb(DANGER))
                })
                .on_click(cx.listener(move |this, _e, _w, cx| this.remove_row(i, cx)))
                .child("×");
            let _ = &row;
            rows.push(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .py_0p5()
                    .child(
                        self.numeric(
                            div()
                                .w(px(22.0))
                                .flex_shrink_0()
                                .text_xs()
                                .text_color(rgb(TEXT_FAINT))
                                .child(format!("{}", i + 1)),
                        ),
                    )
                    .child(self.input_box(
                        ElementId::Name(format!("bread-name-{i}").into()),
                        CellTarget::RowName(i),
                        "наименование",
                        false,
                        !row_ok(0),
                        None,
                        window,
                        cx,
                    ))
                    .child(self.input_box(
                        ElementId::Name(format!("bread-mass-{i}").into()),
                        CellTarget::RowMass(i),
                        "0,00",
                        true,
                        !row_ok(1),
                        Some(96.0),
                        window,
                        cx,
                    ))
                    .child(self.input_box(
                        ElementId::Name(format!("bread-moist-{i}").into()),
                        CellTarget::RowMoisture(i),
                        "0,0",
                        true,
                        !row_ok(2),
                        Some(84.0),
                        window,
                        cx,
                    ))
                    .child(delete),
            );
        }

        let totals = aggregates(
            &self
                .rows
                .iter()
                .map(|r| Ingredient {
                    name: r.name.value.clone(),
                    mass: parse_num(&r.mass.value).unwrap_or(0.0),
                    moisture: parse_num(&r.moisture.value).unwrap_or(0.0),
                })
                .collect::<Vec<_>>(),
        );

        let mut add = div()
            .id(ElementId::Name("bread-add-row".into()))
            .flex()
            .items_center()
            .justify_center()
            .gap_2()
            .py_2()
            .rounded(px(RADIUS_SM))
            .border_1()
            .border_color(rgba(ACCENT_BORDER))
            .text_color(rgb(ACCENT_TEXT))
            .text_sm()
            .hover(|mut s| {
                s.mouse_cursor = Some(gpui::CursorStyle::PointingHand);
                s.bg(rgba(ACCENT_SOFT))
            })
            .on_click(cx.listener(move |this, _e, _w, cx| this.add_row(cx)))
            .child("+ Добавить сырьё");

        div()
            .flex()
            .flex_col()
            .gap_3()
            .p_5()
            .rounded(px(RADIUS_LG))
            .border_1()
            .border_color(rgb(CARD_BORDER))
            .bg(rgb(CARD))
            .child(section_title("Рецептура"))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .w(px(96.0))
                            .flex_shrink_0()
                            .text_xs()
                            .text_color(rgb(TEXT_FAINT))
                            .child("ИЗДЕЛИЕ"),
                    )
                    .child(self.input_box(
                        ElementId::Name("bread-title".into()),
                        CellTarget::Name,
                        "название изделия",
                        false,
                        false,
                        None,
                        window,
                        cx,
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_xs()
                    .text_color(rgb(TEXT_FAINT))
                    .child(div().w(px(22.0)).child("№"))
                    .child(div().flex_1().child("СЫРЬЁ"))
                    .child(div().w(px(96.0)).child("МАССА, КГ"))
                    .child(div().w(px(84.0)).child("ВЛАЖН., %"))
                    .child(div().w(px(28.0)).child("")),
            )
            .children(rows)
            .child(add)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .text_xs()
                    .text_color(rgb(TEXT_FAINT))
                    .child(format!(
                        "Σ масса m_c = {} кг · Σ(масса·влажность) = {}",
                        format_number(totals.0),
                        format_number(totals.1)
                    )),
            )
    }

    fn params_card(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut cells = Vec::new();
        for (i, pc) in self.params.iter().enumerate() {
            let err = self.param_errors.contains(&i);
            cells.push(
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
                                    .child(pc.param.title.clone()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(TEXT_FAINT))
                                    .child(format!("{} · {}", pc.param.id, pc.param.unit)),
                            ),
                    )
                    .child(self.input_box(
                        ElementId::Name(format!("bread-param-{i}").into()),
                        CellTarget::Param(i),
                        "0",
                        true,
                        err,
                        None,
                        window,
                        cx,
                    )),
            );
        }

        let mut group_chips = Vec::new();
        for (i, (name, on)) in self.groups.iter().enumerate() {
            let mut chip = div()
                .id(ElementId::Name(format!("bread-group-{i}").into()))
                .flex()
                .items_center()
                .gap_2()
                .px_3()
                .py_1p5()
                .rounded(px(RADIUS_SM))
                .border_1()
                .text_sm()
                .hover(|mut s| {
                    s.mouse_cursor = Some(gpui::CursorStyle::PointingHand);
                    s.bg(rgb(HOVER))
                })
                .on_click(cx.listener(move |this, _e, _w, cx| this.toggle_group(i, cx)))
                .child(
                    div()
                        .w(px(12.0))
                        .h(px(12.0))
                        .rounded(px(3.0))
                        .border_1()
                        .border_color(if *on { rgba(ACCENT_BORDER) } else { rgb(FIELD_BORDER) })
                        .when(*on, |d| d.bg(rgb(ACCENT))),
                )
                .child(
                    div()
                        .text_color(rgb(if *on { ACCENT_TEXT } else { TEXT_DIM }))
                        .child(format!("{}{}", if *on { "" } else { "" }, name)),
                );
            if *on {
                chip = chip.bg(rgba(ACCENT_SOFT)).border_color(rgba(ACCENT_BORDER));
            } else {
                chip = chip.border_color(rgb(CARD_BORDER));
            }
            group_chips.push(chip);
        }

        div()
            .flex()
            .flex_col()
            .gap_3()
            .p_5()
            .rounded(px(RADIUS_LG))
            .border_1()
            .border_color(rgb(CARD_BORDER))
            .bg(rgb(CARD))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(section_title("Параметры расчёта"))
                    .when(!group_chips.is_empty(), |d| {
                        d.child(div().flex().items_center().gap_2().children(group_chips))
                    }),
            )
            .child(div().grid().grid_cols(3).gap_3().children(cells))
    }

    fn steps_card(&self) -> impl IntoElement {
        let mut steps = Vec::new();
        if let Some(res) = &self.result {
            for s in &res.steps {
                steps.push(
                    div()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .py_2()
                        .border_b_1()
                        .border_color(rgb(SEPARATOR))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(rgb(TEXT))
                                        .child(format!(
                                            "{}{}",
                                            if s.formula.reference.is_empty() {
                                                String::new()
                                            } else {
                                                format!("{} ", s.formula.reference)
                                            },
                                            s.formula.title
                                        )),
                                )
                                .child(
                                    self.numeric(div().text_sm().text_color(rgb(ACCENT_TEXT)).child(
                                        format!(
                                            "{} {}{}",
                                            format_number(s.value),
                                            s.formula.unit,
                                            if s.formula.is_final { "" } else { "" }
                                        ),
                                    )),
                                ),
                        )
                        .child(
                            self.numeric(
                                div()
                                    .text_xs()
                                    .text_color(rgb(TEXT_FAINT))
                                    .child(format!("{} = {}", s.formula.id, s.expanded)),
                            ),
                        ),
                );
            }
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
            .child(section_title("Пошаговый расчёт"))
            .when(steps.is_empty(), |d| {
                d.child(
                    div()
                        .py_3()
                        .text_sm()
                        .text_color(rgb(TEXT_FAINT))
                        .child("Заполните рецептуру — шаги расчёта появятся здесь"),
                )
            })
            .children(steps)
    }

    fn results(&self) -> impl IntoElement {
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

        let Some(res) = &self.result else {
            return col.child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .text_lg()
                            .text_color(rgb(TEXT_DIM))
                            .child("Выберите пресет или введите рецептуру"),
                    ),
            );
        };

        let mut cards = Vec::new();
        for (id, title, hint) in [
            ("Bres", "ВЫХОД ИЗДЕЛИЯ", "Bres — итоговый выход хлеба"),
            ("SuhYield", "ВЫХОД СУХАРИКОВ", "Bres после потерь на сухарики"),
        ] {
            if let Some(v) = res.value(id) {
                cards.push(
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
                                        .text_color(rgb(if id == "Bres" { ACCENT_TEXT } else { WARNING }))
                                        .child(title),
                                )
                                .child(div().text_xs().text_color(rgb(TEXT_FAINT)).child("кг")),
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
                                            .text_color(rgb(if id == "Bres" { ACCENT_TEXT } else { WARNING }))
                                            .child(fmt2(v)),
                                    ),
                                )
                                .child(div().pb_1().text_xs().text_color(rgb(TEXT_FAINT)).child(hint)),
                        ),
                );
            }
        }
        if !cards.is_empty() {
            col = col.child(div().flex().gap_3().children(cards));
        }
        if let Some(losses) = res.value("Losses") {
            col = col.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_4()
                    .py_2p5()
                    .rounded(px(RADIUS))
                    .bg(rgb(CARD))
                    .border_1()
                    .border_color(rgb(CARD_BORDER))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(TEXT_FAINT))
                            .child("СУММА ТЕХНОЛОГИЧЕСКИХ ПОТЕРЬ"),
                    )
                    .child(
                        self.numeric(
                            div()
                                .text_sm()
                                .text_color(rgb(TEXT))
                                .child(format!("{} кг", fmt2(losses))),
                        ),
                    ),
            );
        }
        col.child(self.steps_card())
    }
}

impl Render for BreadView {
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
                    .child(
                        div()
                            .id(ElementId::Name("bread-main".into()))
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
                                                    .child("Расчёт выхода изделия"),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(rgb(TEXT_FAINT))
                                                    .child("BreadCalc · методичка (4)–(15) · группы формул и свои параметры"),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .gap_2()
                                            .child(ghost_btn("Рецептура .json", cx, |this, cx| this.doc_save(cx)))
                                            .child(ghost_btn("Сбросить", cx, |this, cx| {
                                                let idx = this.preset_idx.unwrap_or(0);
                                                this.load_preset(idx, cx);
                                                cx.notify();
                                            }))
                                            .child(primary_btn("Рассчитать", cx, |this, cx| {
                                                this.recalc();
                                                cx.notify();
                                            }))
                                            .child(ghost_btn("Копировать", cx, |this, cx| this.copy_report(cx)))
                                            .child(outline_btn("Сохранить .txt", cx, |this, cx| {
                                                this.save_report(cx)
                                            }))
                                            .child(ghost_btn("Для печати…", cx, |this, cx| {
                                                this.save_report_html(cx)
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
                                            .w(px(520.0))
                                            .flex_shrink_0()
                                            .flex()
                                            .flex_col()
                                            .gap_4()
                                            .child(self.recipe_card(window, cx))
                                            .child(self.params_card(window, cx)),
                                    )
                                    .child(self.results()),
                            ),
                    ),
            )
            .child(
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
                    .child("Enter — пересчёт · Ctrl+S — сохранить отчёт · Ctrl+V — вставить · группы включаются кликом"),
            )
            .when_some(self.status.clone(), |d, s| {
                d.child(div().h(px(28.0)).px_5().flex().items_center().bg(rgb(CHROME)).text_xs().text_color(rgb(ACCENT_TEXT)).child(s))
            })
    }
}

// ── мелкие элементы ────────────────────────────────────────────────────────

fn section_title(label: &'static str) -> impl IntoElement {
    div()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(TEXT_FAINT))
        .child(label)
}

fn fmt2(v: f64) -> String {
    let s = format!("{v:.2}");
    s.replace('.', ",")
}

fn primary_btn(label: &'static str, cx: &mut Context<BreadView>, f: impl Fn(&mut BreadView, &mut Context<BreadView>) + 'static) -> impl IntoElement {
    div()
        .id(ElementId::Name(format!("bread-btn-{label}").into()))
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
        .hover(|mut s| {
            s.mouse_cursor = Some(gpui::CursorStyle::PointingHand);
            s.bg(rgb(PRIMARY_HOVER))
        })
        .active(|s| s.bg(rgb(PRIMARY_PRESSED)))
        .on_click(cx.listener(move |this, _e, _w, cx| f(this, cx)))
        .child(label)
}

fn outline_btn(label: &'static str, cx: &mut Context<BreadView>, f: impl Fn(&mut BreadView, &mut Context<BreadView>) + 'static) -> impl IntoElement {
    div()
        .id(ElementId::Name(format!("bread-btn-{label}").into()))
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

fn ghost_btn(label: &'static str, cx: &mut Context<BreadView>, f: impl Fn(&mut BreadView, &mut Context<BreadView>) + 'static) -> impl IntoElement {
    div()
        .id(ElementId::Name(format!("bread-btn-{label}").into()))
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
