//! Разбор и вычисление формул BreadCalc.
//!
//! Порт `engine/expr.go`: числа с десятичной точкой (или запятой в числе),
//! имена (включая кириллицу), `+ - * / ^`, сравнения, функции
//! `abs sqrt ln exp pow min max round floor ceil` и ленивый `if`.
//! Подстановка чисел в исходный текст для отчёта сохраняет написание
//! пользователя.

use std::fmt;

/// Ошибка разбора выражения. `pos` — номер символа с нуля.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxError {
    pub pos: usize,
    pub msg: String,
}

impl fmt::Display for SyntaxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "символ {}: {}", self.pos + 1, self.msg)
    }
}

impl std::error::Error for SyntaxError {}

/// Типографские знаки из методичек → обычные.
fn norm_char(c: char) -> char {
    match c {
        '−' | '–' | '—' => '-',
        '×' | '·' | '⋅' => '*',
        '÷' => '/',
        other => other,
    }
}

#[derive(Clone, Debug, PartialEq)]
enum TokKind {
    Num,
    Ident,
    Op,
    LParen,
    RParen,
    Comma,
    Eof,
}

#[derive(Clone, Debug)]
struct Token {
    kind: TokKind,
    text: String,
    num: f64,
    start: usize,
    end: usize,
}

fn is_digit(c: char) -> bool {
    c.is_ascii_digit()
}

fn lex(src: &[char]) -> Result<Vec<Token>, SyntaxError> {
    let mut toks = Vec::new();
    let mut i = 0;
    while i < src.len() {
        let c = norm_char(src[i]);
        if c.is_whitespace() {
            i += 1;
        } else if is_digit(c)
            || (c == '.' && i + 1 < src.len() && is_digit(src[i + 1]))
        {
            let start = i;
            while i < src.len() && is_digit(src[i]) {
                i += 1;
            }
            if i < src.len() && src[i] == '.' {
                i += 1;
                while i < src.len() && is_digit(src[i]) {
                    i += 1;
                }
            }
            let text: String = src[start..i].iter().collect();
            let v: f64 = text
                .parse()
                .map_err(|_| SyntaxError { pos: start, msg: format!("некорректное число «{text}»") })?;
            if i < src.len() && (src[i].is_alphabetic() || src[i] == '_') {
                return Err(SyntaxError {
                    pos: i,
                    msg: "после числа нужен знак операции (например *), а не буква".into(),
                });
            }
            toks.push(Token { kind: TokKind::Num, text, num: v, start, end: i });
        } else if c.is_alphabetic() || c == '_' {
            let start = i;
            while i < src.len()
                && (src[i].is_alphabetic() || src[i].is_numeric() || src[i] == '_')
            {
                i += 1;
            }
            let text: String = src[start..i].iter().collect();
            toks.push(Token { kind: TokKind::Ident, text, num: 0.0, start, end: i });
        } else if c == '(' {
            toks.push(Token { kind: TokKind::LParen, text: "(".into(), num: 0.0, start: i, end: i + 1 });
            i += 1;
        } else if c == ')' {
            toks.push(Token { kind: TokKind::RParen, text: ")".into(), num: 0.0, start: i, end: i + 1 });
            i += 1;
        } else if c == ',' || c == ';' {
            toks.push(Token { kind: TokKind::Comma, text: c.to_string(), num: 0.0, start: i, end: i + 1 });
            i += 1;
        } else if "+-*/^".contains(c) {
            toks.push(Token { kind: TokKind::Op, text: c.to_string(), num: 0.0, start: i, end: i + 1 });
            i += 1;
        } else if "<>!=".contains(c) {
            let start = i;
            let mut text = c.to_string();
            i += 1;
            if i < src.len() && src[i] == '=' {
                text.push('=');
                i += 1;
            }
            match text.as_str() {
                "<" | "<=" | ">" | ">=" | "==" | "!=" => {
                    toks.push(Token { kind: TokKind::Op, text, num: 0.0, start, end: i });
                }
                "=" => {
                    return Err(SyntaxError {
                        pos: start,
                        msg: "для сравнения используйте «==»; знак «=» в выражении не нужен".into(),
                    });
                }
                _ => {
                    return Err(SyntaxError {
                        pos: start,
                        msg: format!("неизвестный оператор «{text}»"),
                    });
                }
            }
        } else if c == '%' {
            return Err(SyntaxError {
                pos: i,
                msg: "знак «%» не поддерживается: вместо 5% пишите 5/100".into(),
            });
        } else if "[]{}".contains(c) {
            return Err(SyntaxError {
                pos: i,
                msg: "для группировки используйте только круглые скобки".into(),
            });
        } else {
            return Err(SyntaxError {
                pos: i,
                msg: format!("недопустимый символ «{}»", src[i]),
            });
        }
    }
    toks.push(Token {
        kind: TokKind::Eof,
        text: String::new(),
        num: 0.0,
        start: src.len(),
        end: src.len(),
    });
    Ok(toks)
}

