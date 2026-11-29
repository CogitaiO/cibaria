//! Мини-разметка формул Cibaria.
//!
//! Поддерживаются греческие буквы, несколько команд и настоящие нижние и
//! верхние индексы. Это не TeX: дроби, матрицы и вложенные конструкции не
//! нужны. Неизвестная команда или незакрытая скобка остаются текстом и не
//! ломают интерфейс.

use eframe::egui::text::LayoutJob;
use eframe::egui::{Align, Color32, FontId, TextFormat};

/// Доля кегля для нижнего и верхнего индекса.
pub const SCRIPT_SCALE: f32 = 0.72;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Span {
    Text(String),
    Sub(String),
    Sup(String),
}

/// Разбирает строку на обычный текст и индексы.
pub fn parse(input: &str) -> Vec<Span> {
    let chars: Vec<char> = input.chars().collect();
    let mut spans = Vec::new();
    let mut text = String::new();
    let mut index = 0;
    while index < chars.len() {
        match chars[index] {
            '\\' => {
                if let Some((expanded, next)) = escape_at(&chars, index) {
                    text.push_str(&expanded);
                    index = next;
                } else {
                    text.push('\\');
                    index += 1;
                }
            }
            '_' => {
                if let Some((content, next)) = script_at(&chars, index + 1) {
                    flush_text(&mut spans, &mut text);
                    spans.push(Span::Sub(content));
                    index = next;
                } else {
                    text.push('_');
                    index += 1;
                }
            }
            '^' => {
                if let Some((content, next)) = script_at(&chars, index + 1) {
                    flush_text(&mut spans, &mut text);
                    spans.push(Span::Sup(content));
                    index = next;
                } else {
                    text.push('^');
                    index += 1;
                }
            }
            other => {
                text.push(other);
                index += 1;
            }
        }
    }
    flush_text(&mut spans, &mut text);
    spans
}

/// Есть ли в строке разметка, которую стоит показать в предпросмотре.
pub fn has_markup(text: &str) -> bool {
    text.chars()
        .any(|ch| matches!(ch, '_' | '^' | '\\') || is_greek(ch))
}

/// Собирает `LayoutJob` с настоящими индексами.
///
/// `greek` используется для греческих спанов: моноширинный IBM Plex Mono
/// почти не содержит греческий, а Manrope/Literata содержат.
pub fn layout(input: &str, base: FontId, greek: FontId, color: Color32) -> LayoutJob {
    let mut job = LayoutJob::default();
    for span in parse(input) {
        match span {
            Span::Text(text) => {
                append_runs(&mut job, &text, &base, &greek, color, Align::Center, 1.0)
            }
            Span::Sub(text) => append_runs(
                &mut job,
                &text,
                &base,
                &greek,
                color,
                Align::BOTTOM,
                SCRIPT_SCALE,
            ),
            Span::Sup(text) => append_runs(
                &mut job,
                &text,
                &base,
                &greek,
                color,
                Align::TOP,
                SCRIPT_SCALE,
            ),
        }
    }
    job
}

/// HTML-версия отчёта: обычный текст экранируется, индексы становятся
/// `<sub>` и `<sup>`. TXT-отчёт при этом остаётся читаемым plain text.
pub fn printable_html(report: &str) -> String {
    let mut body = String::with_capacity(report.len());
    for span in parse(report) {
        match span {
            Span::Text(text) => escape_html(&mut body, &text),
            Span::Sub(text) => {
                body.push_str("<sub>");
                escape_html(&mut body, &text);
                body.push_str("</sub>");
            }
            Span::Sup(text) => {
                body.push_str("<sup>");
                escape_html(&mut body, &text);
                body.push_str("</sup>");
            }
        }
    }
    format!(
        "<!doctype html>\n<html lang=\"ru\"><head><meta charset=\"utf-8\">\
         <title>Расчёт Cibaria</title><style>body{{font-family:sans-serif;margin:2em}}\
         pre{{white-space:pre-wrap;overflow-wrap:anywhere;font-size:11pt}}\
         sub,sup{{font-size:75%;line-height:0}}\
         @media print{{body{{margin:0}}}}</style></head><body><pre>{body}</pre></body></html>\n"
    )
}

