//! Модель расчёта BreadCalc: параметры, формулы, проверка и вычисление.
//! Порт `engine/model.go`. Не зависит от GUI.

use std::collections::{HashMap, HashSet};
use std::fmt;

use crate::expr::{self, Expr};

/// Настраиваемый числовой параметр (норма, влажность и т. п.).
#[derive(Clone, Debug, PartialEq)]
pub struct Param {
    pub id: String,
    pub title: String,
    pub unit: String,
    pub note: String,
    /// Значение по умолчанию.
    pub value: f64,
}

/// Формула расчёта.
#[derive(Clone, Debug, PartialEq)]
pub struct Formula {
    pub id: String,
    pub title: String,
    pub unit: String,
    pub expr: String,
    /// Исходное обозначение формулы, если оно задано.
    pub reference: String,
    /// Если задана, формула считается только при включённой группе.
    pub group: String,
    /// Итоговый результат: выделяется в отчёте.
    pub is_final: bool,
}

/// Набор параметров и формул.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Model {
    pub params: Vec<Param>,
    pub formulas: Vec<Formula>,
}

/// Системная переменная, которую задаёт рецептура.
pub struct SystemVar {
    pub id: &'static str,
    pub title: &'static str,
}

pub const SYSTEM_VARS: [SystemVar; 3] = [
    SystemVar { id: "Mc", title: "суммарная масса сырья, кг" },
    SystemVar { id: "SumMW", title: "сумма «масса × влажность» по сырью" },
    SystemVar { id: "Cnt", title: "количество видов сырья" },
];

/// Найденная при проверке ошибка.
#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    /// "param" или "formula".
    pub kind: &'static str,
    pub id: String,
    pub message: String,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.id.is_empty() {
            f.write_str(&self.message)
        } else {
            write!(f, "«{}»: {}", self.id, self.message)
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    System,
    Param,
    Formula,
}

impl Model {
    pub fn find_param(&self, id: &str) -> Option<usize> {
        self.params.iter().position(|p| p.id == id)
    }

    pub fn find_formula(&self, id: &str) -> Option<usize> {
        self.formulas.iter().position(|f| f.id == id)
    }

    /// Копия модели с добавленной или заменённой формулой.
    pub fn with_formula(&self, f: Formula, old_id: &str) -> Model {
        let mut c = self.clone();
        if let Some(i) = c.find_formula(old_id) {
            c.formulas[i] = f;
        } else {
            c.formulas.push(f);
        }
        c
    }

    pub fn with_param(&self, p: Param, old_id: &str) -> Model {
        let mut c = self.clone();
        if let Some(i) = c.find_param(old_id) {
            c.params[i] = p;
        } else {
            c.params.push(p);
        }
        c
    }

    pub fn without_formula(&self, id: &str) -> Model {
        let mut c = self.clone();
        if let Some(i) = c.find_formula(id) {
            c.formulas.remove(i);
        }
        c
    }

    pub fn without_param(&self, id: &str) -> Model {
        let mut c = self.clone();
        if let Some(i) = c.find_param(id) {
            c.params.remove(i);
        }
        c
    }

    /// Имена формул, в выражениях которых встречается `id`.
    pub fn used_by(&self, id: &str) -> Vec<String> {
        let mut out = Vec::new();
        for f in &self.formulas {
            if f.id == id {
                continue;
            }
            let Ok(e) = Expr::parse(&f.expr) else { continue };
            if e.idents().iter().any(|n| n == id) {
                out.push(f.id.clone());
            }
        }
        out
    }

    /// Названия групп в порядке первого появления.
    pub fn groups(&self) -> Vec<String> {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for f in &self.formulas {
            if !f.group.is_empty() && seen.insert(f.group.clone()) {
                out.push(f.group.clone());
            }
        }
        out
    }

    /// Проверяет модель целиком. Пустой результат — модель корректна.
    pub fn validate(&self) -> Vec<Problem> {
        self.analyze().problems
    }