// ───────────────────────────── функции ─────────────────────────────

fn func_names() -> [&'static str; 11] {
    ["abs", "ceil", "exp", "floor", "if", "ln", "max", "min", "pow", "round", "sqrt"]
}

/// Имя занято функцией языка формул (для проверки имён пользователя).
pub fn is_function_name(name: &str) -> bool {
    arity(name).is_some()
}

fn arity(name: &str) -> Option<(usize, Option<usize>)> {
    match name {
        "abs" | "ceil" | "exp" | "floor" | "ln" | "sqrt" => Some((1, Some(1))),
        "pow" => Some((2, Some(2))),
        "min" | "max" => Some((2, None)),
        "round" => Some((1, Some(2))),
        "if" => Some((3, Some(3))),
        _ => None,
    }
}

fn arity_text(min: usize, max: Option<usize>) -> String {
    match max {
        None => format!("не меньше {min} аргументов"),
        Some(max) if min == max => format!("ровно {min} арг."),
        Some(max) => format!("от {min} до {max} аргументов"),
    }
}

// ───────────────────────────── AST ─────────────────────────────

#[derive(Clone, Debug)]
enum Node {
    Num(f64),
    Ident(String),
    Neg(Box<Node>),
    Bin { op: String, left: Box<Node>, right: Box<Node> },
    Call { name: String, args: Vec<Node> },
}

fn finite(x: f64) -> Result<f64, String> {
    if x.is_nan() || x.is_infinite() {
        Err("результат не является конечным числом".into())
    } else {
        Ok(x)
    }
}

fn b2f(b: bool) -> f64 {
    if b {
        1.0
    } else {
        0.0
    }
}

impl Node {
    fn eval(&self, vars: &std::collections::HashMap<String, f64>) -> Result<f64, String> {
        match self {
            Node::Num(v) => Ok(*v),
            Node::Ident(name) => vars
                .get(name)
                .copied()
                .ok_or_else(|| format!("нет значения для «{name}»")),
            Node::Neg(x) => Ok(-x.eval(vars)?),
            Node::Bin { op, left, right } => {
                let a = left.eval(vars)?;
                let b = right.eval(vars)?;
                let res = match op.as_str() {
                    "+" => a + b,
                    "-" => a - b,
                    "*" => a * b,
                    "/" => {
                        if b == 0.0 {
                            return Err("деление на ноль".into());
                        }
                        a / b
                    }
                    "^" => a.powf(b),
                    "<" => b2f(a < b),
                    "<=" => b2f(a <= b),
                    ">" => b2f(a > b),
                    ">=" => b2f(a >= b),
                    "==" => b2f(a == b),
                    "!=" => b2f(a != b),
                    other => return Err(format!("неизвестная операция «{other}»")),
                };
                finite(res)
            }
            Node::Call { name, args } => {
                if name == "if" {
                    let c = args[0].eval(vars)?;
                    return if c != 0.0 { args[1].eval(vars) } else { args[2].eval(vars) };
                }
                let mut values = Vec::with_capacity(args.len());
                for a in args {
                    values.push(a.eval(vars)?);
                }
                let v = match name.as_str() {
                    "abs" => values[0].abs(),
                    "floor" => values[0].floor(),
                    "ceil" => values[0].ceil(),
                    "exp" => values[0].exp(),
                    "pow" => values[0].powf(values[1]),
                    "sqrt" => {
                        if values[0] < 0.0 {
                            return Err("корень из отрицательного числа".into());
                        }
                        values[0].sqrt()
                    }
                    "ln" => {
                        if values[0] <= 0.0 {
                            return Err("логарифм неположительного числа".into());
                        }
                        values[0].ln()
                    }
                    "min" => {
                        let mut m = values[0];
                        for x in &values[1..] {
                            m = m.min(*x);
                        }
                        m
                    }
                    "max" => {
                        let mut m = values[0];
                        for x in &values[1..] {
                            m = m.max(*x);
                        }
                        m
                    }
                    "round" => {
                        let digits = if values.len() == 2 { values[1] } else { 0.0 };
                        let p = 10f64.powf(digits);
                        (values[0] * p).round() / p
                    }
                    other => return Err(format!("неизвестная функция «{other}»")),
                };
                finite(v)
            }
        }
    }
}