fn flush_text(spans: &mut Vec<Span>, text: &mut String) {
    if text.is_empty() {
        return;
    }
    if let Some(Span::Text(previous)) = spans.last_mut() {
        previous.push_str(text);
    } else {
        spans.push(Span::Text(std::mem::take(text)));
        return;
    }
    text.clear();
}

/// Читает `_`/`^`-аргумент: группу в скобках, команду, одно слово или символ.
fn script_at(chars: &[char], mut index: usize) -> Option<(String, usize)> {
    if index >= chars.len() {
        return None;
    }
    if chars[index] == '{' {
        index += 1;
        let mut depth = 1;
        let mut raw = String::new();
        while index < chars.len() {
            if chars[index] == '\\' {
                if let Some((expanded, next)) = escape_at(chars, index) {
                    raw.push_str(&expanded);
                    index = next;
                    continue;
                }
                raw.push('\\');
                index += 1;
                continue;
            }
            let ch = chars[index];
            if ch == '{' {
                depth += 1;
                raw.push(ch);
                index += 1;
                continue;
            }
            if ch == '}' {
                depth -= 1;
                index += 1;
                if depth == 0 {
                    return Some((raw, index));
                }
                raw.push(ch);
                continue;
            }
            raw.push(ch);
            index += 1;
        }
        // Незакрытая скобка: остаток строки остаётся индексом, без паники.
        return Some((raw, index));
    }
    if chars[index] == '\\' {
        return escape_at(chars, index);
    }
    if chars[index].is_alphanumeric() {
        let start = index;
        while index < chars.len() && chars[index].is_alphanumeric() {
            index += 1;
        }
        return Some((chars[start..index].iter().collect(), index));
    }
    Some((chars[index].to_string(), index + 1))
}

/// Разворачивает команду или escaped-символ. `None` — если после `\` ничего
/// нет; неизвестная команда возвращается текстом.
fn escape_at(chars: &[char], index: usize) -> Option<(String, usize)> {
    if chars.get(index) != Some(&'\\') {
        return None;
    }
    let next = *chars.get(index + 1)?;
    match next {
        '\\' | '_' | '{' | '}' | '^' => Some((next.to_string(), index + 2)),
        '%' => Some(("%".to_string(), index + 2)),
        ch if ch.is_ascii_alphabetic() => {
            let start = index + 1;
            let mut end = start;
            while end < chars.len() && chars[end].is_ascii_alphabetic() {
                end += 1;
            }
            let command: String = chars[start..end].iter().collect();
            let expanded = match command.as_str() {
                "alpha" => "α",
                "beta" => "β",
                "gamma" => "γ",
                "delta" => "δ",
                "Delta" => "Δ",
                "sigma" => "σ",
                "Sigma" => "Σ",
                "omega" => "ω",
                "Omega" => "Ω",
                "mu" => "μ",
                "pi" => "π",
                "lambda" => "λ",
                "cdot" => "·",
                "times" => "×",
                _ => return Some((format!("\\{command}"), end)),
            };
            Some((expanded.to_string(), end))
        }
        other => Some((format!("\\{other}"), index + 2)),
    }
}

fn append_runs(
    job: &mut LayoutJob,
    text: &str,
    base: &FontId,
    greek: &FontId,
    color: Color32,
    valign: Align,
    scale: f32,
) {
    let mut start = 0;
    let mut current: Option<bool> = None;
    for (index, ch) in text.char_indices() {
        let greek_char = is_greek(ch);
        match current {
            Some(previous) if previous != greek_char => {
                let font = if previous { greek } else { base };
                append_run(job, &text[start..index], font, color, valign, scale);
                start = index;
                current = Some(greek_char);
            }
            None => current = Some(greek_char),
            _ => {}
        }
    }
    if let Some(greek_char) = current {
        let font = if greek_char { greek } else { base };
        append_run(job, &text[start..], font, color, valign, scale);
    }
}

fn append_run(
    job: &mut LayoutJob,
    text: &str,
    font: &FontId,
    color: Color32,
    valign: Align,
    scale: f32,
) {
    if text.is_empty() {
        return;
    }
    let font = if (scale - 1.0).abs() > f32::EPSILON {
        FontId::new(font.size * scale, font.family.clone())
    } else {
        font.clone()
    };
    job.append(
        text,
        0.0,
        TextFormat {
            font_id: font,
            color,
            valign,
            ..Default::default()
        },
    );
}

