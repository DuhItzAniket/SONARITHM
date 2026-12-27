// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

use arrow_array::Array;
use arrow_array::cast::AsArray;
use arrow_array::types::Float64Type;
use serde_json::{Value, json};
use sonarithm_audaxis::Audaxis;
use sonarithm_compiler::{Compiled, Compiler, Failure, Platform};
use sonarithm_core::SpecPointer;
use sonarithm_core::engine::{Budget, CancelToken, CompileContext, Registry};
use sonarithm_core::nav::NavKind;
use sonarithm_core::score::review::ReviewOptions;
use sonarithm_core::score::{EngineVersion, ScoreEvent};
use sonarithm_numisona::Numisona;

use super::*;

fn context() -> CompileContext {
    CompileContext::new(7, Budget::default(), CancelToken::new())
}

fn function_source(source: &Value) -> SpecFragment {
    SpecFragment::new(SpecPointer::root().key("data").key("source"), source).unwrap()
}

fn ingest(source: &Value) -> (Result<DataBundle, CompileError>, CompileContext) {
    let mut registry = Registry::<DataBundle>::new();
    registry.add_engine(&Curvasona::new()).unwrap();
    let (owner, function) = registry.source(SourceKind::Function).unwrap();
    assert_eq!(owner, &ENGINE);
    let mut cx = context();
    let result = function.ingest(&function_source(source), &mut cx);
    (result, cx)
}

fn ingest_error(source: &Value) -> (String, String) {
    let (Err(CompileError::Diagnostic(diagnostic)), _) = ingest(source) else {
        unreachable!("expected a diagnostic");
    };
    let at = diagnostic
        .location
        .as_ref()
        .map(|p| p.as_str().to_owned())
        .unwrap_or_default();
    (diagnostic.code.as_str().to_owned(), at)
}

fn column(bundle: &DataBundle, name: &str) -> Vec<Option<f64>> {
    let table = bundle.primary().unwrap();
    let column = table.column(name).unwrap();
    column.as_primitive::<Float64Type>().iter().collect()
}

#[test]
fn the_function_source_gives_x_y_and_dy_with_synthetic_provenance() {
    let source =
        json!({"kind": "function", "expr": "sin(x) / x", "domain": [-20, 20], "samples": 2000});
    let (bundle, cx) = ingest(&source);
    let bundle = bundle.unwrap();
    assert!(cx.diagnostics().is_empty(), "{:?}", cx.diagnostics());
    let table = bundle.primary().unwrap();
    // The 2000 samples, one empty row at the hole at 0 (C03-T02) and one row at each zero,
    // extremum and inflection (C03-T03).
    let rows = table.num_rows();
    assert!(rows > 2001 && rows < 2100, "{rows}");
    let names: Vec<&str> = table
        .schema()
        .fields()
        .iter()
        .map(|f| f.name().as_str())
        .collect();
    assert_eq!(&names[..3], ["x", "y", "dy"]);
    let provenance = RowProvenance::read(table).unwrap();
    assert!(
        provenance
            .rows()
            .iter()
            .all(|p| p.class == ProvenanceClass::Synthetic)
    );
    assert_eq!(bundle.source().extractor, EXTRACTOR);
    assert_eq!(bundle.source().kind, DataSourceKind::Function);
    let xs = column(&bundle, "x");
    let ys = column(&bundle, "y");
    let dys = column(&bundle, "dy");
    assert_eq!(ys.iter().filter(|y| y.is_none()).count(), 1);
    let hole = xs
        .iter()
        .zip(&ys)
        .find(|(_, y)| y.is_none())
        .unwrap()
        .0
        .unwrap();
    assert!(hole.abs() < 1e-12, "{hole}");
    for ((x, y), dy) in xs.iter().zip(&ys).zip(&dys) {
        let (Some(x), Some(y), Some(dy)) = (*x, *y, *dy) else {
            continue;
        };
        assert!((y - libm::sin(x) / x).abs() < 1e-12);
        let exact = (x * libm::cos(x) - libm::sin(x)) / (x * x);
        assert!((dy - exact).abs() < 1e-9, "dy at {x}: {dy} vs {exact}");
    }
}

#[test]
fn snr_eng_406_undefined_samples_have_no_y_and_are_reported() {
    let source = json!({"kind": "function", "expr": "ln(x)", "domain": [-1, 1], "samples": 5});
    let (bundle, cx) = ingest(&source);
    let bundle = bundle.unwrap();
    assert_eq!(
        column(&bundle, "y"),
        [None, None, None, Some(libm::log(0.5)), Some(0.0)]
    );
    assert_eq!(column(&bundle, "dy")[..3], [None, None, None]);
    let codes: Vec<(&str, Option<&str>)> = cx
        .diagnostics()
        .iter()
        .map(|d| {
            (
                d.code.as_str(),
                d.location.as_ref().map(SpecPointer::as_str),
            )
        })
        .collect();
    assert_eq!(codes, [("SNR-ENG-406", Some("/data/source/expr"))]);
}