// ───────────────────────────── парсер ─────────────────────────────

#[derive(Clone, Debug)]
struct IdentRef {
    name: String,
    start: usize,
    end: usize,
}

struct Parser {
    toks: Vec<Token>,
    pos: usize,
    idents: Vec<IdentRef>,
}

fn is_cmp(s: &str) -> bool {
    matches!(s, "<" | "<=" | ">" | ">=" | "==" | "!=")
}

impl Parser {
    fn peek(&self) -> &Token {
        &self.toks[self.pos]
    }

    fn next(&mut self) -> Token {
        let t = self.toks[self.pos].clone();
        if t.kind != TokKind::Eof {
            self.pos += 1;
        }
        t
    }

    fn parse_cmp(&mut self) -> Result<Node, SyntaxError> {
        let l = self.parse_add()?;
        let t = self.peek().clone();
        if t.kind == TokKind::Op && is_cmp(&t.text) {
            self.next();
            let r = self.parse_add()?;
            let n = self.peek().clone();
            if n.kind == TokKind::Op && is_cmp(&n.text) {
                return Err(SyntaxError {
                    pos: n.start,
                    msg: "цепочки сравнений не поддерживаются".into(),
                });
            }
            return Ok(Node::Bin { op: t.text, left: Box::new(l), right: Box::new(r) });
        }
        Ok(l)
    }

    fn parse_add(&mut self) -> Result<Node, SyntaxError> {
        let mut l = self.parse_mul()?;
        loop {
            let t = self.peek().clone();
            if t.kind != TokKind::Op || (t.text != "+" && t.text != "-") {
                return Ok(l);
            }
            self.next();
            let r = self.parse_mul()?;
            l = Node::Bin { op: t.text, left: Box::new(l), right: Box::new(r) };
        }
    }

    fn parse_mul(&mut self) -> Result<Node, SyntaxError> {
        let mut l = self.parse_unary()?;
        loop {
            let t = self.peek().clone();
            if t.kind != TokKind::Op || (t.text != "*" && t.text != "/") {
                return Ok(l);
            }
            self.next();
            let r = self.parse_unary()?;
            l = Node::Bin { op: t.text, left: Box::new(l), right: Box::new(r) };
        }
    }

    fn parse_unary(&mut self) -> Result<Node, SyntaxError> {
        let t = self.peek().clone();
        if t.kind == TokKind::Op && (t.text == "-" || t.text == "+") {
            self.next();
            let x = self.parse_unary()?;
            return Ok(if t.text == "-" { Node::Neg(Box::new(x)) } else { x });
        }
        self.parse_pow()
    }

    fn parse_pow(&mut self) -> Result<Node, SyntaxError> {
        let base = self.parse_primary()?;
        let t = self.peek().clone();
        if t.kind == TokKind::Op && t.text == "^" {
            self.next();
            let exp = self.parse_unary()?;
            return Ok(Node::Bin { op: "^".into(), left: Box::new(base), right: Box::new(exp) });
        }
        Ok(base)
    }