    fn analyze(&self) -> Analysis {
        let mut a = Analysis {
            exprs: vec![None; self.formulas.len()],
            problems: Vec::new(),
            order: Vec::new(),
        };

        let mut kind: HashMap<String, Kind> = HashMap::new();
        for v in SYSTEM_VARS {
            kind.insert(v.id.to_string(), Kind::System);
        }
        for p in &self.params {
            if let Err(msg) = valid_id(&p.id) {
                a.problems.push(Problem { kind: "param", id: p.id.clone(), message: msg });
                continue;
            }
            if kind.contains_key(&p.id) {
                a.problems.push(Problem {
                    kind: "param",
                    id: p.id.clone(),
                    message: "это имя уже используется".into(),
                });
                continue;
            }
            kind.insert(p.id.clone(), Kind::Param);
            if !p.value.is_finite() {
                a.problems.push(Problem {
                    kind: "param",
                    id: p.id.clone(),
                    message: "значение должно быть конечным числом".into(),
                });
            }
        }

        let mut valid = vec![false; self.formulas.len()];
        for (i, f) in self.formulas.iter().enumerate() {
            if let Err(msg) = valid_id(&f.id) {
                a.problems.push(Problem { kind: "formula", id: f.id.clone(), message: msg });
                continue;
            }
            if kind.contains_key(&f.id) {
                a.problems.push(Problem {
                    kind: "formula",
                    id: f.id.clone(),
                    message: "это имя уже используется".into(),
                });
                continue;
            }
            kind.insert(f.id.clone(), Kind::Formula);
            valid[i] = true;
        }

        let mut cands: Vec<String> = kind.keys().cloned().collect();
        cands.sort();

        let mut deps: Vec<Vec<usize>> = vec![Vec::new(); self.formulas.len()];
        for (i, f) in self.formulas.iter().enumerate() {
            if !valid[i] {
                continue;
            }
            let e = match Expr::parse(&f.expr) {
                Ok(e) => e,
                Err(err) => {
                    a.problems.push(Problem {
                        kind: "formula",
                        id: f.id.clone(),
                        message: err.to_string(),
                    });
                    continue;
                }
            };
            let mut seen: HashSet<usize> = HashSet::new();
            for name in e.idents() {
                let Some(&k) = kind.get(&name) else {
                    let mut msg = format!("неизвестное имя «{name}»");
                    if let Some(s) = suggest(&name, &cands) {
                        msg.push_str(&format!(". Возможно, имелось в виду «{s}»"));
                    }
                    a.problems.push(Problem { kind: "formula", id: f.id.clone(), message: msg });
                    continue;
                };
                if k != Kind::Formula {
                    continue;
                }
                let j = self.find_formula(&name).expect("kind=formula ⇒ формула есть");
                if j == i {
                    a.problems.push(Problem {
                        kind: "formula",
                        id: f.id.clone(),
                        message: "формула ссылается сама на себя".into(),
                    });
                    continue;
                }
                let target = &self.formulas[j];
                if !target.group.is_empty() && target.group != f.group {
                    a.problems.push(Problem {
                        kind: "formula",
                        id: f.id.clone(),
                        message: format!(
                            "«{}» входит в группу «{}» и недоступна вне этой группы",
                            name, target.group
                        ),
                    });
                    continue;
                }
                if seen.insert(j) {
                    deps[i].push(j);
                }
            }
            a.exprs[i] = Some(e);
        }

        // порядок вычисления: устойчивая топологическая сортировка;
        // после каждого шага начинаем с наименьшего индекса
        let mut done: Vec<bool> = a.exprs.iter().map(|e| e.is_none()).collect();
        loop {
            let mut progress = false;
            for i in 0..self.formulas.len() {
                if done[i] {
                    continue;
                }
                if deps[i].iter().all(|&j| done[j]) {
                    done[i] = true;
                    a.order.push(i);
                    progress = true;
                    break;
                }
            }
            if !progress {
                break;
            }
        }

        // остались неупорядоченные формулы: ищем цикл
        let in_order: HashSet<usize> = a.order.iter().copied().collect();
        let rest: Vec<usize> = (0..self.formulas.len())
            .filter(|&i| a.exprs[i].is_some() && !in_order.contains(&i))
            .collect();
        if !rest.is_empty() {
            let in_rest: HashSet<usize> = rest.iter().copied().collect();
            let mut cur = rest[0];
            let mut path: Vec<usize> = Vec::new();
            let mut pos: HashMap<usize, usize> = HashMap::new();
            loop {
                if let Some(&p) = pos.get(&cur) {
                    path = path[p..].to_vec();
                    break;
                }
                pos.insert(cur, path.len());
                path.push(cur);
                match deps[cur].iter().find(|j| in_rest.contains(j)) {
                    Some(&next) => cur = next,
                    None => break,
                }
            }
            if path.is_empty() {
                path = vec![rest[0]];
            }
            let mut names: Vec<String> =
                path.iter().map(|&i| self.formulas[i].id.clone()).collect();
            names.push(names[0].clone());
            a.problems.push(Problem {
                kind: "formula",
                id: self.formulas[path[0]].id.clone(),
                message: format!("циклическая зависимость: {}", names.join(" → ")),
            });
            a.order.clear(); // с циклом считать нельзя
        }

        a
    }

