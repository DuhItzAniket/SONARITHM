// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Inputs that once crashed the expression facade stay plain results: the committed
//! `seed-regression-*` files of the `expr_parse` corpus, replayed as the fuzz target does
//! (parse, re-parse the canonical form, evaluate, first and second derivatives), on a 1 MB
//! thread, the size of a wasm32 or worker stack. Two seeds overflowed exmex's `partial`
//! on a 2 MB stack (F-192); `seed-regression-divisor-depth` had a canonical form deeper than
//! its source, which did not read back (F-199).

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration test; clippy treats its helpers as non-test code"
)]

use std::collections::BTreeMap;

use sonarithm_curvasona::expr::{Expr, Limits, numeric_derivative};

fn replay(text: &str) {
    let variables = BTreeMap::from([("a".to_owned(), 1.5), ("k".to_owned(), -2.0)]);
    let limits = Limits::DEFAULT;
    let Ok(expr) = Expr::parse(text, &variables, &limits) else {
        return;
    };
    let again = Expr::parse(expr.canonical(), &variables, &limits).unwrap();
    assert_eq!(again.canonical(), expr.canonical());
    for x in [-3.5, -1.0, 0.0, 0.5, 2.0, 1e6] {
        let _ = expr.eval(x);
        let _ = numeric_derivative(&expr, x);
    }
    if let Ok(dy) = expr.derivative() {
        let _ = dy.eval(0.5);
        if let Ok(d2) = dy.derivative() {
            let _ = d2.eval(0.5);
        }
    }
}

#[test]
fn f_192_expression_regression_seeds_run_on_a_small_stack() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fuzz/corpus/expr_parse");
    let mut seeds = Vec::new();
    for entry in std::fs::read_dir(&dir).unwrap().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with("seed-regression-") {
            seeds.push((name, std::fs::read(entry.path()).unwrap()));
        }
    }
    assert!(seeds.len() >= 2, "regression seeds missing");
    for (name, bytes) in seeds {
        let text = String::from_utf8_lossy(&bytes).into_owned();
        let worker = std::thread::Builder::new()
            .stack_size(1 << 20)
            .spawn(move || replay(&text))
            .unwrap();
        assert!(worker.join().is_ok(), "{name}");
    }
}

/// F-315: an expression takes little memory and gives all of it back, however wide or deep the
/// limits let it be. The nightly fuzzing of `expr_parse` ran into its memory limit for eight
/// weeks; most of that was the sanitizer's, and this shows that it is not the parser's.
#[test]
fn f_315_an_expression_takes_little_memory_and_keeps_none() {
    let mut texts = Vec::new();
    // As wide as the length and the number of nodes allow, and as deep.
    for unit in [
        "*x",
        "/x",
        "^x",
        "*sin(x)",
        "*tan(x)",
        "/cot(x)",
        "*x^x",
        "*atan2(x,x)",
        "*(x+1)",
        "+1/x",
    ] {
        texts.push(format!(
            "x{}",
            unit.repeat(255 / unit.matches(char::is_alphanumeric).count())
        ));
        texts.push(format!("x{}", unit.repeat(1_000 / unit.len())));
    }
    for (open, close) in [
        ("sec(", ")"),
        ("tan(", ")"),
        ("sqrt(", ")"),
        ("x*(", ")"),
        ("x^(", ")"),
        ("atan2(x,", ")"),
        ("-", ""),
    ] {
        // `sec` 17 deep is the deepest whose second derivative is still within the limits.
        for depth in [4, 8, 16, 17, 24, 31] {
            texts.push(format!("{}x{}", open.repeat(depth), close.repeat(depth)));
        }
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fuzz/corpus/expr_parse");
    for entry in std::fs::read_dir(&dir).unwrap().flatten() {
        // Fuzzing on this computer leaves other files here, which are not committed.
        if !entry.file_name().to_string_lossy().starts_with("seed-") {
            continue;
        }
        let bytes = std::fs::read(entry.path()).unwrap();
        texts.push(String::from_utf8_lossy(&bytes).into_owned());
    }
    texts.push("log10(x)+log2(x)".to_owned());
    let mut most = 0;
    for text in &texts {
        // exmex's regular expressions keep what they learn from a new kind of text. What is
        // kept from the second time is the parser's.
        replay(text);
        let used = allocation_counter::measure(|| replay(text));
        assert_eq!(used.bytes_current, 0, "kept after {text}");
        most = most.max(used.bytes_max);
    }
    // As in the fuzz target. The most is 11.4 MB, for `sec` 17 deep.
    assert!(most <= 32 << 20, "{most} bytes at once");
    assert!(
        most > 4 << 20,
        "{most} bytes: the hard cases are not hard any more"
    );
}