    fn parse_primary(&mut self) -> Result<Node, SyntaxError> {
        let t = self.next();
        match t.kind {
            TokKind::Num => Ok(Node::Num(t.num)),
            TokKind::Ident => {
                if self.peek().kind == TokKind::LParen {
                    return self.parse_call(t);
                }
                self.idents.push(IdentRef { name: t.text.clone(), start: t.start, end: t.end });
                Ok(Node::Ident(t.text))
            }
            TokKind::LParen => {
                let e = self.parse_cmp()?;
                let c = self.peek().clone();
                if c.kind != TokKind::RParen {
                    return Err(SyntaxError { pos: c.start, msg: "не закрыта скобка".into() });
                }
                self.next();
                Ok(e)
            }
            TokKind::Eof => Err(SyntaxError {
                pos: t.start,
                msg: "выражение обрывается: ожидается число, имя или скобка".into(),
            }),
            _ => Err(SyntaxError {
                pos: t.start,
                msg: format!(
                    "здесь ожидается число, имя или скобка, а найдено «{}»",
                    t.text
                ),
            }),
        }
    }

    fn parse_call(&mut self, name: Token) -> Result<Node, SyntaxError> {
        let Some((min, max)) = arity(&name.text) else {
            return Err(SyntaxError {
                pos: name.start,
                msg: format!(
                    "неизвестная функция «{}». Доступны: {}",
                    name.text,
                    func_names().join(", ")
                ),
            });
        };
        self.next(); // «(»
        let mut args = Vec::new();
        if self.peek().kind == TokKind::RParen {
            self.next();
        } else {
            loop {
                args.push(self.parse_cmp()?);
                let t = self.next();
                if t.kind == TokKind::Comma {
                    continue;
                }
                if t.kind == TokKind::RParen {
                    break;
                }
                if t.kind == TokKind::Eof {
                    return Err(SyntaxError {
                        pos: t.start,
                        msg: format!("не закрыта скобка функции «{}»", name.text),
                    });
                }
                return Err(SyntaxError {
                    pos: t.start,
                    msg: "в аргументах ожидается запятая или закрывающая скобка".into(),
                });
            }
        }
        let ok = args.len() >= min && max.map_or(true, |m| args.len() <= m);
        if !ok {
            return Err(SyntaxError {
                pos: name.start,
                msg: format!(
                    "функция «{}» принимает {}, а передано {}. Десятичный разделитель — точка (0.95), запятая разделяет аргументы",
                    name.text,
                    arity_text(min, max),
                    args.len()
                ),
            });
        }
        Ok(Node::Call { name: name.text, args })
    }
}

/// Разобранное выражение.
#[derive(Clone, Debug)]
pub struct Expr {
    src: Vec<char>,
    root: Node,
    idents: Vec<IdentRef>,
}

impl Expr {
    /// Разбирает выражение, не вычисляя его.
    pub fn parse(src: &str) -> Result<Expr, SyntaxError> {
        if src.trim().is_empty() {
            return Err(SyntaxError { pos: 0, msg: "выражение пустое".into() });
        }
        let chars: Vec<char> = src.chars().collect();
        let toks = lex(&chars)?;
        let mut p = Parser { toks, pos: 0, idents: Vec::new() };
        let root = p.parse_cmp()?;
        let t = p.peek().clone();
        if t.kind != TokKind::Eof {
            return Err(match t.kind {
                TokKind::Comma => SyntaxError {
                    pos: t.start,
                    msg: "запятая допустима только между аргументами функции; десятичный разделитель — точка (0.95)".into(),
                },
                TokKind::RParen => SyntaxError { pos: t.start, msg: "лишняя закрывающая скобка".into() },
                _ => SyntaxError {
                    pos: t.start,
                    msg: format!("ожидался знак операции (+ - * / ^), а найдено «{}»", t.text),
                },
            });
        }
        Ok(Expr { src: chars, root, idents: p.idents })
    }

    /// Уникальные имена переменных в порядке появления.
    pub fn idents(&self) -> Vec<String> {
        let mut seen = std::collections::HashSet::new();
        let mut out = Vec::new();
        for id in &self.idents {
            if seen.insert(id.name.clone()) {
                out.push(id.name.clone());
            }
        }
        out
    }

    /// Вычисляет выражение. Деление на ноль, NaN и Inf — ошибки.
    pub fn eval(&self, vars: &std::collections::HashMap<String, f64>) -> Result<f64, String> {
        self.root.eval(vars)
    }

