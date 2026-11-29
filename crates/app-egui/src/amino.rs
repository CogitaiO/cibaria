//! Экран «КРАС и БЦ» на egui.
//!
//! Состояние и вычисления отделены от отрисовки. Таблица скоров рисуется по
//! явной сетке координат: подписи, числа и шкалы не зависят от переносов.

use std::path::PathBuf;
use std::time::Instant;

use amino_core::{
    calculate, derivation, format_report, presets, AminoAcid, CalcResult, Input, Preset, ALL_AC,
};
use eframe::egui::scroll_area::ScrollBarVisibility;
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, Label, Pos2, Rect, RichText, Sense, Stroke, TextEdit, Ui,
};

use workspace_core::AminoDocument;

use crate::files::{FileTask, Format};
use crate::icons::{self, Icon};
use crate::motion;
use crate::recipes::{AminoRecipe, UserRecipes};
use crate::theme::{
    self, Mode, ACCENT, DANGER, RADIUS, RADIUS_SM, TEXT, TEXT_DIM, TEXT_FAINT, WARNING,
};

const COL_GAP: f32 = 12.0;
const COL_NAME: f32 = 165.0;
const COL_ANI: f32 = 84.0;
const COL_AKI: f32 = 54.0;
const COL_AC: f32 = 50.0;
const COL_SCALE_MIN: f32 = 90.0;