#[test]
fn snr_eng_405_functions_without_a_symbolic_derivative_get_a_numerical_one() {
    let source =
        json!({"kind": "function", "expr": "max(x - 1, 1 - x)", "domain": [-2, 4], "samples": 7});
    let (bundle, cx) = ingest(&source);
    let dys = column(&bundle.unwrap(), "dy");
    assert!((dys[0].unwrap() + 1.0).abs() < 1e-6);
    assert!((dys[6].unwrap() - 1.0).abs() < 1e-6);
    assert_eq!(
        cx.diagnostics().iter().next().unwrap().code.as_str(),
        "SNR-ENG-405"
    );
}

#[test]
fn variables_are_read_from_the_source() {
    let source = json!({"kind": "function", "expr": "a * x^2", "domain": [0, 2], "samples": 3,
        "variables": {"a": 3}});
    let (bundle, _) = ingest(&source);
    let bundle = bundle.unwrap();
    assert_eq!(column(&bundle, "y"), [Some(0.0), Some(3.0), Some(12.0)]);
    assert_eq!(column(&bundle, "dy"), [Some(0.0), Some(6.0), Some(12.0)]);
}

#[test]
fn errors_point_at_the_key_they_are_about() {
    for (source, code, at) in [
        (
            json!({"kind": "function", "expr": "2x", "domain": [0, 1]}),
            "SNR-ENG-400",
            "/data/source/expr",
        ),
        (
            json!({"kind": "function", "expr": "log(x)", "domain": [0, 1]}),
            "SNR-ENG-401",
            "/data/source/expr",
        ),
        (
            json!({"kind": "function", "expr": "x", "domain": [0, 1], "variables": {"pi": 3}}),
            "SNR-ENG-403",
            "/data/source/variables",
        ),
        (
            json!({"kind": "function", "expr": "x", "domain": [0, 1], "samples": 200_000}),
            "SNR-ENG-404",
            "/data/source/samples",
        ),
        (
            json!({"kind": "function", "expr": "x", "domain": [0, 1], "step": 1e-7}),
            "SNR-ENG-404",
            "/data/source/step",
        ),
    ] {
        assert_eq!(
            ingest_error(&source),
            (code.to_owned(), at.to_owned()),
            "{source}"
        );
    }
}

#[test]
fn snr_eng_404_the_evaluation_budget_holds() {
    let budgets = Budgets {
        max_sampling_work: 100,
        ..Budgets::DEFAULT
    };
    let error = sample_function(
        &FunctionSpec::new("x^2", [0.0, 1.0]).with_samples(60),
        &budgets,
        (BundleId(0), FUNCTION_TABLE),
    )
    .unwrap_err();
    assert_eq!(error.diagnostic.code.as_str(), "SNR-ENG-404");
}

#[test]
fn sampling_is_deterministic() {
    let function = FunctionSpec::new("exp(-x^2) * cos(3*x)", [-3.0, 3.0]).with_samples(500);
    let a = sample_function(&function, &Budgets::DEFAULT, (BundleId(0), FUNCTION_TABLE)).unwrap();
    let b = sample_function(&function, &Budgets::DEFAULT, (BundleId(0), FUNCTION_TABLE)).unwrap();
    assert_eq!(
        sonarithm_data::bundle_fingerprint(&a.bundle).unwrap(),
        sonarithm_data::bundle_fingerprint(&b.bundle).unwrap()
    );
    assert_eq!(a.derivative, Derivative::Symbolic);
}

fn compile(spec: &Value) -> Result<Compiled, Failure> {
    let platform = Platform::new();
    let curvasona = Curvasona::new();
    let numisona = Numisona::new();
    let compiler: Compiler<DataBundle> =
        Compiler::new(&[&platform, &curvasona, &numisona]).unwrap();
    compiler.compile(&spec.to_string(), &CancelToken::new())
}

fn example_6_3() -> Value {
    json!({
        "specVersion": "0.1",
        "data": { "source": { "kind": "function", "expr": "sin(x) / x", "domain": [-20, 20], "samples": 2000 } },
        "substrate": { "time": { "pace": { "duration": { "s": 8 } } } },
        "tracks": [{ "id": "f", "mark": "glide", "channels": { "pitch": { "field": "y" }, "brightness": { "field": "dy" } } }],
        "analysis": { "detect": ["critical-points"], "cue": "earcon" }
    })
}