    /// Подставляет значения вместо имён, сохраняя написание пользователя.
    pub fn substitute(&self, vars: &std::collections::HashMap<String, f64>) -> String {
        let mut out = String::new();
        let mut last = 0;
        for id in &self.idents {
            let Some(v) = vars.get(&id.name) else { continue };
            out.extend(&self.src[last..id.start]);
            let s = format_number(*v);
            if *v < 0.0 {
                out.push('(');
                out.push_str(&s);
                out.push(')');
            } else {
                out.push_str(&s);
            }
            last = id.end;
        }
        out.extend(&self.src[last..]);
        out
    }
}

/// Компактная запись числа (до 4 знаков после точки).
pub fn format_number(v: f64) -> String {
    if v != 0.0 && v.abs() < 0.0001 {
        return format!("{:.3e}", v);
    }
    let mut s = format!("{v:.4}");
    if s.contains('.') {
        s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    }
    if s == "-0" || s.is_empty() {
        "0".into()
    } else {
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn vars() -> HashMap<String, f64> {
        HashMap::from([("x".to_string(), 4.0), ("Влажность".to_string(), 12.5)])
    }

    #[test]
    fn values_match_go_engine() {
        let cases: &[(&str, f64)] = &[
            ("1 + 2 * 3", 7.0),
            ("(1 + 2) * 3", 9.0),
            ("10 / 4", 2.5),
            ("2 ^ 3 ^ 2", 512.0),
            ("-2 ^ 2", -4.0),
            ("2 ^ -1", 0.5),
            ("x * 2 - 1", 7.0),
            ("Влажность * 2", 25.0),
            ("max(1, 7; 3)", 7.0),
            ("min(x, 2)", 2.0),
            ("sqrt(x)", 2.0),
            ("abs(-3)", 3.0),
            ("round(2.5)", 3.0),
            ("if(x > 3, 10, 20)", 10.0),
            ("if(x > 5, 1 / 0, 20)", 20.0),
            ("3 × 2 − 1", 5.0),
            ("x == 4", 1.0),
            ("x != 4", 0.0),
        ];
        for (src, want) in cases {
            let e = Expr::parse(src).unwrap_or_else(|e| panic!("{src}: {e}"));
            let got = e.eval(&vars()).unwrap();
            assert!((got - want).abs() < 1e-9, "{src} = {got}, ожидалось {want}");
        }
    }

    #[test]
    fn syntax_errors_match_go_engine() {
        let cases: &[(&str, &str)] = &[
            ("", "пустое"),
            ("2 +", "обрывается"),
            ("(1 + 2", "не закрыта скобка"),
            ("1 + 2)", "лишняя"),
            ("foo(1)", "неизвестная функция"),
            ("max(1)", "принимает"),
            ("1 % 2", "%"),
            ("0,95 * 2", "десятичный разделитель"),
            ("2x", "знак операции"),
            ("a = 1", "=="),
            ("1 < 2 < 3", "цепочки"),
            ("1 2", "знак операции"),
            ("[1]", "круглые скобки"),
            ("if(1, 2)", "принимает"),
            ("max(1, 2", "не закрыта скобка функции"),
            ("1 $ 2", "недопустимый символ"),
        ];
        for (src, frag) in cases {
            let err = Expr::parse(src).unwrap_err();
            assert!(err.to_string().contains(frag), "{src}: {err} не содержит {frag}");
        }
    }

    #[test]
    fn runtime_errors() {
        let empty = HashMap::new();
        for src in ["1 / 0", "sqrt(0 - 1)", "ln(0)", "10 ^ 1000", "x"] {
            let e = Expr::parse(src).unwrap();
            assert!(e.eval(&empty).is_err(), "{src}: ожидалась ошибка вычисления");
        }
    }

    #[test]
    fn substitute_keeps_user_spelling() {
        let e = Expr::parse("Mc * (100 - Wcp) / x").unwrap();
        let vars = HashMap::from([
            ("Mc".to_string(), 119.0),
            ("Wcp".to_string(), 12.0504201680),
            ("x".to_string(), -2.0),
        ]);
        assert_eq!(e.substitute(&vars), "119 * (100 - 12.0504) / (-2)");
    }

    #[test]
    fn number_format_matches_go() {
        assert_eq!(format_number(0.0), "0");
        assert_eq!(format_number(168.13768859961525), "168.1377");
        assert_eq!(format_number(134.0), "134");
        assert_eq!(format_number(0.033), "0.033");
    }
}