#[derive(Default)]
struct FieldErrors {
    mb: Option<&'static str>,
    amounts: [Option<&'static str>; 8],
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum ScoresView {
    #[default]
    Table,
    Radar,
    Formulas,
}

pub struct AminoState {
    name: String,
    mb: String,
    amounts: [String; 8],
    errors: FieldErrors,
    result: Option<CalcResult>,
    banner: Option<String>,
    active_preset: Option<usize>,
    presets: Vec<Preset>,
    history: Vec<CalcResult>,
    scores_view: ScoresView,
    radar_selected: Option<usize>,
    radar_hover: Option<usize>,
    examples_open: bool,
    save_task: Option<FileTask<PathBuf>>,
    dirty: bool,
    glow_at: Option<Instant>,
    last_limiting: Option<AminoAcid>,
    pending_delete: Option<usize>,
    delete_opened_at: Instant,
}

impl AminoState {
    pub fn new() -> Self {
        let mut this = Self {
            name: String::new(),
            mb: String::new(),
            amounts: Default::default(),
            errors: FieldErrors::default(),
            result: None,
            banner: None,
            active_preset: None,
            presets: presets(),
            history: Vec::new(),
            scores_view: ScoresView::Table,
            radar_selected: None,
            radar_hover: None,
            examples_open: !crate::settings::load().amino_examples_collapsed,
            save_task: None,
            dirty: true,
            glow_at: None,
            last_limiting: None,
            pending_delete: None,
            delete_opened_at: Instant::now(),
        };
        this.load_preset(0);
        this
    }

    fn fill(&mut self, input: &Input) {
        self.dirty = true;
        self.name = input.name.clone();
        self.mb = theme::fmt_num(input.protein_per_100g);
        for (i, value) in input.amounts_mg_per_100g.iter().enumerate() {
            self.amounts[i] = theme::fmt_num(*value);
        }
    }

    pub fn load_preset(&mut self, index: usize) {
        let input = self.presets[index].input.clone();
        self.active_preset = Some(index);
        self.fill(&input);
        self.recalc();
    }

    fn load_result(&mut self, result: &CalcResult) {
        let input = result.input.clone();
        self.load_input(input, false);
    }

    fn load_input(&mut self, input: Input, record_history: bool) {
        self.active_preset = None;
        self.fill(&input);
        if record_history {
            self.recalc();
        } else {
            self.recalc_live();
        }
    }

    fn save_user_recipe(&mut self, recipes: &mut UserRecipes, ctx: &egui::Context) {
        let Some(input) = self.build_input() else {
            self.banner = Some("Проверьте поля перед сохранением".into());
            return;
        };
        if input.name.trim().is_empty() {
            self.banner = Some("Укажите название сырья".into());
            return;
        }
        let recipe = AminoRecipe::from_input(input.name.clone(), "моя рецептура".into(), &input);
        match recipes.add_amino(recipe) {
            Ok(()) => crate::toast::success(ctx, "Рецептура сохранена"),
            Err(error) => self.banner = Some(error),
        }
    }

    fn reset(&mut self) {
        self.name.clear();
        self.mb.clear();
        for amount in &mut self.amounts {
            amount.clear();
        }
        self.active_preset = None;
        self.errors = FieldErrors::default();
        self.result = None;
        self.banner = None;
        self.dirty = true;
        self.glow_at = None;
        self.last_limiting = None;
        self.radar_selected = None;
        self.radar_hover = None;
    }

    pub fn title(&self) -> String {
        if self.name.trim().is_empty() {
            "Без названия".to_string()
        } else {
            self.name.trim().to_string()
        }
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Короткая строка результата для пина на полотне.
    pub fn key_result(&self) -> Option<String> {
        self.result.as_ref().map(crate::canvas::amino_summary)
    }

    pub fn mark_clean(&mut self) {
        self.dirty = false;
    }

    pub fn set_title(&mut self, title: impl Into<String>) {
        self.name = title.into();
        self.active_preset = None;
        self.dirty = true;
        self.recalc_live();
    }

    /// Собирает документ для сохранения в рабочую папку.
    pub fn document(&mut self) -> Result<AminoDocument, String> {
        let input = self
            .build_input()
            .ok_or_else(|| "Проверьте поля перед сохранением".to_string())?;
        if input.name.trim().is_empty() {
            return Err("Укажите название сырья".into());
        }
        Ok(AminoDocument::from_input(&input))
    }

    pub fn apply_document(&mut self, document: &AminoDocument) -> Result<(), String> {
        document.validate()?;
        self.load_input(document.to_input(), false);
        self.mark_clean();
        Ok(())
    }

    fn build_input(&mut self) -> Option<Input> {
        self.errors = FieldErrors::default();
        self.banner = None;

        let Some(mb) = theme::parse_num(&self.mb) else {
            self.errors.mb = Some(if self.mb.trim().is_empty() {
                "введите значение"
            } else {
                "не число"
            });
            return None;
        };
        if mb <= 0.0 {
            self.errors.mb = Some("должно быть больше 0");
            return None;
        }

        let mut amounts = [0.0f64; 8];
        let mut ok = true;
        for (i, raw) in self.amounts.iter().enumerate() {
            match theme::parse_num(raw) {
                Some(value) if value >= 0.0 => amounts[i] = value,
                Some(_) => {
                    self.errors.amounts[i] = Some("не может быть < 0");
                    ok = false;
                }
                None => {
                    self.errors.amounts[i] = Some(if raw.trim().is_empty() {
                        "введите значение"
                    } else {
                        "не число"
                    });
                    ok = false;
                }
            }
        }
        if !ok {
            return None;
        }

        Some(Input {
            name: self.name.trim().to_string(),
            protein_per_100g: mb,
            amounts_mg_per_100g: amounts,
        })
    }

    /// Живой пересчёт: обновляет результат, но не пишет историю.
    pub fn recalc_live(&mut self) {
        self.calculate(false);
    }

    /// Явный расчёт: кнопка, Enter или загрузка примера. Пишет историю.
    pub fn recalc(&mut self) {
        self.calculate(true);
    }

    fn calculate(&mut self, record_history: bool) {
        let Some(input) = self.build_input() else {
            self.result = None;
            self.banner = Some("Проверьте подсвеченные поля".into());
            return;
        };
        match calculate(&input) {
            Ok(result) => {
                let limiting = result.limiting;
                let limiting_changed = self.last_limiting != Some(limiting);
                let fresh = self.history.first().map(|h| h.input.clone()) != Some(input.clone());
                self.result = Some(result.clone());
                if record_history && fresh {
                    self.history.insert(0, result);
                    self.history.truncate(12);
                }
                if limiting_changed {
                    self.last_limiting = Some(limiting);
                    self.glow_at = Some(Instant::now());
                }
            }
            Err(error) => {
                self.result = None;
                self.banner = Some(error.to_string());
            }
        }
    }

    fn copy_report(&mut self, ctx: &egui::Context) {
        let Some(result) = &self.result else {
            self.banner = Some("Сначала появится результат расчёта".into());
            return;
        };
        ctx.copy_text(format_report(result));
        crate::toast::success(ctx, "Скопировано");
    }

    pub fn save_report(&mut self, ctx: &egui::Context) {
        let Some(result) = self.result.clone() else {
            self.banner = Some("Сначала появится результат расчёта".into());
            return;
        };
        if self.save_task.is_some() {
            return;
        }
        let report = format_report(&result);
        match FileTask::spawn(ctx, move || Format::Text.save("raschet", report)) {
            Ok(task) => self.save_task = Some(task),
            Err(error) => crate::toast::error(ctx, error),
        }
    }

    fn poll_task(&mut self, ctx: &egui::Context) {
        match FileTask::take_finished(&mut self.save_task) {
            Some(Ok(Some(_))) => crate::toast::success(ctx, "Отчёт готов"),
            Some(Ok(None)) => crate::toast::info(ctx, "Сохранение отменено"),
            Some(Err(error)) => {
                crate::toast::error(ctx, error.clone());
                self.banner = Some(error);
            }
            None => {}
        }
    }

    pub fn ui(&mut self, ui: &mut Ui, ctx: &egui::Context, recipes: &mut UserRecipes) {
        self.poll_task(ctx);

        egui::Panel::left("amino-sidebar")
            .exact_size(240.0)
            .resizable(false)
            .frame(theme::panel_frame())
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("amino-sidebar-scroll")
                    .scroll_bar_visibility(ScrollBarVisibility::AlwaysVisible)
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.sidebar(ui, recipes));
            });

        egui::Frame::NONE
            .fill(theme::CANVAS.resolve())
            .inner_margin(18)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("amino-main-scroll")
                    .scroll_bar_visibility(ScrollBarVisibility::AlwaysVisible)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        self.header(ui);
                        if ui.available_width() >= 900.0 {
                            ui.horizontal_top(|ui| {
                                ui.vertical(|ui| {
                                    ui.set_width(380.0);
                                    self.form_card(ui);
                                });
                                ui.add_space(16.0);
                                self.results(ui);
                            });
                        } else {
                            self.form_card(ui);
                            ui.add_space(12.0);
                            self.results(ui);
                        }
                    });
            });

        self.delete_confirm_ui(ctx, recipes);
    }

    fn delete_confirm_ui(&mut self, ctx: &egui::Context, recipes: &mut UserRecipes) {
        let Some(index) = self.pending_delete else {
            return;
        };
        let Some(recipe) = recipes.amino.get(index) else {
            self.pending_delete = None;
            return;
        };
        let name = recipe.name.clone();
        match theme::confirm_modal(
            ctx,
            "delete-amino-recipe",
            "Удалить рецептуру?",
            &format!("«{name}» будет удалена из списка сохранённых. Это действие нельзя отменить."),
            "Удалить",
            self.delete_opened_at,
        ) {
            theme::ConfirmAction::Confirmed => {
                match recipes.remove_amino(index) {
                    Ok(()) => crate::toast::info(ctx, "Рецептура удалена"),
                    Err(error) => {
                        crate::toast::error(ctx, error.clone());
                        self.banner = Some(error);
                    }
                }
                self.pending_delete = None;
            }
            theme::ConfirmAction::Cancelled => self.pending_delete = None,
            theme::ConfirmAction::Open => {}
        }
    }

    fn sidebar(&mut self, ui: &mut Ui, recipes: &mut UserRecipes) {
        ui.add_space(4.0);
        ui.label(
            RichText::new(Mode::Amino.eyebrow())
                .font(theme::ui(10.0, 600))
                .color(theme::mode_accent(Mode::Amino)),
        );
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
            icons::paint(
                ui.painter(),
                rect.shrink(3.0),
                Icon::Molecule,
                theme::mode_accent(Mode::Amino),
            );
            ui.label(
                RichText::new(Mode::Amino.label())
                    .font(theme::display(24.0))
                    .color(theme::mode_text(Mode::Amino)),
            );
        });
        theme::faint(ui, "Аминокислотный скор и биологическая ценность белка");
        ui.add_space(16.0);

        let examples_were_open = self.examples_open;
        theme::collapsible_section(ui, "Примеры состава", &mut self.examples_open);
        if self.examples_open != examples_were_open {
            crate::settings::save_amino_examples_collapsed(!self.examples_open);
        }
        ui.add_space(4.0);
        let mut load_preset = None;
        if self.examples_open {
            let preset_rows: Vec<(String, String)> = self
                .presets
                .iter()
                .map(|preset| (preset.name.to_string(), preset.note.to_string()))
                .collect();
            for (index, (name, note)) in preset_rows.iter().enumerate() {
                let width = ui.available_width();
                if theme::choice(ui, width, name, note, self.active_preset == Some(index)).clicked()
                {
                    load_preset = Some(index);
                }
                ui.add_space(2.0);
            }
        }
        if let Some(index) = load_preset {
            self.load_preset(index);
        }

        ui.add_space(12.0);
        ui.separator();
        ui.add_space(6.0);
        theme::section_title(ui, "Мои рецептуры");
        ui.add_space(4.0);
        if recipes.amino.is_empty() {
            theme::faint(ui, "сохранённые рецептуры появятся здесь");
        }
        let user_rows: Vec<(String, String)> = recipes
            .amino
            .iter()
            .map(|recipe| (recipe.name.clone(), recipe.note.clone()))
            .collect();
        let mut load_user = None;
        let mut remove_user = None;
        for (index, (name, note)) in user_rows.iter().enumerate() {
            let row = theme::recipe_row(ui, name, note, false);
            if row.choice.clicked() {
                load_user = Some(index);
            }
            if row.remove.clicked() {
                remove_user = Some(index);
            }
            ui.add_space(2.0);
        }
        if let Some(index) = load_user {
            let input = recipes.amino[index].to_input();
            self.load_input(input, true);
        }
        if let Some(index) = remove_user {
            self.pending_delete = Some(index);
            self.delete_opened_at = Instant::now();
        }
        ui.add_space(6.0);
        if ui
            .add(theme::outline("Сохранить текущую").icon(Icon::Save).wide())
            .clicked()
        {
            let ctx = ui.ctx().clone();
            self.save_user_recipe(recipes, &ctx);
        }
        ui.add_space(6.0);
        if ui.add(theme::secondary("+ Новая").wide()).clicked() {
            self.reset();
        }

        ui.add_space(14.0);
        ui.separator();
        ui.add_space(6.0);
        theme::section_title(ui, "История расчётов");
        ui.add_space(4.0);
        if self.history.is_empty() {
            theme::faint(ui, "последние расчёты появятся здесь");
        }
        let mut restore = if self.history.len() >= 2 {
            history_sparkline(ui, &self.history)
        } else {
            None
        };
        if self.history.len() >= 2 {
            ui.add_space(6.0);
        }
        let rows: Vec<(String, String)> = self
            .history
            .iter()
            .take(8)
            .map(|entry| {
                let name = if entry.input.name.is_empty() {
                    "Без названия".to_string()
                } else {
                    entry.input.name.clone()
                };
                let bc = if entry.bc_out_of_range() {
                    "нет".to_string()
                } else {
                    theme::fmt1(entry.bc)
                };
                let note = format!(
                    "КРАС {} · БЦ {} · {}",
                    theme::fmt1(entry.kras),
                    bc,
                    entry.limiting.name_ru()
                );
                (name, note)
            })
            .collect();
        for (index, (name, note)) in rows.iter().enumerate() {
            let width = ui.available_width();
            if theme::choice(ui, width, name, note, false).clicked() {
                restore = Some(index);
            }
            ui.add_space(2.0);
        }
        if let Some(index) = restore {
            if let Some(result) = self.history.get(index).cloned() {
                self.load_result(&result);
            }
        }
    }

    fn header(&mut self, ui: &mut Ui) {
        let wide = ui.available_width() >= 860.0;
        let title = |ui: &mut Ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("Расчёт КРАС и БЦ").font(theme::display(26.0)));
                theme::faint(
                    ui,
                    "Эталонный аминокислотный профиль · 8 незаменимых аминокислот",
                );
            });
        };
        let saving = self.save_task.is_some();
        if wide {
            ui.horizontal(|ui| {
                title(ui);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            theme::outline(if saving {
                                "Сохранение…"
                            } else {
                                "Сохранить .txt"
                            })
                            .icon(Icon::Report)
                            .busy(saving)
                            .enabled(!saving),
                        )
                        .clicked()
                    {
                        let ctx = ui.ctx().clone();
                        self.save_report(&ctx);
                    }
                    if ui.add(theme::action("Копировать")).clicked() {
                        let ctx = ui.ctx().clone();
                        self.copy_report(&ctx);
                    }
                    if ui.add(theme::primary("Рассчитать")).clicked() {
                        self.recalc();
                    }
                    if ui.add(theme::action("Сбросить")).clicked() {
                        self.reset();
                    }
                });
            });
        } else {
            title(ui);
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.add(theme::action("Сбросить")).clicked() {
                    self.reset();
                }
                if ui.add(theme::primary("Рассчитать")).clicked() {
                    self.recalc();
                }
                if ui.add(theme::action("Копировать")).clicked() {
                    let ctx = ui.ctx().clone();
                    self.copy_report(&ctx);
                }
                if ui
                    .add(
                        theme::outline(if saving {
                            "Сохранение…"
                        } else {
                            "Сохранить .txt"
                        })
                        .icon(Icon::Report)
                        .busy(saving)
                        .enabled(!saving),
                    )
                    .clicked()
                {
                    let ctx = ui.ctx().clone();
                    self.save_report(&ctx);
                }
            });
        }
        ui.add_space(12.0);
    }

    fn form_card(&mut self, ui: &mut Ui) {
        let mut changed = false;
        theme::card(ui, |ui| {
            ui.set_width(ui.available_width());
            theme::section_title(ui, "Исходные данные");
            ui.add_space(6.0);

            field_caption(ui, "Сырьё", None);
            if ui
                .add(
                    TextEdit::singleline(&mut self.name)
                        .hint_text("например, Горох")
                        .desired_width(f32::INFINITY),
                )
                .changed()
            {
                changed = true;
            }

            ui.add_space(6.0);
            field_caption(ui, "Белок m_b, г/100 г", self.errors.mb);
            if ui
                .add(
                    TextEdit::singleline(&mut self.mb)
                        .hint_text("20,5")
                        .desired_width(f32::INFINITY)
                        .font(egui::TextStyle::Monospace),
                )
                .changed()
            {
                changed = true;
            }

            ui.add_space(6.0);
            for row in 0..4 {
                ui.horizontal_top(|ui| {
                    for column in 0..2 {
                        let index = row * 2 + column;
                        ui.vertical(|ui| {
                            ui.set_width(158.0);
                            field_caption(ui, ALL_AC[index].name_ru(), self.errors.amounts[index]);
                            if ui
                                .add(
                                    TextEdit::singleline(&mut self.amounts[index])
                                        .hint_text("0")
                                        .desired_width(158.0)
                                        .font(egui::TextStyle::Monospace),
                                )
                                .changed()
                            {
                                changed = true;
                            }
                        });
                        if column == 0 {
                            ui.add_space(6.0);
                        }
                    }
                });
                ui.add_space(4.0);
            }

            if let Some(banner) = &self.banner {
                ui.add_space(6.0);
                egui::Frame::NONE
                    .fill(theme::DANGER_BG.resolve())
                    .corner_radius(RADIUS_SM)
                    .inner_margin(10)
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(banner)
                                .font(theme::ui(13.0, 400))
                                .color(DANGER),
                        );
                    });
            }
        });
        if changed {
            self.active_preset = None;
            self.dirty = true;
            self.recalc_live();
        }
    }

    fn results(&mut self, ui: &mut Ui) {
        ui.vertical(|ui| self.results_body(ui));
    }

    fn results_body(&mut self, ui: &mut Ui) {
        let Some(result) = self.result.clone() else {
            theme::card(ui, |ui| {
                ui.set_min_height(140.0);
                ui.centered_and_justified(|ui| {
                    ui.label(
                        RichText::new("Заполните исходные данные, и результат появится здесь")
                            .font(theme::ui(15.0, 400))
                            .color(TEXT_DIM),
                    );
                });
            });
            return;
        };

        let animation = motion::duration(motion::RECALC);
        let kras_anim = ui.ctx().animate_value_with_time(
            ui.scope_id().with("kras-anim"),
            result.kras as f32,
            animation,
        );
        let kras_value = if (kras_anim as f64 - result.kras).abs() < 0.05 {
            theme::fmt1(result.kras)
        } else {
            theme::fmt1(kras_anim as f64)
        };
        let bc_out = result.bc_out_of_range();
        let bc_value = if bc_out {
            "нет".to_string()
        } else {
            let bc_anim = ui.ctx().animate_value_with_time(
                ui.scope_id().with("bc-anim"),
                result.bc as f32,
                animation,
            );
            if (bc_anim as f64 - result.bc).abs() < 0.05 {
                theme::fmt1(result.bc)
            } else {
                theme::fmt1(bc_anim as f64)
            }
        };
        ui.columns(2, |columns| {
            theme::metric(
                &mut columns[0],
                "КРАС",
                &kras_value,
                "%",
                "средний избыток скоров",
            );
            theme::metric(
                &mut columns[1],
                "БЦ",
                &bc_value,
                if bc_out { "" } else { "%" },
                if bc_out {
                    "вне области расчёта"
                } else {
                    "биологическая ценность"
                },
            );
        });
        ui.add_space(4.0);
        if bc_out {
            if let Some(outlier) = result.entries.iter().max_by(|a, b| a.ac.total_cmp(&b.ac)) {
                egui::Frame::NONE
                    .fill(theme::DANGER_BG.resolve())
                    .corner_radius(RADIUS)
                    .inner_margin(egui::Margin::symmetric(12, 10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new("БЦ отрицательна. Проверьте исходные данные")
                                .font(theme::ui(13.0, 600))
                                .color(DANGER),
                        );
                        let warning = format!(
                            "КРАС {} %. Наибольший скор: {} ({} %). Шкала 0-200 %. \
                             Проверьте A_ni и содержание белка: возможно, лишний ноль.",
                            theme::fmt1(result.kras),
                            outlier.acid.name_ru(),
                            theme::fmt1(outlier.ac),
                        );
                        theme::math_label(ui, &warning, theme::ui(12.0, 400), TEXT_DIM);
                    });
            }
            ui.add_space(6.0);
        }

        egui::Frame::NONE
            .fill(theme::WARNING_BG.resolve())
            .corner_radius(RADIUS)
            .inner_margin(egui::Margin::symmetric(12, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let limiting = format!(
                    "Лимитирующая аминокислота: {}, AC_{{min}} {} %",
                    result.limiting.name_ru(),
                    theme::fmt1(result.ac_min)
                );
                theme::math_label(ui, &limiting, theme::ui(13.0, 600), WARNING);
                ui.label(
                    RichText::new(result.verdict())
                        .font(theme::ui(12.0, 400))
                        .color(TEXT_DIM),
                );
            });
        ui.add_space(4.0);

        let glow = if motion::enabled() {
            self.glow_at
                .map(|started| {
                    (1.0 - started.elapsed().as_secs_f32() / motion::LIMIT_GLOW).clamp(0.0, 1.0)
                })
                .unwrap_or(0.0)
        } else {
            0.0
        };
        if glow > 0.0 {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(16));
        }
        let mut view = self.scores_view;
        let mut radar_selected = self.radar_selected;
        let mut radar_hover = self.radar_hover;
        let detail = (view == ScoresView::Radar)
            .then_some(radar_hover.or(radar_selected))
            .flatten()
            .and_then(|index| result.entries.get(index));
        let detail_text = if view == ScoresView::Formulas {
            "Формулы и подстановка чисел".to_string()
        } else if let Some(entry) = detail {
            format!(
                "{} · A_ni {:.0} · A_ki {} · AC {} %{}",
                entry.acid.name_ru(),
                entry.a_ni,
                theme::fmt1(entry.a_ki),
                theme::fmt1(entry.ac),
                if entry.limiting {
                    " · лимитирующая"
                } else {
                    ""
                }
            )
        } else {
            "AC, % от эталона · шкала 0–200".to_string()
        };
        let detail_color = if view == ScoresView::Formulas {
            TEXT_FAINT
        } else if detail.map(|entry| entry.limiting).unwrap_or(false) {
            WARNING
        } else if detail.is_some() {
            TEXT_DIM
        } else {
            TEXT_FAINT
        };
        theme::card_compact(ui, |ui| {
            ui.set_width(ui.available_width());
            scores_header(ui, &detail_text, detail_color.resolve(), &mut view);
            ui.add_space(6.0);
            match view {
                ScoresView::Table => {
                    egui::ScrollArea::horizontal()
                        .id_salt("amino-table-scroll")
                        .auto_shrink([false, true])
                        .show(ui, |ui| scores_table(ui, &result, glow));
                }
                ScoresView::Radar => {
                    radar_chart(ui, &result, &mut radar_selected, &mut radar_hover, glow);
                }
                ScoresView::Formulas => formulas_view(ui, &result),
            }
        });
        self.scores_view = view;
        self.radar_selected = radar_selected;
        self.radar_hover = if view == ScoresView::Radar {
            radar_hover
        } else {
            None
        };
    }
}