/// 04 §6.3's example compiles: the function is a glide with pitch from `y` and brightness
/// from `dy`, and the `critical-points` detector runs (C03-T03).
#[test]
fn the_04_6_3_function_example_compiles() {
    let spec = example_6_3();
    let compiled = compile(&spec).unwrap();
    let track = &compiled.score.tracks[0];
    assert_eq!(track.id.as_str(), "f");
    assert!(
        track
            .events
            .iter()
            .all(|e| matches!(e, ScoreEvent::Glide(_)))
    );
    assert_ne!(track.events.len(), 0);
    assert!(compiled.score.header.engines.contains_key(&ENGINE));
    assert!((compiled.score.header.duration.0 - 8.0).abs() < 1e-6);
    assert_eq!(compiled.provenance.get("synthetic"), Some(&1.0));
}

/// C03-T03: the critical points reach AUDAXIS's navigation tree as insight nodes, through
/// core annotations only (no engine depends on another, `check-deps`).
#[test]
fn a11y_23_critical_points_are_insight_nodes() {
    let platform = Platform::new();
    let curvasona = Curvasona::new();
    let numisona = Numisona::new();
    let audaxis = Audaxis::new();
    let compiler: Compiler<DataBundle> =
        Compiler::new(&[&platform, &curvasona, &numisona, &audaxis]).unwrap();
    let output = compiler
        .compile(&example_6_3().to_string(), &CancelToken::new())
        .unwrap();
    let tree = output.nav.unwrap();
    let labels: Vec<&str> = tree
        .iter()
        .filter(|(_, node)| matches!(node.kind, NavKind::Insight(_)))
        .filter_map(|(_, node)| node.label.as_deref())
        .collect();
    let count = |label: &str| labels.iter().filter(|&&l| l == label).count();
    assert_eq!(count("zero"), 12, "{labels:?}");
    assert_eq!(count("local maximum"), 4);
    assert_eq!(count("local minimum"), 6);
    assert_eq!(count("hole"), 1);
    assert_eq!(count("horizontal asymptote to the left"), 1);
    assert_eq!(count("horizontal asymptote to the right"), 1);
    let groups: Vec<String> = tree
        .iter()
        .filter_map(|(_, node)| match &node.kind {
            NavKind::InsightGroup(group) => Some(group.analyzer.to_string()),
            _ => None,
        })
        .collect();
    assert_eq!(groups, ["critical-points"]);
    // Every insight lands on a point.
    for (_, node) in tree.iter() {
        if let NavKind::Insight(insight) = &node.kind {
            assert!(insight.target.is_some(), "{:?}", node.label);
        }
    }
}

/// The table has a row at each zero, extremum and inflection, so the glide passes
/// through it and its insight lands on it (C03-T03).
#[test]
fn critical_points_get_their_own_rows() {
    let sampled = sample_function(
        &FunctionSpec::new("x^3 - 3*x", [-3.0, 3.0]).with_samples(7),
        &Budgets::DEFAULT,
        (BundleId(0), FUNCTION_TABLE),
    )
    .unwrap();
    let xs: Vec<f64> = column(&sampled.bundle, "x").into_iter().flatten().collect();
    let root3 = 3.0_f64.sqrt();
    for want in [-root3, -1.0, 0.0, 1.0, root3] {
        assert!(
            xs.iter().any(|&x| (x - want).abs() < 1e-12),
            "{want} in {xs:?}"
        );
    }
    let annotations = function_features(&sampled.bundle, &Budgets::DEFAULT).unwrap();
    let labels: Vec<&str> = annotations.iter().map(|a| a.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "zero",
            "local maximum",
            "zero",
            "inflection point",
            "local minimum",
            "zero"
        ]
    );
    assert!(annotations.iter().all(|a| a.range.len() == 1));
}

/// Critical points on data that is not a function are refused with a warning.
#[test]
fn snr_eng_420_critical_points_need_a_function() {
    let platform = Platform::new();
    let curvasona = Curvasona::new();
    let numisona = Numisona::new();
    let compiler: Compiler<DataBundle> =
        Compiler::new(&[&platform, &curvasona, &numisona]).unwrap();
    let spec = json!({
        "specVersion": "0.1",
        "data": { "source": { "kind": "inline", "values": [{"x": 1, "y": 2}, {"x": 2, "y": 3}] } },
        "tracks": [{ "id": "f", "mark": "tone", "channels": { "pitch": { "field": "y" } } }],
        "analysis": { "detect": ["critical-points"] }
    });
    let output = compiler
        .compile(&spec.to_string(), &CancelToken::new())
        .unwrap();
    assert!(
        output
            .diagnostics
            .iter()
            .any(|d| d.code.as_str() == "SNR-ENG-420")
    );
}