    /// Проверяет модель и считает формулы в порядке зависимостей.
    pub fn calculate(&self, input: &Inputs) -> Result<CalcResult, String> {
        let a = self.analyze();
        if !a.problems.is_empty() {
            let mut msg = a.problems[0].to_string();
            let n = a.problems.len() - 1;
            if n > 0 {
                msg.push_str(&format!(" (и ещё ошибок: {n})"));
            }
            return Err(format!("в модели есть ошибки: {msg}"));
        }

        let mut vars: HashMap<String, f64> = HashMap::new();
        vars.insert("Mc".into(), input.mc);
        vars.insert("SumMW".into(), input.sum_mw);
        vars.insert("Cnt".into(), input.cnt as f64);
        for p in &self.params {
            let v = input.params.get(&p.id).copied().unwrap_or(p.value);
            vars.insert(p.id.clone(), v);
        }

        let mut steps = Vec::new();
        for &i in &a.order {
            let f = &self.formulas[i];
            if !f.group.is_empty() && !input.groups.get(&f.group).copied().unwrap_or(false) {
                continue;
            }
            let e = a.exprs[i].as_ref().expect("упорядоченные формулы разобраны");
            let v = e
                .eval(&vars)
                .map_err(|err| format!("формула «{}»: {err} (подстановка: {})", f.id, e.substitute(&vars)))?;
            vars.insert(f.id.clone(), v);
            steps.push(Step {
                formula: f.clone(),
                expanded: e.substitute(&vars),
                value: v,
            });
        }
        Ok(CalcResult { steps, vars })
    }
}

struct Analysis {
    exprs: Vec<Option<Expr>>,
    problems: Vec<Problem>,
    order: Vec<usize>,
}

/// Исходные данные расчёта.
#[derive(Clone, Debug, Default)]
pub struct Inputs {
    pub mc: f64,
    pub sum_mw: f64,
    pub cnt: usize,
    /// Значения параметров; отсутствующие берутся по умолчанию.
    pub params: HashMap<String, f64>,
    /// Включённые группы формул.
    pub groups: HashMap<String, bool>,
}

/// Один вычисленный шаг.
#[derive(Clone, Debug)]
pub struct Step {
    pub formula: Formula,
    /// Выражение с подставленными числами.
    pub expanded: String,
    pub value: f64,
}

/// Результат расчёта.
#[derive(Clone, Debug)]
pub struct CalcResult {
    pub steps: Vec<Step>,
    pub vars: HashMap<String, f64>,
}

impl CalcResult {
    /// Значение вычисленной формулы.
    pub fn value(&self, id: &str) -> Option<f64> {
        self.steps
            .iter()
            .find(|s| s.formula.id == id)
            .map(|s| s.value)
    }
}

/// Проверяет, что имя можно использовать в выражениях.
pub fn valid_id(id: &str) -> Result<(), String> {
    if id.is_empty() {
        return Err("имя не может быть пустым".into());
    }
    let mut chars = id.chars();
    let first = chars.next().unwrap();
    if !first.is_alphabetic() && first != '_' {
        return Err("имя должно начинаться с буквы или «_»".into());
    }
    for c in id.chars() {
        if !c.is_alphabetic() && !c.is_numeric() && c != '_' {
            return Err(format!(
                "недопустимый символ «{c}» в имени (разрешены буквы, цифры и «_», без пробелов)"
            ));
        }
    }
    if SYSTEM_VARS.iter().any(|v| v.id == id) {
        return Err("имя зарезервировано программой".into());
    }
    if expr::is_function_name(id) {
        return Err("имя совпадает с функцией".into());
    }
    Ok(())
}