// ── элементы ───────────────────────────────────────────────────────────────

fn field_caption(ui: &mut Ui, label: &str, error: Option<&'static str>) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.add(
            Label::new(theme::math(label, theme::ui(11.5, 400), TEXT_FAINT))
                .wrap_mode(egui::TextWrapMode::Truncate),
        );
        if let Some(error) = error {
            ui.label(
                RichText::new(error)
                    .font(theme::ui(11.5, 400))
                    .color(DANGER),
            );
        }
    });
}

fn scores_table(ui: &mut Ui, result: &CalcResult, glow: f32) {
    let fixed = COL_NAME + COL_ANI + COL_AKI + COL_AC + COL_GAP * 4.0;
    let scale = (ui.available_width() - fixed).max(COL_SCALE_MIN);
    let width = fixed + scale;
    let header_height = 24.0;
    let row_height = 24.0;

    let columns = |x: f32| {
        let name = x;
        let ani = name + COL_NAME + COL_GAP;
        let aki = ani + COL_ANI + COL_GAP;
        let ac = aki + COL_AKI + COL_GAP;
        let scale_x = ac + COL_AC + COL_GAP;
        (name, ani, aki, ac, scale_x)
    };

    let (header_rect, _) = ui.allocate_exact_size(vec2(width, header_height), Sense::hover());
    let (name_x, ani_x, aki_x, ac_x, scale_x) = columns(header_rect.left() + 6.0);
    for (x, text, align, column_width) in [
        (name_x, "Аминокислота", Align2::LEFT_CENTER, COL_NAME),
        (ani_x, "A_ni, мг/100 г", Align2::RIGHT_CENTER, COL_ANI),
        (aki_x, "A_ki, мг/г", Align2::RIGHT_CENTER, COL_AKI),
        (ac_x, "AC, %", Align2::RIGHT_CENTER, COL_AC),
        (scale_x, "Шкала 0-200 %", Align2::LEFT_CENTER, scale),
    ] {
        let rect = egui::Rect::from_min_size(
            egui::pos2(x, header_rect.top() + 2.0),
            vec2(column_width, header_height - 4.0),
        );
        theme::paint_math_line(
            ui.painter(),
            rect,
            text,
            theme::ui(11.0, 600),
            TEXT_FAINT,
            align,
        );
    }
    ui.add_space(2.0);
    ui.separator();
    ui.add_space(2.0);

    for (index, entry) in result.entries.iter().enumerate() {
        let animated_ac = ui.ctx().animate_value_with_time(
            ui.scope_id().with(("ac-anim", index)),
            entry.ac as f32,
            motion::duration(motion::RECALC),
        ) as f64;
        let shown_ac = if (animated_ac - entry.ac).abs() < 0.05 {
            entry.ac
        } else {
            animated_ac
        };
        let (rect, response) = ui.allocate_exact_size(vec2(width, row_height), Sense::hover());
        if entry.limiting {
            ui.painter().rect_filled(rect, RADIUS_SM, theme::WARNING_BG);
            if glow > 0.0 {
                let warning = WARNING.resolve();
                ui.painter().rect_filled(
                    rect,
                    RADIUS_SM,
                    Color32::from_rgba_unmultiplied(
                        warning.r(),
                        warning.g(),
                        warning.b(),
                        (42.0 * glow) as u8,
                    ),
                );
            }
        }
        let (name_x, ani_x, aki_x, ac_x, scale_x) = columns(rect.left() + 6.0);
        let color = if entry.limiting { WARNING } else { TEXT };
        let name = format!(
            "{}{}",
            entry.acid.name_ru(),
            if entry.limiting { " *" } else { "" }
        );
        let name_rect = egui::Rect::from_min_size(
            egui::pos2(name_x, rect.top() + 3.0),
            vec2(COL_NAME, row_height - 6.0),
        );
        let elided = theme::paint_line(
            ui.painter(),
            name_rect,
            &name,
            theme::ui(13.0, if entry.limiting { 600 } else { 400 }),
            color,
            Align2::LEFT_CENTER,
        );
        for (x, text, column_width, weight) in [
            (ani_x, format!("{:.0}", entry.a_ni), COL_ANI, 400),
            (aki_x, theme::fmt1(entry.a_ki), COL_AKI, 400),
            (ac_x, theme::fmt1(shown_ac), COL_AC, 500),
        ] {
            theme::paint_line(
                ui.painter(),
                egui::Rect::from_min_size(
                    egui::pos2(x, rect.top() + 3.0),
                    vec2(column_width, row_height - 6.0),
                ),
                &text,
                theme::mono(12.5, weight),
                color,
                Align2::RIGHT_CENTER,
            );
        }

        let bar_rect = egui::Rect::from_min_size(
            egui::pos2(scale_x, rect.center().y - 3.0),
            vec2((scale - 10.0).max(40.0), 6.0),
        );
        ui.painter().rect_filled(bar_rect, 3.0, theme::SEPARATOR);
        let fraction = (shown_ac / 200.0).clamp(0.0, 1.0) as f32;
        let fill = if shown_ac < 100.0 { WARNING } else { ACCENT };
        ui.painter().rect_filled(
            egui::Rect::from_min_size(bar_rect.min, vec2(bar_rect.width() * fraction, 6.0)),
            3.0,
            fill,
        );

        if elided {
            response.on_hover_text(name);
        }
    }
}