/// The Score of a small function, for review (testing-strategy §4).
#[test]
fn a_parabola_score_snapshot() {
    let spec = json!({
        "specVersion": "0.1", "seed": 3,
        "data": { "source": { "kind": "function", "expr": "x^2 - 1", "domain": [-2, 2], "samples": 9 } },
        "substrate": { "time": { "pace": { "duration": { "s": 4 } } } },
        "tracks": [{ "id": "f", "mark": "glide", "channels": { "pitch": { "field": "y" } } }]
    });
    let mut score = compile(&spec).unwrap().score;
    for version in score.header.engines.values_mut() {
        *version = EngineVersion("*".to_owned());
    }
    insta::assert_snapshot!(score.review_json(&ReviewOptions::default()));
}

/// Without CURVASONA a function source is reported as unavailable, not silently empty.
#[test]
fn snr_comp_function_sources_need_curvasona() {
    let platform = Platform::new();
    let numisona = Numisona::new();
    let compiler: Compiler<DataBundle> = Compiler::new(&[&platform, &numisona]).unwrap();
    let spec = json!({
        "specVersion": "0.1",
        "data": { "source": { "kind": "function", "expr": "x", "domain": [0, 1] } },
        "tracks": [{ "id": "f", "mark": "glide", "channels": { "pitch": { "field": "y" } } }]
    });
    let Err(Failure::Invalid(diagnostics)) =
        compiler.compile(&spec.to_string(), &CancelToken::new())
    else {
        unreachable!("expected a failure");
    };
    assert!(
        diagnostics.iter().any(|d| d.message.contains("curvasona")),
        "{diagnostics:?}"
    );
}

#[test]
fn the_manifest_owns_the_function_source() {
    let manifest = Curvasona::manifest();
    assert_eq!(manifest.id, ENGINE);
    assert_eq!(
        manifest.spec_keys,
        ["data.source.kind=function", "tracks[].audify"]
    );
}

/// A glide breaks at each pole: the table has an empty row there (C03-T02).
#[test]
fn poles_between_samples_get_an_empty_row() {
    let sampled = sample_function(
        &FunctionSpec::new("tan(x)", [-2.0, 2.0]).with_samples(10),
        &Budgets::DEFAULT,
        (BundleId(0), FUNCTION_TABLE),
    )
    .unwrap();
    let xs = column(&sampled.bundle, "x");
    let ys = column(&sampled.bundle, "y");
    // Ten samples, the two poles and the zero (and inflection) at 0.
    assert_eq!(xs.len(), 13);
    let empty: Vec<f64> = xs
        .iter()
        .zip(&ys)
        .filter(|(_, y)| y.is_none())
        .map(|(x, _)| x.unwrap())
        .collect();
    let half_pi = std::f64::consts::FRAC_PI_2;
    assert_eq!(empty.len(), 2);
    assert!((empty[0] + half_pi).abs() < 1e-12 && (empty[1] - half_pi).abs() < 1e-12);
    assert!(sampled.diagnostics.is_empty(), "{:?}", sampled.diagnostics);
    assert_eq!(sampled.scan.singularities.len(), 2);
}

fn sampled(text: &str, domain: [f64; 2], samples: u32, budgets: &Budgets) -> Sampled {
    let function = FunctionSpec::new(text, domain).with_samples(samples);
    sample_function(&function, budgets, (BundleId(0), FUNCTION_TABLE)).unwrap()
}

fn codes_of(sampled: &Sampled) -> Vec<&str> {
    sampled
        .diagnostics
        .iter()
        .map(|d| d.code.as_str())
        .collect()
}

/// Budgets that end a search early, so that the tests are quick.
fn small(scan: u64, search: u64) -> Budgets {
    Budgets {
        scan: ScanBudget {
            max_work: scan,
            ..ScanBudget::DEFAULT
        },
        search: SearchBudget {
            max_work: search,
            ..SearchBudget::DEFAULT
        },
        ..Budgets::DEFAULT
    }
}

#[test]
fn snr_eng_407_a_scan_that_runs_out_says_so() {
    let sampled = sampled(
        "tan(x) + 1/(x - 0.3) + floor(3*x)",
        [-5.0, 5.0],
        1000,
        &small(50_000, 1_000_000_000),
    );
    assert!(sampled.scan.stopped.is_some());
    assert!(
        codes_of(&sampled).contains(&"SNR-ENG-407"),
        "{:?}",
        codes_of(&sampled)
    );
}