fn levenshtein(a: &[char], b: &[char]) -> usize {
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0; b.len() + 1];
    for i in 1..=a.len() {
        cur[0] = i;
        for j in 1..=b.len() {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

fn suggest(name: &str, cands: &[String]) -> Option<String> {
    let ln: Vec<char> = name.to_lowercase().chars().collect();
    let mut best: Option<&String> = None;
    let mut best_dist = usize::MAX;
    for c in cands {
        let d = levenshtein(&ln, &c.to_lowercase().chars().collect::<Vec<_>>());
        if d < best_dist {
            best_dist = d;
            best = Some(c);
        }
    }
    match best {
        Some(b) if best_dist <= 2 && best_dist < ln.len() => Some(b.clone()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store;

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    fn has(ps: &[Problem], id: &str, frag: &str) -> bool {
        ps.iter().any(|p| p.id == id && p.message.contains(frag))
    }

    #[test]
    fn default_model_valid() {
        assert!(store::default_model().validate().is_empty());
    }

    struct Golden {
        name: &'static str,
        mc: f64,
        summw: f64,
        cnt: usize,
        wt: f64,
        wm: f64,
        rz: f64,
        wcp: f64,
        bt: f64,
        losses: f64,
        bres: f64,
        suh: f64,
    }

    /// Эталон исходного Python-скрипта TEST.py (см. engine_test.go).
    #[rustfmt::skip]
    const GOLDENS: [Golden; 5] = [
        Golden { name: "Злаковик", mc: 119.0, summw: 1434.0, cnt: 9, wt: 47.5, wm: 14.5, rz: 0.0,
                 wcp: 12.050420168067227, bt: 199.35238095238094, losses: 31.214692352765688,
                 bres: 168.13768859961525, suh: 117.69638201973066 },
        Golden { name: "Томатная паста", mc: 134.0, summw: 2581.8, cnt: 10, wt: 47.5, wm: 14.5, rz: 0.0,
                 wcp: 19.26716417910448, bt: 206.06095238095236, losses: 32.26380652031423,
                 bres: 173.79714586063812, suh: 121.65800210244667 },
        Golden { name: "Лепёшка майская", mc: 125.17, summw: 1826.41, cnt: 5, wt: 36.5, wm: 13.0, rz: 0.6,
                 wcp: 14.591435647519374, bt: 168.35574803149606, losses: 26.55222105095487,
                 bres: 141.8035269805412, suh: 99.26246888637883 },
        Golden { name: "Лепёшка зерновая", mc: 125.17, summw: 1766.41, cnt: 6, wt: 37.5, wm: 13.0, rz: 0.6,
                 wcp: 14.112087560917153, bt: 172.00943999999998, losses: 27.13514718284433,
                 bres: 144.87429281715566, suh: 101.41200497200896 },
        Golden { name: "Лепёшка облепиховая", mc: 128.17, summw: 1838.41, cnt: 6, wt: 36.5, wm: 13.0, rz: 0.6,
                 wcp: 14.343528126706719, bt: 172.89118110236217, losses: 27.260503752444972,
                 bres: 145.6306773499172, suh: 101.94147414494203 },
    ];

    #[test]
    fn golden_against_test_py() {
        let m = store::default_model();
        for g in GOLDENS {
            let mut params = HashMap::new();
            params.insert("Wt".to_string(), g.wt);
            params.insert("Wm".to_string(), g.wm);
            params.insert("GRazd".to_string(), g.rz);
            let mut groups = HashMap::new();
            groups.insert("Сухарики".to_string(), true);
            let input = Inputs { mc: g.mc, sum_mw: g.summw, cnt: g.cnt, params, groups };
            let res = m.calculate(&input).unwrap_or_else(|e| panic!("{}: {e}", g.name));
            for (id, want) in [
                ("Wcp", g.wcp),
                ("Bt", g.bt),
                ("Losses", g.losses),
                ("Bres", g.bres),
                ("SuhYield", g.suh),
            ] {
                let got = res.value(id).unwrap_or_else(|| panic!("{}: нет {id}", g.name));
                assert!(near(got, want), "{}: {id} = {got}, эталон {want}", g.name);
            }
            // без группы «Сухарики» этих шагов быть не должно
            let mut off = input.clone();
            off.groups.clear();
            let res = m.calculate(&off).unwrap();
            assert!(res.value("SuhYield").is_none(), "{}: сухарики посчитаны", g.name);
        }
    }

    #[test]
    fn typo_suggestion() {
        let m = store::default_model().with_formula(
            Formula {
                id: "X".into(),
                expr: "Wtt * 2".into(),
                unit: "%".into(),
                title: String::new(),
                reference: String::new(),
                group: String::new(),
                is_final: false,
            },
            "",
        );
        let ps = m.validate();
        assert!(has(&ps, "X", "неизвестное имя «Wtt»"));
        assert!(has(&ps, "X", "«Wt»"));
    }

    #[test]
    fn case_typo_suggestion() {
        let m = store::default_model().with_formula(
            Formula {
                id: "X".into(),
                expr: "gup + 1".into(),
                unit: String::new(),
                title: String::new(),
                reference: String::new(),
                group: String::new(),
                is_final: false,
            },
            "",
        );
        assert!(has(&m.validate(), "X", "«GUp»"));
    }

    #[test]
    fn cycles_and_self_reference() {
        let m = Model {
            formulas: vec![
                Formula { id: "A".into(), expr: "B + 1".into(), ..blank_formula() },
                Formula { id: "B".into(), expr: "C + 1".into(), ..blank_formula() },
                Formula { id: "C".into(), expr: "A + 1".into(), ..blank_formula() },
            ],
            ..Default::default()
        };
        assert!(has(&m.validate(), "A", "циклическая"));
        let self_ref = Model {
            formulas: vec![Formula { id: "A".into(), expr: "A + 1".into(), ..blank_formula() }],
            ..Default::default()
        };
        assert!(has(&self_ref.validate(), "A", "сама на себя"));
    }

    #[test]
    fn names_and_duplicates() {
        let m = Model {
            params: vec![
                Param { id: "p".into(), value: 1.0, ..blank_param() },
                Param { id: "p".into(), value: 2.0, ..blank_param() },
                Param { id: "Mc".into(), value: 1.0, ..blank_param() },
                Param { id: "bad name".into(), value: 1.0, ..blank_param() },
                Param { id: "9x".into(), value: 1.0, ..blank_param() },
            ],
            formulas: vec![
                Formula { id: "p".into(), expr: "1".into(), ..blank_formula() },
                Formula { id: "max".into(), expr: "1".into(), ..blank_formula() },
            ],
        };
        let ps = m.validate();
        for (id, frag) in [
            ("p", "уже используется"),
            ("Mc", "зарезервировано"),
            ("bad name", "недопустимый символ"),
            ("9x", "начинаться"),
            ("max", "функци"),
        ] {
            assert!(has(&ps, id, frag), "нет проблемы {id}/{frag}: {ps:?}");
        }
    }

    #[test]
    fn group_rule() {
        let m = Model {
            formulas: vec![
                Formula { id: "G".into(), expr: "1".into(), group: "Сухарики".into(), ..blank_formula() },
                Formula { id: "Out".into(), expr: "G + 1".into(), ..blank_formula() },
                Formula { id: "In".into(), expr: "G + 1".into(), group: "Сухарики".into(), ..blank_formula() },
            ],
            ..Default::default()
        };
        let ps = m.validate();
        assert!(has(&ps, "Out", "входит в группу"));
        assert!(!has(&ps, "In", "группу"));
    }

    #[test]
    fn order_independent_and_topo() {
        let m = Model {
            params: vec![Param { id: "k".into(), value: 3.0, ..blank_param() }],
            formulas: vec![
                Formula { id: "C".into(), expr: "B * 2".into(), ..blank_formula() },
                Formula { id: "B".into(), expr: "A + k".into(), ..blank_formula() },
                Formula { id: "A".into(), expr: "Mc".into(), ..blank_formula() },
            ],
        };
        let res = m.calculate(&Inputs { mc: 5.0, ..Default::default() }).unwrap();
        assert!(near(res.value("C").unwrap(), 16.0));
        assert_eq!(res.steps[0].formula.id, "A");
    }

    #[test]
    fn runtime_error_mentions_formula() {
        let m = Model {
            formulas: vec![Formula { id: "D".into(), expr: "10 / (Mc - 5)".into(), ..blank_formula() }],
            ..Default::default()
        };
        let err = m.calculate(&Inputs { mc: 5.0, ..Default::default() }).unwrap_err();
        assert!(err.contains("«D»") && err.contains("деление на ноль"), "{err}");
    }

    #[test]
    fn custom_param_and_formula() {
        let m = store::default_model()
            .with_param(Param { id: "Kz".into(), title: "Коэффициент запаса".into(), value: 1.05, ..blank_param() }, "")
            .with_formula(
                Formula {
                    id: "Plan".into(),
                    expr: "Bres * Kz".into(),
                    unit: "кг".into(),
                    is_final: true,
                    ..blank_formula()
                },
                "",
            );
        let g = &GOLDENS[0];
        let input = Inputs {
            mc: g.mc,
            sum_mw: g.summw,
            cnt: g.cnt,
            params: HashMap::from([("Kz".to_string(), 2.0)]),
            groups: HashMap::new(),
        };
        let res = m.calculate(&input).unwrap();
        assert!(near(res.value("Plan").unwrap(), g.bres * 2.0));
    }

    #[test]
    fn used_by_and_removal() {
        let m = store::default_model();
        assert_eq!(m.used_by("GUp"), vec!["Zup".to_string()]);
        assert!(has(&m.without_param("GUp").validate(), "Zup", "неизвестное имя"));
    }

    fn blank_param() -> Param {
        Param { id: String::new(), title: String::new(), unit: String::new(), note: String::new(), value: 0.0 }
    }

    fn blank_formula() -> Formula {
        Formula {
            id: String::new(),
            title: String::new(),
            unit: String::new(),
            expr: String::new(),
            reference: String::new(),
            group: String::new(),
            is_final: false,
        }
    }
}