// ── вкладка «Формулы» ──────────────────────────────────────────────────────

/// Шапка карточки профиля: три сегмента остаются на одной строке, если
/// помещаются рядом с заголовком; иначе переезжают на вторую строку.
fn scores_header(ui: &mut Ui, detail: &str, detail_color: Color32, view: &mut ScoresView) {
    let segments_width = ["Таблица", "Радар", "Формулы"]
        .iter()
        .map(|text| segment_width(ui, text))
        .sum::<f32>()
        + 8.0;
    let title_width = ui
        .painter()
        .layout_no_wrap(
            "Аминокислотный профиль".to_owned(),
            theme::ui(16.0, 600),
            TEXT.resolve(),
        )
        .size()
        .x;
    let inline = ui.available_width() >= title_width + segments_width + 16.0;
    if inline {
        ui.horizontal(|ui| {
            let title_room = (ui.available_width() - segments_width - 12.0).max(120.0);
            ui.allocate_ui_with_layout(
                vec2(title_room, 40.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_width(title_room);
                    theme::section_title(ui, "Аминокислотный профиль");
                    ui.add(
                        Label::new(theme::math(detail, theme::ui(12.0, 400), detail_color))
                            .truncate(),
                    )
                    .on_hover_text(detail);
                },
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                scores_segments(ui, view, true);
            });
        });
    } else {
        theme::section_title(ui, "Аминокислотный профиль");
        ui.add(Label::new(theme::math(detail, theme::ui(12.0, 400), detail_color)).truncate())
            .on_hover_text(detail);
        ui.add_space(4.0);
        ui.horizontal(|ui| scores_segments(ui, view, false));
    }
}

