# amino_calc

Расчёт коэффициента различия аминокислотного скора (КРАС) и биологической
ценности (БЦ) сырья — Работа 16. Rust, GUI на gpui.

Формулы, данные и проверка — в [SPEC.md](SPEC.md).

## Структура

- `crates/core` — библиотека расчёта: модели, формулы (8)–(11), пресеты
  сырья, экспорт отчёта. Без GUI-зависимостей, покрыта тестами.
- `crates/app` — десктоп-приложение на gpui.

## Запуск

```sh
cargo run -p amino-calc        # debug
cargo run --release -p amino-calc
```

## Сборка и проверка

```sh
cargo test --workspace
cargo clippy --workspace --all-targets
```
