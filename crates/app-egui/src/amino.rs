//! Экран «КРАС и БЦ» на egui.
//!
//! Состояние и вычисления отделены от отрисовки. Таблица скоров рисуется по
//! явной сетке координат: подписи, числа и шкалы не зависят от переносов.

use std::path::PathBuf;
use std::time::Instant;

use amino_core::{calculate, format_report, presets, AminoAcid, CalcResult, Input, Preset, ALL_AC};
use eframe::egui::scroll_area::ScrollBarVisibility;
use eframe::egui::{self, vec2, Align2, Color32, Label, RichText, Sense, TextEdit, Ui};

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

        theme::section_title(ui, "Примеры состава");
        ui.add_space(4.0);
        let mut load_preset = None;
        let preset_rows: Vec<(String, String)> = self
            .presets
            .iter()
            .map(|preset| (preset.name.to_string(), preset.note.to_string()))
            .collect();
        for (index, (name, note)) in preset_rows.iter().enumerate() {
            let width = ui.available_width();
            if theme::choice(ui, width, name, note, self.active_preset == Some(index)).clicked() {
                load_preset = Some(index);
            }
            ui.add_space(2.0);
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
            let width = ui.available_width();
            ui.horizontal(|ui| {
                let choice_width = (width - 28.0).max(100.0);
                if theme::choice(ui, choice_width, name, note, false).clicked() {
                    load_user = Some(index);
                }
                if theme::remove_icon(ui).clicked() {
                    remove_user = Some(index);
                }
            });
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
        let mut restore = None;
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
            let result = self.history[index].clone();
            self.load_result(&result);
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
                        ui.label(
                            RichText::new(format!(
                                "КРАС {} %. Наибольший скор: {} ({} %). Шкала 0-200 %. \
                                 Проверьте A_ni и содержание белка: возможно, лишний ноль.",
                                theme::fmt1(result.kras),
                                outlier.acid.name_ru(),
                                theme::fmt1(outlier.ac),
                            ))
                            .font(theme::ui(12.0, 400))
                            .color(TEXT_DIM),
                        );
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
                ui.label(
                    RichText::new(format!(
                        "Лимитирующая аминокислота: {}, AC {} %",
                        result.limiting.name_ru(),
                        theme::fmt1(result.ac_min)
                    ))
                    .font(theme::ui(13.0, 600))
                    .color(WARNING),
                );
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
        theme::card_compact(ui, |ui| {
            ui.set_width(ui.available_width());
            theme::section_title(ui, "Пошаговая таблица скоров");
            ui.add_space(4.0);
            egui::ScrollArea::horizontal()
                .id_salt("amino-table-scroll")
                .auto_shrink([false, true])
                .show(ui, |ui| scores_table(ui, &result, glow));
        });
    }
}

// ── элементы ───────────────────────────────────────────────────────────────

fn field_caption(ui: &mut Ui, label: &str, error: Option<&'static str>) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.add(
            Label::new(
                RichText::new(label)
                    .font(theme::ui(11.5, 400))
                    .color(TEXT_FAINT),
            )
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
        theme::paint_line(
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
}