fn segment_width(ui: &Ui, text: &str) -> f32 {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), theme::ui(12.0, 600), TEXT.resolve());
    (galley.size().x + 22.0).max(58.0)
}

fn scores_segments(ui: &mut Ui, view: &mut ScoresView, reverse: bool) {
    ui.spacing_mut().item_spacing.x = 4.0;
    let items = [
        ("Таблица", ScoresView::Table),
        ("Радар", ScoresView::Radar),
        ("Формулы", ScoresView::Formulas),
    ];
    let order = if reverse { [2, 1, 0] } else { [0, 1, 2] };
    for index in order {
        let (text, target) = items[index];
        if theme::segment(ui, text, *view == target).clicked() {
            *view = target;
        }
    }
}

fn formulas_view(ui: &mut Ui, result: &CalcResult) {
    let d = derivation(result);

    formula_step(ui, "Шаг 1. Содержание в 1 г белка");
    formula_strip(ui, "A_{ki} = A_{ni} / m_b", TEXT.resolve(), 500);
    ui.add_space(4.0);
    for row in &d.rows {
        formula_row(
            ui,
            row.acid.name_ru(),
            &format!(
                "{} / {} = {} мг/г",
                theme::fmt_num(row.a_ni),
                theme::fmt_num(row.protein),
                theme::fmt1(row.a_ki)
            ),
            row.limiting,
        );
    }

    ui.add_space(10.0);
    formula_step(ui, "Шаг 2. Аминокислотный скор");
    formula_strip(ui, "AC_i = A_{ki} / A_{кс,i} · 100", TEXT.resolve(), 500);
    ui.add_space(4.0);
    for row in &d.rows {
        formula_row(
            ui,
            row.acid.name_ru(),
            &format!(
                "{} / {} · 100 = {} %",
                theme::fmt1(row.a_ki),
                theme::fmt_num(row.ideal),
                theme::fmt1(row.ac)
            ),
            row.limiting,
        );
    }

    ui.add_space(10.0);
    formula_step(ui, "Шаг 3. КРАС");
    formula_strip(ui, "КРАС = (Σ(AC_i − AC_{min})) / 8", TEXT.resolve(), 500);
    ui.add_space(4.0);
    egui::Frame::NONE
        .fill(theme::WARNING_BG.resolve())
        .corner_radius(RADIUS_SM)
        .inner_margin(egui::Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            theme::math_label(
                ui,
                &format!(
                    "AC_{{min}} = {} % — {}",
                    theme::fmt1(d.ac_min),
                    d.limiting.name_ru()
                ),
                theme::mono(12.5, 500),
                WARNING,
            );
        });
    ui.add_space(4.0);
    for row in &d.rows {
        formula_row(
            ui,
            row.acid.name_ru(),
            &format!(
                "{} − {} = {}",
                theme::fmt1(row.ac),
                theme::fmt1(d.ac_min),
                theme::fmt1(row.deviation)
            ),
            row.limiting,
        );
    }
    ui.add_space(6.0);
    let sum = deviation_sum_text(&d);
    formula_strip_lines(ui, &["Σ(AC_i − AC_{min}) =", &sum], TEXT.resolve(), 500);
    ui.add_space(3.0);
    formula_strip(
        ui,
        &format!(
            "КРАС = {} / 8 = {} %",
            theme::fmt1(d.deviation_sum),
            theme::fmt1(d.kras)
        ),
        theme::ACCENT_TEXT.resolve(),
        600,
    );

    ui.add_space(10.0);
    formula_step(ui, "Шаг 4. Биологическая ценность");
    if d.out_of_range {
        egui::Frame::NONE
            .fill(theme::WARNING_BG.resolve())
            .corner_radius(RADIUS_SM)
            .inner_margin(egui::Margin::symmetric(10, 8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                theme::math_label(ui, "БЦ = —", theme::mono(13.5, 600), WARNING);
                theme::math_label(
                    ui,
                    "вне области методики: проверьте аминокислотный состав",
                    theme::ui(12.0, 400),
                    TEXT_DIM,
                );
            });
    } else {
        formula_strip(
            ui,
            &format!(
                "БЦ = 100 − {} = {} %",
                theme::fmt1(d.kras),
                theme::fmt1(d.bc)
            ),
            theme::ACCENT_TEXT.resolve(),
            600,
        );
    }

    ui.add_space(8.0);
    ui.separator();
    ui.add_space(4.0);
    egui::CollapsingHeader::new(
        RichText::new("Эталон ФАО/ВОЗ")
            .font(theme::ui(13.0, 600))
            .color(TEXT),
    )
    .default_open(false)
    .show(ui, |ui| {
        ui.add_space(2.0);
        for row in &d.rows {
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(
                    vec2(160.0, 18.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.add(
                            Label::new(theme::math(
                                row.acid.name_ru(),
                                theme::ui(12.0, 400),
                                TEXT_DIM,
                            ))
                            .truncate(),
                        );
                    },
                );
                theme::math_label(
                    ui,
                    &format!("{} мг/г", theme::fmt_num(row.ideal)),
                    theme::mono(12.0, 400),
                    TEXT,
                );
            });
        }
    });

    ui.add_space(8.0);
    theme::faint(
        ui,
        "КРАС считается без промежуточных округлений; в таблице и на карточках — один знак после запятой",
    );
}