/// The one entry for the rest of the domain. What is known of the rest without a search, such
/// as an asymptote to the right, may follow it.
fn the_rest(sampled: &Sampled) -> (Feature, Reason) {
    let found: Vec<(Feature, Reason)> = sampled
        .features
        .iter()
        .filter_map(|feature| match feature.kind {
            FeatureKind::Rest { reason } => Some((*feature, reason)),
            _ => None,
        })
        .collect();
    assert_eq!(found.len(), 1, "{:?}", sampled.features);
    found[0]
}

/// F-316 (1): an expression that costs a lot to search ends at the work it may take, says up
/// to where, and what it found is the start of the whole list, the same on a second run.
#[test]
fn f_316_a_costly_search_ends_at_its_budget() {
    let text = "sin(30*x)*cos(x)*cos(2*x)*cos(3*x)*cos(4*x)";
    let whole = sampled(text, [-3.0, 3.0], 1000, &Budgets::DEFAULT);
    assert!(
        !whole
            .features
            .iter()
            .any(|f| f.kind.label().starts_with("not "))
    );
    let budgets = small(90_000_000, 1_500_000);
    let cut = sampled(text, [-3.0, 3.0], 1000, &budgets);
    let (rest, reason) = the_rest(&cut);
    assert_eq!(reason, Reason::WorkUsed);
    assert_eq!(rest.end, 3.0);
    assert!(rest.x > -3.0 && rest.x < 3.0, "{rest:?}");
    let listed = &cut.features[..cut.features.len() - 1];
    assert_ne!(listed, []);
    let start: Vec<Feature> = whole
        .features
        .iter()
        .filter(|f| f.x < rest.x)
        .copied()
        .collect();
    assert_eq!(listed, start);
    assert_eq!(codes_of(&cut), ["SNR-ENG-407"]);
    let again = sampled(text, [-3.0, 3.0], 1000, &budgets);
    assert_eq!(cut.features, again.features);
    assert_eq!(cut.scan, again.scan);
}

/// F-316 (2): a full list says that it is cut, how many are in it and up to which x.
#[test]
fn f_316_snr_eng_408_a_full_list_says_where_it_ends() {
    let cut = sampled("sin(100*x)", [-10.0, 10.0], 1000, &Budgets::DEFAULT);
    let (rest, reason) = the_rest(&cut);
    assert_eq!(reason, Reason::ListFull);
    // The 1000th and the 1001st are at one place, so the list ends before both.
    assert_eq!(cut.features.len(), 1000);
    assert!((rest.x - 0.4555).abs() < 0.001, "{rest:?}");
    assert_eq!(codes_of(&cut), ["SNR-ENG-408"]);
    let message = &cut.diagnostics.first().unwrap().message;
    assert!(
        message.contains("999 entries") && message.contains("x = 0.4555;"),
        "{message}"
    );
}

/// F-316 (3): a function that is defined everywhere is never called undefined, however
/// little work the scan may take.
#[test]
fn f_316_running_out_of_work_is_not_undefined() {
    let text = (11..20)
        .map(|k| format!("1/(x+{k})"))
        .collect::<Vec<_>>()
        .join("+");
    for work in [0, 1000, 100_000, 300_000] {
        let cut = sampled(&text, [-10.0, 10.0], 5000, &small(work, 250_000_000));
        assert_eq!(cut.undefined, 0);
        assert_eq!(cut.scan.undefined, []);
        assert!(
            cut.features
                .iter()
                .all(|f| f.kind != FeatureKind::Undefined)
        );
        assert_eq!(the_rest(&cut).1, Reason::WorkUsed);
        assert_eq!(codes_of(&cut), ["SNR-ENG-407"]);
    }
    // And one that is undefined somewhere is still said to be, from its samples.
    let cut = sampled("sqrt(x)", [-10.0, 10.0], 1001, &small(0, 0));
    assert_eq!(cut.undefined, 500);
    assert!(codes_of(&cut).contains(&"SNR-ENG-406"));
}