fn escape_html(out: &mut String, text: &str) {
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
}

pub fn is_greek(ch: char) -> bool {
    matches!(ch, '\u{0370}'..='\u{03FF}' | '\u{1F00}'..='\u{1FFF}' | '\u{00B5}')
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::FontFamily;

    fn text(value: &str) -> Span {
        Span::Text(value.to_string())
    }

    fn sub(value: &str) -> Span {
        Span::Sub(value.to_string())
    }

    fn sup(value: &str) -> Span {
        Span::Sup(value.to_string())
    }

    #[test]
    fn plain_text_is_one_span() {
        assert_eq!(parse("КРАС 50,9 %"), vec![text("КРАС 50,9 %")]);
        assert!(!has_markup("КРАС 50,9 %"));
    }

    #[test]
    fn braced_subscript() {
        assert_eq!(parse("A_{ni}"), vec![text("A"), sub("ni")]);
        assert_eq!(
            parse("AC_{min} + W_{t}"),
            vec![text("AC"), sub("min"), text(" + W"), sub("t")]
        );
    }

    #[test]
    fn unbraced_subscript_reads_word() {
        assert_eq!(parse("m_b"), vec![text("m"), sub("b")]);
        assert_eq!(
            parse("W_ср: 47,5"),
            vec![text("W"), sub("ср"), text(": 47,5")]
        );
    }

    #[test]
    fn superscript() {
        assert_eq!(parse("10^{-3}"), vec![text("10"), sup("-3")]);
    }

    #[test]
    fn greek_commands_and_unicode() {
        assert_eq!(
            parse("\\alpha + \\beta + \\gamma + \\Delta + \\Sigma + \\mu + \\cdot + \\times + \\%"),
            vec![text("α + β + γ + Δ + Σ + μ + · + × + %")]
        );
        assert_eq!(parse("αβγΔΣΩ"), vec![text("αβγΔΣΩ")]);
    }

    #[test]
    fn escapes_stay_text() {
        assert_eq!(parse("a\\_b \\{x\\}"), vec![text("a_b {x}")]);
    }

    #[test]
    fn unclosed_brace_does_not_panic() {
        assert_eq!(parse("A_{ni"), vec![text("A"), sub("ni")]);
        assert_eq!(parse("A_"), vec![text("A_")]);
        assert_eq!(parse("10^{-3"), vec![text("10"), sup("-3")]);
    }

    #[test]
    fn unknown_command_stays_text() {
        assert_eq!(parse("\\frac{1}{2}"), vec![text("\\frac{1}{2}")]);
        assert_eq!(parse("\\"), vec![text("\\")]);
    }

    #[test]
    fn layout_marks_sub_and_sup() {
        let base = FontId::new(12.0, FontFamily::Proportional);
        let greek = FontId::new(12.0, FontFamily::Proportional);
        let job = layout("A_{ni} 10^{-3}", base, greek, Color32::WHITE);
        assert!(job
            .sections
            .iter()
            .any(|section| section.format.valign == Align::BOTTOM));
        assert!(job
            .sections
            .iter()
            .any(|section| section.format.valign == Align::TOP));
        assert!(job
            .sections
            .iter()
            .filter(|section| section.format.valign != Align::Center)
            .all(|section| section.format.font_id.size < 12.0));
    }

    #[test]
    fn greek_uses_fallback_font() {
        let mono = FontId::new(12.0, FontFamily::Name("mono-400".into()));
        let ui = FontId::new(12.0, FontFamily::Proportional);
        let job = layout("A = \\alpha", mono, ui.clone(), Color32::WHITE);
        assert!(job
            .sections
            .iter()
            .any(|section| section.format.font_id == ui));
    }

    #[test]
    fn html_has_sub_and_sup() {
        let html = printable_html("A_{ni} = 10^{-3} % · \\alpha");
        assert!(html.contains("A<sub>ni</sub> = 10<sup>-3</sup> % · α"));
        assert!(html.contains("<pre>"));
    }

    #[test]
    fn html_escapes_text() {
        let html = printable_html("<тег> & \"кавычки\"");
        assert!(html.contains("&lt;тег&gt; &amp; &quot;кавычки&quot;"));
    }
}