fn formula_step(ui: &mut Ui, title: &str) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(3.0, 16.0), Sense::hover());
        ui.painter().rect_filled(rect, 2.0, theme::ACCENT);
        ui.label(RichText::new(title).font(theme::ui(13.5, 600)).color(TEXT));
    });
    ui.add_space(3.0);
}

fn formula_strip(ui: &mut Ui, text: &str, color: Color32, weight: u16) {
    formula_strip_lines(ui, &[text], color, weight);
}

fn formula_strip_lines(ui: &mut Ui, lines: &[&str], color: Color32, weight: u16) {
    egui::Frame::NONE
        .fill(theme::FIELD.resolve())
        .corner_radius(RADIUS_SM)
        .inner_margin(egui::Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            for (index, line) in lines.iter().enumerate() {
                if index > 0 {
                    ui.add_space(1.0);
                }
                theme::math_label(ui, line, theme::mono(12.0, weight), color);
            }
        });
}

fn deviation_sum_text(d: &amino_core::Derivation) -> String {
    let deviations: Vec<String> = d
        .rows
        .iter()
        .map(|row| theme::fmt1(row.deviation))
        .collect();
    format!(
        "{} = {}",
        deviations.join(" + "),
        theme::fmt1(d.deviation_sum)
    )
}

fn formula_row(ui: &mut Ui, acid: &str, substitution: &str, limiting: bool) {
    let fill = if limiting {
        theme::WARNING_BG.resolve()
    } else {
        Color32::TRANSPARENT
    };
    egui::Frame::NONE
        .fill(fill)
        .corner_radius(RADIUS_SM)
        .inner_margin(egui::Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let name = if limiting {
                    format!("{acid} *")
                } else {
                    acid.to_string()
                };
                ui.allocate_ui_with_layout(
                    vec2(160.0, 18.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        let color = if limiting { WARNING } else { TEXT_DIM };
                        ui.add(
                            Label::new(theme::math(
                                &name,
                                theme::ui(12.0, if limiting { 600 } else { 400 }),
                                color,
                            ))
                            .truncate(),
                        );
                    },
                );
                let text = format!("· {substitution}");
                let color = if limiting { WARNING } else { TEXT };
                ui.add(
                    Label::new(theme::math(
                        &text,
                        theme::mono(12.0, if limiting { 500 } else { 400 }),
                        color,
                    ))
                    .truncate(),
                )
                .on_hover_text(&text);
            });
        });
}

// ── радар аминокислот ──────────────────────────────────────────────────────

const RADAR_MAX: f64 = 200.0;
/// Подписи лучей стоят чуть снаружи кольца; наведение на них тоже выбирает луч.
const RADAR_HIT_MARGIN: f32 = 34.0;

fn short_acid(acid: AminoAcid) -> &'static str {
    match acid {
        AminoAcid::Valine => "Вал",
        AminoAcid::Isoleucine => "Иле",
        AminoAcid::Leucine => "Лей",
        AminoAcid::Lysine => "Лиз",
        AminoAcid::MethionineCystine => "Мет+Цис",
        AminoAcid::Threonine => "Тре",
        AminoAcid::Tryptophan => "Три",
        AminoAcid::PhenylalanineTyrosine => "Фен+Тир",
    }
}

fn radar_angle(index: usize) -> f32 {
    -std::f32::consts::FRAC_PI_2 + index as f32 * std::f32::consts::TAU / 8.0
}

fn radar_point(center: Pos2, radius: f32, index: usize, value: f64) -> Pos2 {
    let angle = radar_angle(index);
    let r = radius * (value as f32 / RADAR_MAX as f32).clamp(0.0, 1.0);
    center + vec2(angle.cos(), angle.sin()) * r
}

fn radar_axis_point(center: Pos2, radius: f32, index: usize) -> Pos2 {
    let angle = radar_angle(index);
    center + vec2(angle.cos(), angle.sin()) * radius
}

/// Ближайший луч радара под указателем. Верх — индекс 0, дальше по часовой.
fn radar_hit(center: Pos2, radius: f32, pointer: Pos2) -> Option<usize> {
    let offset = pointer - center;
    let distance = offset.length();
    if distance < 10.0 || distance > radius {
        return None;
    }
    let angle = offset.y.atan2(offset.x) + std::f32::consts::FRAC_PI_2;
    let step = std::f32::consts::TAU / 8.0;
    Some(((angle / step).round() as i32).rem_euclid(8) as usize)
}