/// F-316: the largest sample count costs an ordinary function nothing.
#[test]
fn f_316_ordinary_functions_are_whole_at_100_000_samples() {
    for text in [
        "x^2",
        "sin(x)/x",
        "exp(-x^2)*cos(3*x)",
        "tan(x)",
        "x^5 - 4*x^3 + 2*x - 1",
        "ln(x^2 + 1)/sqrt(x^2 + 4)",
        // Short, with a second derivative of more than 1300 nodes (F-316 review).
        "sqrt((1+sin(x)^2)/(1+cos(x)^2))/(1+x^2)",
        "x*exp(-x^2/4)*sin(5*x)/sqrt(1+x^2)/(1+exp(-x))",
    ] {
        let whole = sampled(text, [-10.0, 10.0], 100_000, &Budgets::DEFAULT);
        let codes = codes_of(&whole);
        assert!(
            !codes.contains(&"SNR-ENG-407") && !codes.contains(&"SNR-ENG-408"),
            "{text}: {codes:?}"
        );
        assert_eq!(whole.derivative, Derivative::Symbolic, "{text}");
    }
}

/// F-316: a compile of a function source says once that the list is cut.
#[test]
fn f_316_a_compile_says_once_that_the_list_is_cut() {
    let mut spec = example_6_3();
    spec["data"]["source"]["expr"] = json!("sin(100*x)");
    let compiled = compile(&spec).unwrap();
    let codes: Vec<&str> = compiled
        .diagnostics
        .iter()
        .map(|d| d.code.as_str())
        .filter(|code| ["SNR-ENG-407", "SNR-ENG-408"].contains(code))
        .collect();
    assert_eq!(codes, ["SNR-ENG-408"]);
}

/// F-316 review: the analyzer itself says it, for a function that was sampled before, such as
/// the desktop app's datasets: there is no source to say it.
#[test]
fn f_316_the_analyzer_says_that_the_list_is_cut() {
    let cut = sampled("sin(100*x)", [-10.0, 10.0], 1000, &Budgets::DEFAULT);
    let analysis = json!({ "detect": ["critical-points"] });
    let params = SpecFragment::new(SpecPointer::root().key("analysis"), &analysis).unwrap();
    let mut cx = context();
    let analyzer = CriticalPoints {
        budgets: Budgets::DEFAULT,
    };
    let annotations = analyzer
        .analyze(&cut.bundle, &AnalysisRequest::new(&params, &[]), &mut cx)
        .unwrap();
    assert_eq!(annotations.iter().filter(|a| a.is_rest()).count(), 1);
    let codes: Vec<&str> = cx.diagnostics().iter().map(|d| d.code.as_str()).collect();
    assert_eq!(codes, ["SNR-ENG-408"]);
}

/// F-316 review: the compile lists what the function lists, although its table has a row more
/// at each feature: the same points, ending at the same place, with the same derivatives.
#[test]
fn f_316_the_compile_lists_what_the_function_lists() {
    let product = (1..=12)
        .map(|k| format!("sin({k}*x)"))
        .collect::<Vec<_>>()
        .join("*");
    let sampling = |max| Budgets {
        max_sampling_work: max,
        ..Budgets::DEFAULT
    };
    let mut limited = 0;
    for (text, domain, budgets) in [
        ("x^3 - 3*x", [-3.0, 3.0], Budgets::DEFAULT),
        ("tan(x) + sqrt(x)", [-5.0, 5.0], Budgets::DEFAULT),
        ("sin(100*x)", [-10.0, 10.0], Budgets::DEFAULT),
        // The scan ends early, the search ends early, or both derivatives are numerical.
        (
            "tan(x) + 1/(x - 0.3) + floor(3*x)",
            [-5.0, 5.0],
            small(300_000, 250_000_000),
        ),
        (product.as_str(), [0.1, 3.0], small(90_000_000, 1_500_000)),
        (product.as_str(), [0.1, 3.0], small(90_000_000, 600_000)),
        (product.as_str(), [0.1, 3.0], sampling(600_000)),
    ] {
        let shown = sampled(text, domain, 1000, &budgets);
        let (compiled, _) = table_features(&shown.bundle, &budgets).unwrap();
        let rows = feature_rows(&shown.bundle, &shown.features, &budgets);
        let listed: Vec<(&str, Option<f64>, Option<u64>)> = shown
            .features
            .iter()
            .zip(rows)
            .map(|(feature, row)| {
                // The rest has its place for a value.
                let place = matches!(feature.kind, FeatureKind::Rest { .. }).then_some(feature.x);
                (feature.kind.label(), feature.y.or(place), row)
            })
            .collect();
        let found: Vec<(&str, Option<f64>, Option<u64>)> = compiled
            .iter()
            .map(|a| (a.label.as_str(), a.value, Some(a.range.start)))
            .collect();
        assert_eq!(listed, found, "{text} with {budgets:?}");
        limited += usize::from(
            shown
                .features
                .iter()
                .any(|f| f.kind.label().starts_with("not ")),
        );
    }
    assert_eq!(limited, 3);
    // A step grid can end before its domain does, and slow places cost more on one of the two.
    let step = FunctionSpec {
        step: Some(0.0111),
        ..FunctionSpec::new(
            "exp(x)*sin(9*x)+sin(2000000*sin(1000000000*x))*0.00001",
            [0.0, 10.0],
        )
    };
    for work in [100_000, 200_000, 300_000] {
        let budgets = small(90_000_000, work);
        let shown = sample_function(&step, &budgets, (BundleId(0), FUNCTION_TABLE)).unwrap();
        let (compiled, _) = table_features(&shown.bundle, &budgets).unwrap();
        let listed: Vec<&str> = shown.features.iter().map(|f| f.kind.label()).collect();
        let found: Vec<&str> = compiled.iter().map(|a| a.label.as_str()).collect();
        assert_eq!(listed, found);
        assert!(the_rest(&shown).0.x < 10.0);
    }
    let last = sampled(&product, [0.1, 3.0], 1000, &sampling(600_000));
    assert_eq!(
        last.derivative,
        Derivative::Numeric(NoDerivative::TooMuchWork)
    );
}

