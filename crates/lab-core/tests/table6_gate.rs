//! Таблица 6: 26 опорных точек и gate по P2.0-fixture.
//!
//! Gate-файл — `tests/fixtures/table6_gate.tsv`, по строке `d<TAB>M`.
//! Он не создаётся в P2.1: если артефакта P2.0 нет, тест помечен `#[ignore]`
//! и не подменяется выдуманными промежуточными строками.

use std::collections::BTreeMap;
use std::path::PathBuf;

use lab_core::{table6, TABLE6_MAX_D, TABLE6_MIN_D, TABLE6_POINTS};

fn assert_close(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "получено {actual}, ожидалось {expected} (допуск {tolerance})"
    );
}

#[test]
fn all_26_reference_points_are_exact() {
    let table = table6();
    for (d, m) in TABLE6_POINTS {
        let value = table.lookup(d).unwrap();
        assert_eq!(value, m, "точка d = {d}");
    }
}

#[test]
fn linear_interpolation_between_points() {
    let table = table6();
    let value = table.lookup(1.0115).unwrap();
    assert_close(value, (2.814 + 3.067) / 2.0, 1e-12);

    let value = table.lookup(1.0345).unwrap();
    assert_close(value, (8.537 + 8.781) / 2.0, 1e-12);

    let (value, span) = table.lookup_span(1.01968).unwrap();
    assert_close(value, 5.0, 1e-12);
    assert_eq!(span.x0, 1.019);
    assert_eq!(span.y0, 4.830);
    assert_eq!(span.x1, 1.020);
    assert_eq!(span.y1, 5.080);
}

#[test]
fn outside_domain_is_an_error() {
    let table = table6();
    assert!(table.lookup(TABLE6_MIN_D - 0.00001).is_err());
    assert!(table.lookup(TABLE6_MAX_D + 0.00001).is_err());
    assert!(table.lookup(TABLE6_MIN_D).is_ok());
    assert!(table.lookup(TABLE6_MAX_D).is_ok());
}

#[test]
#[ignore = "P2.0 fixture отсутствует: gate запускается после появления tests/fixtures/table6_gate.tsv"]
fn gate_against_p2_fixture() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/table6_gate.tsv");
    let data = std::fs::read_to_string(&path).unwrap_or_else(|error| {
        panic!(
            "нет P2.0-fixture «{}»: {error}. Строки не выдумываются.",
            path.display()
        )
    });

    let mut rows = Vec::new();
    for (index, line) in data.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let d: f64 = parts
            .next()
            .unwrap_or_else(|| panic!("строка {}: нет d", index + 1))
            .parse()
            .unwrap_or_else(|_| panic!("строка {}: плохое d", index + 1));
        let m: f64 = parts
            .next()
            .unwrap_or_else(|| panic!("строка {}: нет M", index + 1))
            .parse()
            .unwrap_or_else(|_| panic!("строка {}: плохое M", index + 1));
        if parts.next().is_some() {
            panic!("строка {}: лишние колонки", index + 1);
        }
        rows.push((d, m));
    }
    assert!(!rows.is_empty(), "fixture пуст");

    // Плотность: минимум 5 строк на каждый интервал 0,001; последний —
    // 1,03500…1,03595 включительно.
    let mut buckets: BTreeMap<i64, usize> = BTreeMap::new();
    for (d, _) in &rows {
        assert!(
            *d >= TABLE6_MIN_D && *d <= TABLE6_MAX_D,
            "fixture вне домена: {d}"
        );
        let bucket = if *d >= 1.035 {
            24
        } else {
            ((d - TABLE6_MIN_D) / 0.001).floor() as i64
        };
        *buckets.entry(bucket).or_default() += 1;
    }
    for bucket in 0..=24 {
        let count = buckets.get(&bucket).copied().unwrap_or(0);
        assert!(
            count >= 5,
            "интервал {bucket} содержит {count} строк, нужно ≥ 5"
        );
    }

    let table = table6();
    let mut max_diff = 0.0f64;
    let mut max_at = 0.0f64;
    for (d, expected) in &rows {
        let actual = table.lookup(*d).unwrap();
        let diff = (actual - expected).abs();
        if diff > max_diff {
            max_diff = diff;
            max_at = *d;
        }
    }
    eprintln!("gate табл. 6: max|Δ| = {max_diff:.6} % при d = {max_at}");
    assert!(
        max_diff <= 0.002,
        "gate табл. 6 не пройден: max|Δ| = {max_diff} % при d = {max_at}"
    );
}