fn radar_chart(
    ui: &mut Ui,
    result: &CalcResult,
    selected: &mut Option<usize>,
    hover: &mut Option<usize>,
    glow: f32,
) {
    let width = ui.available_width().max(280.0);
    let height = 264.0;
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let center = rect.center();
    let radius = ((height * 0.5) - 38.0).min((width * 0.5) - 70.0).max(70.0);
    let painter = ui.painter();

    painter.circle_filled(center, radius, theme::with_alpha(TEXT_FAINT.resolve(), 5));
    for ring in [0.25, 0.5, 0.75, 1.0] {
        let points: Vec<Pos2> = (0..8)
            .map(|index| radar_axis_point(center, radius * ring, index))
            .collect();
        painter.add(egui::Shape::closed_line(
            points,
            Stroke::new(
                1.0,
                if ring >= 1.0 {
                    theme::chart_axis()
                } else {
                    theme::chart_grid()
                },
            ),
        ));
    }
    for (ring, label) in [(0.5, "100"), (1.0, "200")] {
        painter.text(
            pos2(center.x + 5.0, center.y - radius * ring),
            Align2::LEFT_CENTER,
            label,
            theme::mono(9.0, 400),
            theme::with_alpha(TEXT_FAINT.resolve(), 120),
        );
    }
    for index in 0..8 {
        painter.line_segment(
            [center, radar_axis_point(center, radius, index)],
            Stroke::new(1.0, theme::chart_grid()),
        );
    }

    let animation = motion::duration(motion::RECALC);
    let mut values = [0.0f64; 8];
    for (index, entry) in result.entries.iter().enumerate() {
        let animated = ui.ctx().animate_value_with_time(
            ui.scope_id().with(("radar-ac-anim", index)),
            entry.ac as f32,
            animation,
        ) as f64;
        values[index] = if (animated - entry.ac).abs() < 0.05 {
            entry.ac
        } else {
            animated
        };
    }
    let points: Vec<Pos2> = values
        .iter()
        .enumerate()
        .map(|(index, value)| radar_point(center, radius, index, *value))
        .collect();

    let pointer = response.hover_pos();
    let hovered =
        pointer.and_then(|position| radar_hit(center, radius + RADAR_HIT_MARGIN, position));
    let clicked = ui.input(|input| input.pointer.primary_clicked()) && response.contains_pointer();
    if clicked {
        if let Some(index) =
            pointer.and_then(|position| radar_hit(center, radius + RADAR_HIT_MARGIN, position))
        {
            *selected = if *selected == Some(index) {
                None
            } else {
                Some(index)
            };
        }
    }
    let active = hovered.or(*selected).filter(|index| *index < 8);

    if let Some(index) = active {
        painter.line_segment(
            [center, radar_axis_point(center, radius, index)],
            Stroke::new(1.4, theme::with_alpha(ACCENT.resolve(), 130)),
        );
    }

    let fill = theme::with_alpha(theme::chart_primary(), 34);
    for index in 0..8 {
        let next = (index + 1) % 8;
        painter.add(egui::Shape::convex_polygon(
            vec![center, points[index], points[next]],
            fill,
            Stroke::NONE,
        ));
    }
    painter.add(egui::Shape::closed_line(
        points.clone(),
        Stroke::new(1.8, theme::chart_primary()),
    ));

    for (index, point) in points.iter().enumerate() {
        let entry = &result.entries[index];
        let active_here = active == Some(index);
        let color = if entry.limiting {
            WARNING.resolve()
        } else if active_here {
            theme::ACCENT_TEXT.resolve()
        } else {
            theme::chart_primary()
        };
        let dot = if active_here { 4.4 } else { 3.1 };
        painter.circle_filled(*point, dot, color);
        if entry.limiting {
            painter.circle_stroke(*point, dot + 2.8, Stroke::new(1.2, WARNING));
            if glow > 0.0 {
                painter.circle_stroke(
                    *point,
                    dot + 2.8 + 5.0 * glow,
                    Stroke::new(
                        1.4,
                        theme::with_alpha(WARNING.resolve(), (110.0 * glow) as u8),
                    ),
                );
            }
        }
    }

    for (index, entry) in result.entries.iter().enumerate() {
        let angle = radar_angle(index);
        let direction = vec2(angle.cos(), angle.sin());
        let outer = radar_axis_point(center, radius + 8.0, index);
        let (align, label_pos) = if direction.x.abs() < 0.2 {
            if direction.y < 0.0 {
                (Align2::CENTER_BOTTOM, outer - vec2(0.0, 1.0))
            } else {
                (Align2::CENTER_TOP, outer + vec2(0.0, 1.0))
            }
        } else if direction.x > 0.0 {
            (Align2::LEFT_CENTER, outer)
        } else {
            (Align2::RIGHT_CENTER, outer)
        };
        let active_here = active == Some(index);
        let color = if entry.limiting {
            WARNING.resolve()
        } else if active_here {
            theme::ACCENT_TEXT.resolve()
        } else {
            TEXT_DIM.resolve()
        };
        painter.text(
            label_pos,
            align,
            short_acid(entry.acid),
            theme::ui(11.5, if active_here { 600 } else { 500 }),
            color,
        );
        let value_pos = if direction.y < -0.7 {
            label_pos - vec2(0.0, 12.0)
        } else {
            label_pos + vec2(0.0, 12.0)
        };
        painter.text(
            value_pos,
            align,
            format!("{} %", theme::fmt1(entry.ac)),
            theme::mono(9.5, 400),
            if active_here {
                theme::ACCENT_TEXT.resolve()
            } else {
                TEXT_FAINT.resolve()
            },
        );
    }

    *hover = hovered;

    if let Some(index) = hovered {
        let entry = &result.entries[index];
        let _ = response.on_hover_text(format!(
            "{}\nA_ni {:.0} мг/100 г\nA_ki {} мг/г\nAC {} %{}",
            entry.acid.name_ru(),
            entry.a_ni,
            theme::fmt1(entry.a_ki),
            theme::fmt1(entry.ac),
            if entry.limiting {
                "\nлимитирующая аминокислота"
            } else {
                ""
            }
        ));
    }
}

// ── спарклайн истории ──────────────────────────────────────────────────────

fn sparkline_y(plot: Rect, value: f64, max: f64) -> f32 {
    let fraction = (value / max.max(1.0)).clamp(0.0, 1.0) as f32;
    plot.bottom() - plot.height() * fraction
}

fn legend_dot(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(7.0, 7.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 3.0, color);
}