/// F-316 review: far from 0, a costly second derivative still gives the inflections where they
/// are: it is evaluated at fewer points, and never replaced.
#[test]
fn f_316_a_costly_second_derivative_places_the_inflections() {
    let text = "exp(-(x-100000)/5)*sin(3*(x-100000))*cos(x-100000)/(1+(x-100000)^2)";
    let whole = sampled(text, [100_000.0, 100_010.0], 5000, &Budgets::DEFAULT);
    // Too little to look at f'' at every point.
    let budgets = small(90_000_000, 3_000_000);
    let calculus = Calculus::new(whole.expr.clone());
    assert!(calculus.d2_work() * 5000 > budgets.search.looking());
    let few = sampled(text, [100_000.0, 100_010.0], 5000, &budgets);
    assert!(
        whole
            .features
            .iter()
            .filter(|f| f.kind == FeatureKind::Inflection)
            .count()
            > 8
    );
    assert_eq!(whole.features.len(), few.features.len());
    for (a, b) in whole.features.iter().zip(&few.features) {
        assert!(a.kind == b.kind && (a.x - b.x).abs() < 1e-6, "{a:?}, {b:?}");
    }
}

/// F-316 review: nothing is spent on f'' where the function is undefined or flat, so what
/// comes after such a stretch is still found.
#[test]
fn f_316_undefined_and_flat_stretches_cost_no_search() {
    let budgets = small(90_000_000, 20_000_000);
    for (text, domain) in [
        (
            "sqrt(x)*sin(x)*cos(2*x)*cos(5*x)*exp(-x/5)*tanh(x)/(1+x^2)/sqrt(1+cos(x)^2)",
            [-90.0, 10.0],
        ),
        (
            "exp(-x^4)*sin(3*x)*cos(2*x)*cos(5*x)*tanh(x)/(1+x^2)/sqrt(1+cos(x)^2)",
            [-100.0, 100.0],
        ),
    ] {
        let whole = sampled(text, domain, 5000, &Budgets::DEFAULT);
        let calculus = Calculus::new(whole.expr.clone());
        assert!(
            calculus.d2_work() * 4500 > budgets.search.looking(),
            "{text}"
        );
        let few = sampled(text, domain, 5000, &budgets);
        assert!(whole.features.len() > 20, "{text}");
        let kinds = |s: &Sampled| {
            s.features
                .iter()
                .map(|f| f.kind.label())
                .collect::<Vec<_>>()
        };
        assert_eq!(kinds(&few), kinds(&whole), "{text}");
        for (a, b) in whole.features.iter().zip(&few.features) {
            assert!((a.x - b.x).abs() < 1e-6, "{text}: {a:?}, {b:?}");
        }
    }
}

/// F-316 review: the message says where a list ends also on a narrow or a far domain.
#[test]
fn f_316_the_place_has_the_digits_of_its_domain() {
    assert_eq!(place(0.455_530_9, [-10.0, 10.0]), "0.4555");
    assert_eq!(place(1.623_4e-5, [0.0, 1e-4]), "0.00001623");
    assert_eq!(place(10_000_010.51, [1e7, 1e7 + 20.0]), "10000010.51");
    assert_eq!(place(-0.000_001, [-1.0, 1.0]), "0");
    assert_eq!(place(-1e200, [-1e200, 1e200]), "-1.00000e200");
}

