// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! A search in the data table (`table_find`; ADR-0017 "Finding a cell") over 1M rows × 5
//! columns: a float, an integer, a text of 1,000 values, a date and a boolean. There is no
//! budget for it; each case reads the whole table, as every search does, since it also counts
//! the matches.
//!
//! - `number, none`: nothing is found, in the table's order;
//! - `text, many`: a thousandth of the rows match, in the table's order;
//! - `text, many, sorted`: the same in the order of the float column;
//! - `page, sorted`: `table_page` in that order, which the table asks for after the search.
//!
//! Run with `cargo bench -p sonarithm-data --bench find_cell`. Record results in the
//! benchmarks log; no number is claimed here.

#![allow(
    clippy::unwrap_used,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_possible_wrap,
    missing_docs,
    reason = "benchmark harness: fixed synthetic input, failures abort the run"
)]

use std::hint::black_box;
use std::sync::Arc;

use arrow_array::{
    ArrayRef, BooleanArray, Date32Array, Float64Array, Int64Array, RecordBatch, StringArray,
};
use criterion::{Criterion, criterion_group, criterion_main};
use sonarithm_core::TableId;
use sonarithm_data::Table;
use sonarithm_data::find::{CellQuery, Decimal, find_cell};
use sonarithm_data::view::{PageSort, table_page};

/// Rows of the input.
const ROWS: usize = 1_000_000;

/// A scrambled number below 1,000 for row `i`, the same on every run.
fn scrambled(i: usize) -> usize {
    i.wrapping_mul(2_654_435_761) % 1_000
}

fn table() -> Table {
    let rows = 0..ROWS;
    let columns: Vec<(&str, ArrayRef)> = vec![
        (
            "value",
            Arc::new(Float64Array::from_iter_values(
                rows.clone().map(|i| scrambled(i) as f64 / 7.0),
            )) as ArrayRef,
        ),
        (
            "count",
            Arc::new(Int64Array::from_iter_values(rows.clone().map(|i| i as i64))),
        ),
        (
            "name",
            Arc::new(StringArray::from_iter_values(
                rows.clone().map(|i| format!("Station {:03}", scrambled(i))),
            )) as ArrayRef,
        ),
        (
            "day",
            Arc::new(Date32Array::from_iter_values(
                rows.clone().map(|i| (i % 20_000) as i32),
            )) as ArrayRef,
        ),
        (
            "ok",
            Arc::new(BooleanArray::from_iter(rows.map(|i| Some(i % 3 == 0)))) as ArrayRef,
        ),
    ];
    Table::from_batch(
        TableId(1),
        "t",
        RecordBatch::try_from_iter(columns).unwrap(),
    )
}

fn benches(c: &mut Criterion) {
    let table = table();
    let sort = PageSort::new("value", false);
    let query = |text: &str| CellQuery {
        text: text.to_owned(),
        number: Decimal::parse(text),
        ..CellQuery::default()
    };
    let (none, many) = (query("1000000"), query("station 500"));
    let nothing = find_cell(&table, &none, None, None, None, false, &|| true);
    assert_eq!(nothing.unwrap().unwrap().total, 0);
    let mut group = c.benchmark_group("find_cell_1m_rows");
    group.sample_size(10);
    for (name, query, sort) in [
        ("number, none", &none, None),
        ("text, many", &many, None),
        ("text, many, sorted", &many, Some(&sort)),
    ] {
        group.bench_function(name, |b| {
            b.iter(|| {
                find_cell(black_box(&table), query, None, sort, None, false, &|| true).unwrap()
            });
        });
    }
    group.bench_function("page, sorted", |b| {
        b.iter(|| table_page(black_box(&table), 0, 1_000, Some(&sort)).unwrap());
    });
    group.finish();
}

criterion_group!(find_cell_benches, benches);
criterion_main!(find_cell_benches);