fn history_sparkline(ui: &mut Ui, history: &[CalcResult]) -> Option<usize> {
    let count = history.len().min(12);
    if count == 0 {
        return None;
    }
    let chrono: Vec<&CalcResult> = history[..count].iter().rev().collect();
    let mut peak = 100.0f64;
    for entry in &chrono {
        peak = peak.max(entry.kras);
        if !entry.bc_out_of_range() {
            peak = peak.max(entry.bc);
        }
    }
    let y_max = if peak <= 100.0 {
        100.0
    } else {
        (peak / 50.0).ceil() * 50.0
    };

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        legend_dot(ui, theme::chart_primary());
        ui.label(
            RichText::new("КРАС")
                .font(theme::ui(10.0, 500))
                .color(TEXT_FAINT),
        );
        ui.add_space(5.0);
        legend_dot(ui, theme::chart_secondary());
        ui.label(
            RichText::new("БЦ")
                .font(theme::ui(10.0, 500))
                .color(TEXT_FAINT),
        );
    });
    ui.add_space(3.0);

    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 64.0), Sense::hover());
    let plot = Rect::from_min_max(rect.min + vec2(23.0, 5.0), rect.max - vec2(3.0, 7.0));
    let painter = ui.painter();
    for (value, label) in [(0.0, "0".to_string()), (100.0, "100".to_string())] {
        if value > y_max {
            continue;
        }
        let y = sparkline_y(plot, value, y_max);
        painter.line_segment(
            [pos2(plot.left(), y), pos2(plot.right(), y)],
            Stroke::new(1.0, theme::chart_grid()),
        );
        painter.text(
            pos2(plot.left() - 4.0, y),
            Align2::RIGHT_CENTER,
            label,
            theme::mono(8.5, 400),
            TEXT_FAINT.resolve(),
        );
    }

    let x_at = |index: usize| {
        if count == 1 {
            plot.center().x
        } else {
            plot.left() + plot.width() * index as f32 / (count - 1) as f32
        }
    };
    let kras_points: Vec<Pos2> = chrono
        .iter()
        .enumerate()
        .map(|(index, entry)| pos2(x_at(index), sparkline_y(plot, entry.kras, y_max)))
        .collect();

    if kras_points.len() > 1 {
        let area_fill = theme::with_alpha(theme::chart_primary(), 18);
        for index in 0..kras_points.len() - 1 {
            let left = kras_points[index];
            let right = kras_points[index + 1];
            painter.add(egui::Shape::convex_polygon(
                vec![
                    left,
                    right,
                    pos2(right.x, plot.bottom()),
                    pos2(left.x, plot.bottom()),
                ],
                area_fill,
                Stroke::NONE,
            ));
        }
        painter.add(egui::Shape::line(
            kras_points.clone(),
            Stroke::new(1.6, theme::chart_primary()),
        ));
    }

    let mut bc_segment: Vec<Pos2> = Vec::new();
    for (index, entry) in chrono.iter().enumerate() {
        if entry.bc_out_of_range() {
            if bc_segment.len() > 1 {
                painter.add(egui::Shape::line(
                    std::mem::take(&mut bc_segment),
                    Stroke::new(1.4, theme::chart_secondary()),
                ));
            } else {
                bc_segment.clear();
            }
        } else {
            bc_segment.push(pos2(x_at(index), sparkline_y(plot, entry.bc, y_max)));
        }
    }
    if bc_segment.len() > 1 {
        painter.add(egui::Shape::line(
            bc_segment,
            Stroke::new(1.4, theme::chart_secondary()),
        ));
    }

    let hovered = response.hover_pos().and_then(|position| {
        if !plot.expand(4.0).contains(position) {
            return None;
        }
        let visual_index = if count == 1 {
            0
        } else {
            let step = plot.width() / (count - 1) as f32;
            ((position.x - plot.left()) / step)
                .round()
                .clamp(0.0, (count - 1) as f32) as usize
        };
        Some(count - 1 - visual_index)
    });
    let clicked = ui.input(|input| input.pointer.primary_clicked()) && response.contains_pointer();

    for (visual_index, entry) in chrono.iter().enumerate() {
        let point = kras_points[visual_index];
        let latest = visual_index + 1 == count;
        painter.circle_filled(
            point,
            if latest { 3.2 } else { 2.1 },
            theme::chart_primary(),
        );
        if !entry.bc_out_of_range() {
            painter.circle_filled(
                pos2(point.x, sparkline_y(plot, entry.bc, y_max)),
                if latest { 3.0 } else { 1.9 },
                theme::chart_secondary(),
            );
        }
    }

    if let Some(index) = hovered {
        let x = x_at(count - 1 - index);
        painter.line_segment(
            [pos2(x, plot.top()), pos2(x, plot.bottom())],
            Stroke::new(1.0, theme::with_alpha(TEXT_FAINT.resolve(), 70)),
        );
        let entry = &history[index];
        painter.circle_filled(
            pos2(x, sparkline_y(plot, entry.kras, y_max)),
            4.0,
            theme::chart_primary(),
        );
        if !entry.bc_out_of_range() {
            painter.circle_filled(
                pos2(x, sparkline_y(plot, entry.bc, y_max)),
                3.6,
                theme::chart_secondary(),
            );
        }
        let name = if entry.input.name.trim().is_empty() {
            "Без названия"
        } else {
            entry.input.name.trim()
        };
        let bc = if entry.bc_out_of_range() {
            "нет".to_string()
        } else {
            format!("{} %", theme::fmt1(entry.bc))
        };
        let _ = response.on_hover_text(format!(
            "{name}\nКРАС {} % · БЦ {bc}\nЛимит: {}\nщелчок — восстановить расчёт",
            theme::fmt1(entry.kras),
            entry.limiting.name_ru()
        ));
    }

    if clicked {
        hovered
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state_with_pea() -> AminoState {
        let mut state = AminoState::new();
        state.load_preset(0);
        state
    }

    #[test]
    fn pea_preset_matches_golden() {
        let state = state_with_pea();
        let result = state.result.expect("горох считается");
        assert!((result.kras - 50.9).abs() <= 0.1);
        assert!((result.bc - 49.1).abs() <= 0.1);
    }

    #[test]
    fn deviation_sum_line_matches_pea_golden() {
        let state = state_with_pea();
        let d = derivation(state.result.as_ref().expect("горох считается"));
        assert_eq!(
            deviation_sum_text(&d),
            "35,1 + 69,5 + 51,6 + 74,1 + 0,0 + 39,0 + 63,4 + 74,8 = 407,5"
        );
    }

    #[test]
    fn invalid_value_clears_result() {
        let mut state = state_with_pea();
        state.mb = "abc".into();
        state.recalc();
        assert!(
            state.result.is_none(),
            "устаревший результат не должен оставаться"
        );
        assert!(state.banner.is_some());
    }

    #[test]
    fn workspace_document_roundtrip_clears_dirty() {
        let mut state = state_with_pea();
        let document = state.document().expect("документ собирается");
        let mut restored = AminoState::new();
        restored
            .apply_document(&document)
            .expect("документ загружается");
        assert_eq!(restored.title(), "Горох");
        assert!(!restored.is_dirty());
        let again = restored.document().expect("документ собирается повторно");
        assert_eq!(again, document);
    }

    #[test]
    fn comma_decimal_is_accepted() {
        let mut state = state_with_pea();
        state.mb = "20,5".into();
        state.recalc();
        assert!(state.result.is_some());
    }

    #[test]
    fn negative_amount_is_rejected() {
        let mut state = state_with_pea();
        state.amounts[3] = "-1".into();
        state.recalc();
        assert!(state.result.is_none());
        assert!(state.errors.amounts[3].is_some());
    }

    #[test]
    fn history_dedupes_repeats() {
        let mut state = state_with_pea();
        let length = state.history.len();
        state.recalc();
        assert_eq!(state.history.len(), length);
    }

    #[test]
    fn live_recalc_does_not_write_history() {
        let mut state = state_with_pea();
        let length = state.history.len();
        state.amounts[0] = "1111".into();
        state.recalc_live();
        assert!(state.result.is_some());
        assert_eq!(state.history.len(), length);
    }

    #[test]
    fn explicit_recalc_writes_history() {
        let mut state = state_with_pea();
        let length = state.history.len();
        state.amounts[0] = "1111".into();
        state.recalc();
        assert!(state.result.is_some());
        assert_eq!(state.history.len(), length + 1);
    }

    #[test]
    fn restored_preset_keeps_exact_values() {
        let mut state = state_with_pea();
        state.load_preset(4);
        state.load_preset(0);
        assert_eq!(state.mb, "20,5");
        assert_eq!(state.amounts[0], "1010");
    }

    #[test]
    fn radar_geometry_uses_percent_scale() {
        let center = pos2(200.0, 200.0);
        let full = radar_point(center, 100.0, 0, 200.0);
        assert!((full.x - center.x).abs() < 0.01);
        assert!((full.y - 100.0).abs() < 0.01);

        let half = radar_point(center, 100.0, 0, 100.0);
        assert!((half.y - 150.0).abs() < 0.01);

        let zero = radar_point(center, 100.0, 3, 0.0);
        assert!((zero.x - center.x).abs() < 0.01);
        assert!((zero.y - center.y).abs() < 0.01);

        let clamped = radar_point(center, 100.0, 0, 400.0);
        assert!((clamped.y - 100.0).abs() < 0.01);
    }

    #[test]
    fn radar_hit_is_clockwise_from_top() {
        let center = pos2(100.0, 100.0);
        assert_eq!(radar_hit(center, 100.0, pos2(100.0, 0.0)), Some(0));
        assert_eq!(radar_hit(center, 100.0, pos2(200.0, 100.0)), Some(2));
        assert_eq!(radar_hit(center, 100.0, pos2(100.0, 200.0)), Some(4));
        assert_eq!(radar_hit(center, 100.0, pos2(0.0, 100.0)), Some(6));
        assert_eq!(radar_hit(center, 100.0, center), None);
        assert_eq!(radar_hit(center, 100.0, pos2(300.0, 100.0)), None);
    }

    #[test]
    fn sparkline_scale_places_zero_at_bottom() {
        let plot = Rect::from_min_max(pos2(0.0, 0.0), pos2(100.0, 50.0));
        assert!((sparkline_y(plot, 0.0, 100.0) - 50.0).abs() < 0.01);
        assert!((sparkline_y(plot, 50.0, 100.0) - 25.0).abs() < 0.01);
        assert!((sparkline_y(plot, 100.0, 100.0) - 0.0).abs() < 0.01);
        assert!((sparkline_y(plot, 300.0, 100.0) - 0.0).abs() < 0.01);
    }
}