/// F-316 review: more jumps than a list holds do not end the spans outside the pitch window.
#[test]
fn f_316_many_jumps_do_not_end_the_offscreen_spans() {
    let jumps = sampled("floor(x)", [0.0, 1500.0], 6001, &Budgets::DEFAULT);
    let spans = offscreen_features(&jumps.bundle, [0.0, 1200.0], &Budgets::DEFAULT);
    let kinds: Vec<&str> = spans.iter().map(|f| f.kind.label()).collect();
    assert_eq!(kinds, ["above the window"]);
    let many = sampled("sin(400*x)", [-10.0, 10.0], 20_000, &Budgets::DEFAULT);
    let spans = offscreen_features(&many.bundle, [-0.5, 0.5], &Budgets::DEFAULT);
    assert_eq!(spans.len(), 1001);
    let rest = spans.last().unwrap();
    assert_eq!(rest.kind.label(), "not listed");
    let said = offscreen_diagnostic(&spans, [-10.0, 10.0]).unwrap();
    assert_eq!(said.code.as_str(), "SNR-ENG-408");
}

/// F-316 review: a table with rows left out has another domain, so it is searched at its own
/// rows, and the note about its grid is not part of the data's fingerprint.
#[test]
fn f_316_a_table_with_rows_left_out_is_searched_at_its_own_rows() {
    let whole = sampled("x^2 - 1", [-2.0, 2.0], 401, &Budgets::DEFAULT);
    let table = whole.bundle.primary().unwrap();
    let note = &table.schema().metadata()[META_GRID];
    assert!(!META_GRID.starts_with("snr."));
    let xs: Vec<f64> = table
        .column("x")
        .unwrap()
        .as_primitive::<Float64Type>()
        .values()
        .to_vec();
    assert_eq!(noted_grid(note, &xs, &Budgets::DEFAULT).unwrap().len(), 401);
    let right: Vec<f64> = xs.iter().copied().filter(|x| *x >= 0.5).collect();
    let gap: Vec<f64> = xs
        .iter()
        .copied()
        .filter(|x| (x - 0.5).abs() > 0.1)
        .collect();
    for rows in [&right, &gap, &Vec::new()] {
        assert_eq!(noted_grid(note, rows, &Budgets::DEFAULT), None);
    }
    for text in ["", "[]", r#"{"domain":["0","NaN"]}"#, r#"{"domain":[0,1]}"#] {
        assert_eq!(noted_grid(text, &xs, &Budgets::DEFAULT), None, "{text}");
    }
    let step = FunctionSpec {
        step: Some(0.1),
        ..FunctionSpec::new("x", [0.0, 0.3])
    };
    let points: Vec<f64> = Grid::new([0.0, 0.3], None, Some(0.1), &Budgets::DEFAULT)
        .unwrap()
        .points()
        .collect();
    assert_eq!(
        noted_grid(&grid_note(&step), &points, &Budgets::DEFAULT),
        Some(points)
    );
}

/// F-316 review: the price of an expression does not depend on a few round places of its
/// domain, and counts what is slow there.
#[test]
fn f_316_slow_operations_are_priced_wherever_they_are() {
    let work = |text: &str, domain: [f64; 2]| {
        let expr = Expr::parse(text, &BTreeMap::new(), &Limits::DEFAULT).unwrap();
        let xs: Vec<f64> = Grid::new(domain, Some(1001), None, &Budgets::DEFAULT)
            .unwrap()
            .points()
            .collect();
        (expr.work(), expr.on(&xs).work())
    };
    // Slow at the samples, which are whole numbers, and fast between them.
    let (fixed, there) = work(
        "sin(1000000000*exp(-1000000000*(x-floor(x))))",
        [0.0, 1000.0],
    );
    assert_eq!(there, fixed + 22);
    // 0 at every quarter of the domain, and far beyond a million between them.
    let (fixed, there) = work("sin(1000000000*(x - floor(x)))", [0.0, 4.0]);
    assert_eq!(there, fixed + 22);
    // Products of numbers below the normal range.
    let (fixed, there) = work("1e-310*x*x*x", [0.97, 1.0]);
    assert_eq!(there, fixed + 3 * 13);
    let (fixed, there) = work("sin(100*x)*x/7", [-10.0, 10.0]);
    assert_eq!(there, fixed);
}

#[test]
fn every_column_has_the_same_length() {
    let sampled = sample_function(
        &FunctionSpec::new("1 / x", [-1.0, 1.0]).with_samples(11),
        &Budgets::DEFAULT,
        (BundleId(0), FUNCTION_TABLE),
    )
    .unwrap();
    let table = sampled.bundle.primary().unwrap();
    assert_eq!(table.column("y").unwrap().len(), 11);
    assert_eq!(table.column("y").unwrap().null_count(), 1);
    assert_eq!(sampled.undefined, 1);
}
