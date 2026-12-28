// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Functions through the facade (C03-T07): `read_function`, its critical-point list and the
//! spec that plays it with CURVASONA's cues.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration test; clippy treats its helpers as non-test code"
)]

use arrow_array::Float64Array;
use sonarithm::score::{ScoreEvent, ScoreTrack};
use sonarithm::{FunctionSpec, Sonarithm, Spec, read_function};
use sonarithm_curvasona::cues::CUE_TRACK;
use sonarithm_curvasona::suite::CURVES;

fn cue_track(score: &sonarithm::Score) -> Option<&ScoreTrack> {
    score.tracks.iter().find(|t| t.id.as_str() == CUE_TRACK)
}

#[test]
fn a_function_lists_its_critical_points_as_text() {
    let function = read_function(&FunctionSpec::new("x^3 - 3*x", [-3.0, 3.0])).unwrap();
    let texts: Vec<String> = function
        .critical_points()
        .into_iter()
        .map(|p| p.text)
        .collect();
    assert_eq!(
        texts,
        [
            "zero at x = -1.7321",
            "local maximum at x = -1, y = 2",
            "zero at x = 0",
            "inflection point at x = 0, y = 0",
            "local minimum at x = 1, y = -2",
            "zero at x = 1.7321",
        ]
    );
    assert_eq!(
        function.summary(),
        "f(x) = x^3 - 3*x from x = -3 to 3, 1000 samples: 3 zeros, 1 local maximum, \
         1 inflection point, 1 local minimum"
    );
    // To announce, what was found comes first.
    assert_eq!(
        function.spoken(),
        "3 zeros, 1 local maximum, 1 inflection point, 1 local minimum. \
         f(x) = x^3 - 3*x from x = -3 to 3, 1000 samples"
    );
    assert_eq!(function.expr(), "x^3 - 3*x");
}

#[test]
fn spans_and_asymptotes_read_as_text() {
    let function = read_function(&FunctionSpec::new("1/x", [-2.0, 2.0])).unwrap();
    let texts: Vec<String> = function
        .critical_points()
        .into_iter()
        .map(|p| p.text)
        .collect();
    assert!(
        texts.contains(&"vertical asymptote at x = 0".to_owned()),
        "{texts:?}"
    );
    let sqrt = read_function(&FunctionSpec::new("sqrt(1 - x^2)", [-2.0, 2.0])).unwrap();
    let points = sqrt.critical_points();
    let undefined: Vec<&str> = points
        .iter()
        .filter(|p| p.kind == "undefined")
        .map(|p| p.text.as_str())
        .collect();
    assert_eq!(
        undefined,
        ["undefined from x = -2 to -1", "undefined from x = 1 to 2"]
    );
    assert!(
        points
            .iter()
            .all(|p| p.kind != "undefined" || p.end.is_some())
    );
}

#[test]
fn an_expression_that_cannot_be_read_is_a_coded_error_at_its_key() {
    let err = read_function(&FunctionSpec::new("2x", [0.0, 1.0])).unwrap_err();
    let diagnostics = err.diagnostics();
    let first = diagnostics.iter().next().unwrap();
    assert_eq!(first.code.as_str(), "SNR-ENG-400");
    assert_eq!(
        first.location.as_ref().map(ToString::to_string).as_deref(),
        Some("/data/source/expr")
    );
}

/// A source read without a spec meets the spec validator's rules (`SNR-SPEC-051`), so
/// the app and Python never sample `samples: 0` as two points or pick `step` silently.
#[test]
fn a_source_the_spec_validator_refuses_is_refused_without_a_spec_too() {
    let mut few = FunctionSpec::new("x", [0.0, 1.0]);
    few.samples = Some(1);
    let mut both = FunctionSpec::new("x", [0.0, 1.0]);
    both.samples = Some(100);
    both.step = Some(0.01);
    for source in [few, both, FunctionSpec::new("x", [1.0, 0.0])] {
        let err = read_function(&source).unwrap_err();
        let first = err.diagnostics().iter().next().cloned().unwrap();
        assert_eq!(first.code.as_str(), "SNR-SPEC-051", "{source:?}: {err}");
    }
    let mut fine = FunctionSpec::new("x", [0.0, 1.0]);
    fine.samples = Some(2);
    assert!(
        read_function(&fine).is_ok(),
        "2 samples is the minimum, not an error"
    );
}

/// A11Y-24, A11Y-28: the critical-point list is a text equivalent of the cues. On every
/// curve of the 40-curve suite, each earcon of `curvasona.cues` comes from a row within one
/// grid step of an entry of the list (inside it, for a span), and the list has at least as many entries
/// with cues as there are earcons (cues closer than 150 ms merge).
#[test]
fn a11y_28_the_critical_point_list_is_a_text_equivalent_of_the_cues() {
    let snr = Sonarithm::new();
    for curve in &CURVES {
        let function = read_function(&FunctionSpec::new(curve.expr, curve.domain))
            .unwrap_or_else(|e| panic!("{}: {e}", curve.name));
        let compiled = snr
            .compile(&function.spec())
            .unwrap_or_else(|e| panic!("{}: {e}\n{:#?}", curve.name, e.diagnostics()));
        let table = function.bundle().primary().unwrap();
        let column = table.column("x").unwrap();
        let xs = column.as_any().downcast_ref::<Float64Array>().unwrap();
        let points = function.critical_points();
        // The grid step of the default 1000 samples.
        let step = (curve.domain[1] - curve.domain[0]) / 999.0;
        let earcons: Vec<_> = cue_track(compiled.score())
            .map(|track| {
                track
                    .events
                    .iter()
                    .filter_map(|event| match event {
                        ScoreEvent::Earcon(earcon) => Some(earcon),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default();
        let cued = points
            .iter()
            .filter(|p| !p.kind.starts_with("horizontal asymptote"))
            .count();
        assert!(
            earcons.len() <= cued,
            "{}: {} cues, {cued} cued entries",
            curve.name,
            earcons.len()
        );
        for earcon in earcons {
            let row = earcon.src.unwrap_or_else(|| panic!("{}", curve.name)).row;
            let x = xs.value(usize::try_from(row).unwrap());
            // A point's cue is at its nearest row (its own row, for the points the source
            // adds a row at); a span's at its first row inside it.
            assert!(
                points
                    .iter()
                    .any(|p| (p.x - x).abs() <= step
                        || p.end.is_some_and(|end| p.x <= x && x <= end)),
                "{}: a cue at x = {x} has no entry in {points:?}",
                curve.name
            );
        }
    }
}

#[test]
fn a_function_spec_plays_as_a_glide_with_cues_and_curvasona_in_the_header() {
    let function = read_function(&FunctionSpec::new("x^2 - 1", [-2.0, 2.0])).unwrap();
    let compiled = Sonarithm::new().compile(&function.spec()).unwrap();
    let summary = compiled.summary();
    assert!(summary.engines.contains_key("curvasona"));
    assert!((summary.duration_s - sonarithm::FUNCTION_DURATION_S).abs() < 0.5);
    let cues = summary
        .tracks
        .iter()
        .find(|t| t.id == CUE_TRACK)
        .unwrap_or_else(|| panic!("{summary:#?}"));
    assert_eq!(cues.earcons, 3);
}

/// CURVASONA joins only the compiles that use it, so a spec without a function, an
/// `audify` track or critical-point detection compiles as before: no CURVASONA in its
/// header, and the warning that context cues need AUDAXIS (`SNR-COMP-023`) still there.
#[test]
fn specs_that_do_not_use_curvasona_compile_without_it() {
    let spec = Spec::from_json_str(
        r#"{ "specVersion": "0.1",
        "data": { "source": { "kind": "inline", "values": [
            { "day": 1, "temp": 8.5 }, { "day": 2, "temp": 9.25 }, { "day": 3, "temp": 7.0 } ] } },
        "substrate": { "time": { "field": "day" } },
        "tracks": [{ "id": "temps", "mark": "tone", "channels": { "pitch": { "field": "temp" } } }] }"#,
    )
    .unwrap();
    let compiled = Sonarithm::new().compile(&spec).unwrap();
    assert!(!compiled.summary().engines.contains_key("curvasona"));
    assert!(
        compiled
            .diagnostics()
            .iter()
            .any(|d| d.code.as_str() == "SNR-COMP-023")
    );
    assert!(
        Sonarithm::new()
            .engines()
            .iter()
            .any(|engine| engine.id.as_str() == "curvasona")
    );
}

/// SDR-31: a data file's series audifies through the facade (CURVASONA joins for the
/// `audify` mark), with the calculator's readout as Info and the calculator re-exported.
#[test]
fn sdr_31_an_audify_track_on_inline_data_reports_the_speedup() {
    let values: Vec<String> = (0..200)
        .map(|i| format!(r#"{{ "t": {i}, "v": {} }}"#, (f64::from(i) * 0.3).sin()))
        .collect();
    let spec = Spec::from_json_str(format!(
        r#"{{ "specVersion": "0.4",
        "data": {{ "source": {{ "kind": "inline", "values": [{}] }} }},
        "substrate": {{ "time": {{ "field": "t" }} }},
        "tracks": [{{ "id": "a", "mark": "audify", "audify": {{ "k": 100 }} }}] }}"#,
        values.join(",")
    ))
    .unwrap();
    let compiled = Sonarithm::new()
        .compile(&spec)
        .unwrap_or_else(|e| panic!("{e}\n{:#?}", e.diagnostics()));
    assert_eq!(compiled.summary().tracks[0].audifications, 1);
    let readout = compiled
        .diagnostics()
        .iter()
        .find(|d| d.code.as_str() == "SNR-ENG-460")
        .unwrap();
    assert!(
        readout.message.starts_with("Audification: k = 100,"),
        "{readout}"
    );
    let speedup = sonarithm::audify_speedup(1.0, 200, 100.0);
    assert!((speedup.duration.0 - 2.0).abs() < 1e-12);
    assert!((sonarithm::SEISMIC_K - 2200.0).abs() < f64::EPSILON);
}

/// F-198: reading and compiling a function fits the 1 MB stack of a Windows main thread,
/// where the CLI and Python run it, even in a debug build. Before the compiled form was
/// boxed, an `Expr` was about 19 KB and sampling alone needed more than 1 MB.
#[test]
fn a_function_reads_and_compiles_on_a_1_mb_stack() {
    assert!(std::mem::size_of::<sonarithm_curvasona::Expr>() < 1024);
    std::thread::Builder::new()
        .stack_size(1024 * 1024)
        .spawn(|| {
            let function = read_function(&FunctionSpec::new("x^3 - 3*x", [-3.0, 3.0])).unwrap();
            let compiled = Sonarithm::new().compile(&function.spec()).unwrap();
            assert_eq!(compiled.score().tracks.len(), 2, "the glide and the cues");
        })
        .unwrap()
        .join()
        .unwrap();
}

/// The cubic's earcons as `(t, row)`, in time order.
fn cubic_earcons() -> (Vec<(f64, u64)>, sonarithm::Compiled) {
    let function = read_function(&FunctionSpec::new("x^3 - 3*x", [-3.0, 3.0])).unwrap();
    let compiled = Sonarithm::new().compile(&function.spec()).unwrap();
    let earcons = cue_track(compiled.score())
        .unwrap()
        .events
        .iter()
        .filter_map(|event| match event {
            ScoreEvent::Earcon(earcon) => Some((earcon.t.0, earcon.src.unwrap().row)),
            _ => None,
        })
        .collect();
    (earcons, compiled)
}

/// F-200, #441: a function's time follows x, so each cue sounds exactly at
/// (x − min)/(max − min) · T for the x of its row, whatever rows the source adds at
/// critical points: exactly for every cue of the cubic. On the 40-curve suite a cue that
/// merged with an earlier one keeps the earlier time and names the higher-priority point's
/// row (RFC-0007 §2's 150 ms merge window, ADR-0029), so there it may sound up to 150 ms
/// before that row's time.
#[test]
fn f_200_cue_times_follow_x_exactly() {
    let snr = Sonarithm::new();
    let check = |expr: &str, domain: [f64; 2], exact: bool| {
        let function = read_function(&FunctionSpec::new(expr, domain)).unwrap();
        let compiled = snr.compile(&function.spec()).unwrap();
        let table = function.bundle().primary().unwrap();
        let column = table.column("x").unwrap();
        let xs = column.as_any().downcast_ref::<Float64Array>().unwrap();
        let earcons = cue_track(compiled.score())
            .map(|track| track.events.clone())
            .unwrap_or_default();
        let mut count = 0;
        for event in &earcons {
            let ScoreEvent::Earcon(earcon) = event else {
                continue;
            };
            let x = xs.value(usize::try_from(earcon.src.unwrap().row).unwrap());
            let want = (x - domain[0]) / (domain[1] - domain[0]) * sonarithm::FUNCTION_DURATION_S;
            let on_time = (earcon.t.0 - want).abs() < 1e-9;
            let merged = earcon.t.0 <= want && want - earcon.t.0 < 0.15 + 1e-9;
            assert!(
                on_time || (!exact && merged),
                "{expr}: a cue at x = {x} sounds at {} s, not {want} s",
                earcon.t.0
            );
            count += 1;
        }
        count
    };
    // The cubic: zeros at ±√3 and 0 (with the inflection), extrema at ±1.
    assert_eq!(check("x^3 - 3*x", [-3.0, 3.0], true), 5);
    for curve in &CURVES {
        check(curve.expr, curve.domain, false);
    }
}

/// F-200: each cue sounds when the glide reaches its point. An earcon's time is, bit for
/// bit, the glide breakpoint time of the row it names.
#[test]
fn f_200_each_earcon_sounds_at_its_rows_glide_breakpoint() {
    let (earcons, compiled) = cubic_earcons();
    let glide = compiled
        .score()
        .tracks
        .iter()
        .flat_map(|track| &track.events)
        .find_map(|event| match event {
            ScoreEvent::Glide(glide) => Some(glide),
            _ => None,
        })
        .unwrap();
    let start = glide.src.unwrap().start;
    for (t, row) in earcons {
        let index = usize::try_from(row - start).unwrap();
        let breakpoint = glide.curve[index].t.0;
        assert_eq!(
            t.to_bits(),
            breakpoint.to_bits(),
            "row {row}: {t} != {breakpoint}"
        );
    }
}

/// F-191, C03-T08: a function's text comes from the catalogue (function.ftl). English is
/// what the CLI prints; the pseudo-locale transforms every word of it, so none is
/// hard-coded.
#[test]
fn f_191_function_text_comes_from_the_catalogue() {
    let function = read_function(&FunctionSpec::new("x^3 - 3*x", [-3.0, 3.0])).unwrap();
    let english: Vec<String> = function
        .critical_points()
        .into_iter()
        .map(|p| p.text)
        .collect();
    let pseudo = function
        .critical_points_in(sonarithm_i18n::PSEUDO_LOCALE)
        .unwrap();
    assert_eq!(pseudo.len(), english.len());
    for (p, e) in pseudo.iter().zip(&english) {
        assert_ne!(&p.text, e);
        sonarithm_i18n::check_pseudo(&p.text).unwrap_or_else(|issue| panic!("{issue}: {}", p.text));
    }
    let summary = function.summary_in(sonarithm_i18n::PSEUDO_LOCALE).unwrap();
    sonarithm_i18n::check_pseudo(&summary).unwrap_or_else(|issue| panic!("{issue}: {summary}"));
    assert!(!summary.contains("local maximum"), "{summary}");
}

/// F-191, C03-T08: AUDAXIS announces a critical point's insight with the catalogue's name
/// for it (`insight-critical-points-local-minimum`), so another locale says it in its own
/// words; English is unchanged.
#[test]
fn f_191_critical_point_insights_are_announced_from_the_catalogue() {
    use sonarithm_audaxis::announce::{Composer, Settings};
    use sonarithm_core::nav::NavKind;
    use sonarithm_i18n::{Localizer, PSEUDO_LOCALE, SOURCE_LOCALE};

    let snr = Sonarithm::builder()
        .with_default_engines()
        .with_navigation()
        .build()
        .unwrap();
    let function = read_function(&FunctionSpec::new("x^2 - 1", [-2.0, 2.0])).unwrap();
    let compiled = snr.compile(&function.spec()).unwrap();
    let tree = compiled.nav().unwrap();
    let node = tree
        .iter()
        .find(|(_, n)| {
            matches!(n.kind, NavKind::Insight(_)) && n.label.as_deref() == Some("local minimum")
        })
        .map(|(id, _)| id)
        .unwrap();
    let english = Localizer::new(SOURCE_LOCALE).unwrap();
    let said = Composer::new(&english, Settings::default())
        .node(tree, node)
        .unwrap();
    assert!(said.speech.contains("local minimum"), "{}", said.speech);
    let pseudo = Localizer::new(PSEUDO_LOCALE).unwrap();
    let said = Composer::new(&pseudo, Settings::default())
        .node(tree, node)
        .unwrap();
    assert!(!said.speech.contains("local minimum"), "{}", said.speech);
}

/// F-316: where the list ends is said where the numbers are: in the summary, in the list's
/// last entry and by the explorer, whose count leaves that entry out.
#[test]
fn f_316_a_cut_list_says_so_where_it_counts() {
    use sonarithm_audaxis::announce::{Composer, Settings, Verbosity};
    use sonarithm_core::nav::NavKind;
    use sonarithm_i18n::{Localizer, PSEUDO_LOCALE, SOURCE_LOCALE};

    let function = read_function(&FunctionSpec::new("sin(100*x)", [-10.0, 10.0])).unwrap();
    let points = function.critical_points();
    let last = points.last().unwrap();
    assert_eq!(last.kind, "not listed");
    assert_eq!(last.text, "not listed from x = 0.4555 to 10");
    let summary = function.summary();
    assert!(
        summary.ends_with(", only up to x = 0.4555. The list is full; there are more after that"),
        "{summary}"
    );
    assert!(!summary.contains("1 not listed"), "{summary}");
    let spoken = function.spoken();
    assert!(
        spoken.ends_with(
            ", only up to x = 0.4555. The list is full; there are more after that. \
             f(x) = sin(100*x) from x = -10 to 10, 1000 samples"
        ),
        "{spoken}"
    );
    let pseudo = function.spoken_in(PSEUDO_LOCALE).unwrap();
    sonarithm_i18n::check_pseudo(&pseudo).unwrap_or_else(|issue| panic!("{issue}: {pseudo}"));
    let pseudo = function.summary_in(PSEUDO_LOCALE).unwrap();
    sonarithm_i18n::check_pseudo(&pseudo).unwrap_or_else(|issue| panic!("{issue}: {pseudo}"));

    let snr = Sonarithm::builder()
        .with_default_engines()
        .with_navigation()
        .build()
        .unwrap();
    let compiled = snr.compile(&function.spec()).unwrap();
    let tree = compiled.nav().unwrap();
    let english = Localizer::new(SOURCE_LOCALE).unwrap();
    // Verbose says the positions too.
    let settings = Settings {
        verbosity: Verbosity::Verbose,
        ..Settings::default()
    };
    let mut composer = Composer::new(&english, settings);
    let mut say = |found: &dyn Fn(&sonarithm_core::nav::NavNode) -> bool| {
        let (id, _) = tree.iter().find(|(_, node)| found(node)).unwrap();
        composer.node(tree, id).unwrap().speech
    };
    let group = say(&|n| matches!(n.kind, NavKind::InsightGroup(_)));
    assert!(group.contains("999 insights up to"), "{group}");
    let all = say(&|n| matches!(n.kind, NavKind::Insights));
    assert!(all.contains("999 insights up to"), "{all}");
    let rest =
        say(&|n| matches!(n.kind, NavKind::Insight(_)) && n.label.as_deref() == Some("not listed"));
    assert!(rest.contains("more from here on, not listed"), "{rest}");
    assert!(!rest.contains("no value"), "{rest}");
    // The entry is not counted in the positions either, and has none.
    assert!(!rest.contains(" of "), "{rest}");
    let first = say(&|n| {
        matches!(n.kind, NavKind::Insight(_)) && n.label.as_deref() == Some("local maximum")
    });
    assert!(first.contains(" of 999"), "{first}");
}

/// F-316 review: with a second detector, whose list is whole, the heading over both does not
/// give the place where the first one ends.
#[test]
fn f_316_two_lists_of_insights_have_no_common_end() {
    use sonarithm_audaxis::announce::{Composer, Settings};
    use sonarithm_core::nav::NavKind;
    use sonarithm_i18n::{Localizer, SOURCE_LOCALE};

    let snr = Sonarithm::builder()
        .with_default_engines()
        .with_navigation()
        .build()
        .unwrap();
    let function = read_function(&FunctionSpec::new("sin(100*x)", [-10.0, 10.0])).unwrap();
    let mut spec: serde_json::Value = serde_json::from_str(function.spec().text()).unwrap();
    spec["analysis"]["detect"] = serde_json::json!(["critical-points", "extrema"]);
    let compiled = snr.compile(&Spec::from_value(&spec)).unwrap();
    let tree = compiled.nav().unwrap();
    let english = Localizer::new(SOURCE_LOCALE).unwrap();
    let (id, _) = tree
        .iter()
        .find(|(_, node)| matches!(node.kind, NavKind::Insights))
        .unwrap();
    let said = Composer::new(&english, Settings::default())
        .node(tree, id)
        .unwrap()
        .speech;
    assert!(said.contains("insights, not all"), "{said}");
    assert!(!said.contains("up to"), "{said}");
}

/// F-316 review: the counts in the summary are of what comes before the end of the list, spans
/// outside the pitch window included.
#[test]
fn f_316_the_summary_counts_no_span_after_the_end() {
    let spec = FunctionSpec::new("sin(100*x)", [-10.0, 10.0]).with_samples(10_000);
    let function = read_function(&spec).unwrap().with_window(Some([-0.5, 0.5]));
    let points = function.critical_points();
    let rest = points.iter().find(|p| p.kind == "not listed").unwrap();
    assert!(points.iter().all(|p| p.x <= rest.x), "{rest:?}");
    let above = points
        .iter()
        .filter(|p| p.kind == "above the window")
        .count();
    assert!((160..=172).contains(&above), "{above}");
    let summary = function.summary();
    assert!(
        summary.contains(&format!("{above} spans above the window")),
        "{summary}"
    );
}

/// F-316: a function that needs more computing than a search may take says where the search
/// ended and why.
#[test]
fn f_316_a_search_that_ran_out_says_so_in_the_summary() {
    let text = format!("sin(1000*x)*{}", vec!["cos(x)"; 60].join("*"));
    let spec = FunctionSpec::new(&text, [-10.0, 10.0]).with_samples(3000);
    let function = read_function(&spec).unwrap();
    let points = function.critical_points();
    let rest = points.iter().find(|p| p.kind == "not searched").unwrap();
    assert!(rest.text.starts_with("not searched from x = "), "{rest:?}");
    assert_eq!(rest.end, Some(10.0));
    let summary = function.summary();
    assert!(summary.contains(", only up to x = "), "{summary}");
    assert!(
        summary
            .ends_with("The rest was not searched, because this function takes too much computing"),
        "{summary}"
    );
    assert!(!summary.contains("1 not searched"), "{summary}");
    // Announced, the reason comes before the expression, which is shortened and said to be;
    // the summary to read has all of it.
    let spoken = function.spoken();
    assert!(
        spoken.ends_with(&format!(
            "because this function takes too much computing. f(x), shortened, starts with \
             sin(1000*x)*{}, from x = -10 to 10, 3000 samples",
            ["cos(x)"; 7].join("*")
        )),
        "{spoken}"
    );
    assert!(summary.contains(function.expr()), "{summary}");
}

/// A function with nothing to list says so first.
#[test]
fn a_function_with_no_critical_points_says_so_first() {
    let function = read_function(&FunctionSpec::new("x^2", [1.0, 2.0])).unwrap();
    assert_eq!(function.critical_points().len(), 0);
    assert_eq!(
        function.spoken(),
        "No critical points. f(x) = x^2 from x = 1 to 2, 1000 samples"
    );
    assert_eq!(
        function.summary(),
        "f(x) = x^2 from x = 1 to 2, 1000 samples: no critical points"
    );
}

/// F-316 review: the explorer says where the list ends, whatever a filter or a sort leaves of
/// the points there.
#[test]
fn f_316_the_end_of_the_list_is_said_with_a_filter_or_a_sort() {
    use sonarithm_audaxis::announce::{Composer, Settings};
    use sonarithm_core::nav::NavKind;
    use sonarithm_i18n::{Localizer, SOURCE_LOCALE};

    let snr = Sonarithm::builder()
        .with_default_engines()
        .with_navigation()
        .build()
        .unwrap();
    let function = read_function(&FunctionSpec::new("sin(100*x)", [-10.0, 10.0])).unwrap();
    let plain: serde_json::Value = serde_json::from_str(function.spec().text()).unwrap();
    let mut right = plain.clone();
    right["tracks"][0]["filter"] = serde_json::json!({ "expr": "x > 5" });
    let mut left = plain.clone();
    left["tracks"][0]["filter"] = serde_json::json!({ "expr": "x < 0" });
    let english = Localizer::new(SOURCE_LOCALE).unwrap();
    let mut sorted = plain.clone();
    sorted["transform"] = serde_json::json!([{ "op": "sort", "field": "y" }]);
    for spec in [plain, right, left, sorted] {
        let compiled = snr.compile(&Spec::from_value(&spec)).unwrap();
        let tree = compiled.nav().unwrap();
        let (id, _) = tree
            .iter()
            .find(|(_, node)| matches!(node.kind, NavKind::InsightGroup(_)))
            .unwrap();
        let said = Composer::new(&english, Settings::default())
            .node(tree, id)
            .unwrap()
            .speech;
        assert!(said.contains("999 insights up to 0.45"), "{said}: {spec}");
    }
}

/// C03-T08: a function with names that stand for numbers is told by them. Before, `a*x` with
/// a = 1 and with a = 2 had the same summary, announcement and dataset name.
#[test]
fn c03_t08_the_values_of_a_function_are_in_its_texts() {
    let line = |a: f64| {
        read_function(
            &FunctionSpec::new("a*x + b - 1", [-2.0, 2.0])
                .with_variable("a", a)
                .with_variable("b", 0.5)
                .with_variable("unused", 9.0),
        )
        .unwrap()
    };
    assert_eq!(line(2.0).title(), "f(x) = a*x + b - 1 with a = 2, b = 0.5");
    assert_ne!(line(1.0).title(), line(2.0).title());
    assert_eq!(
        line(2.0).summary(),
        "f(x) = a*x + b - 1 with a = 2, b = 0.5 from x = -2 to 2, 1000 samples: 1 zero"
    );
    assert_eq!(
        line(2.0).spoken(),
        "1 zero. f(x) = a*x + b - 1 with a = 2, b = 0.5 from x = -2 to 2, 1000 samples"
    );
    // A small value never reads as 0.
    assert_eq!(
        line(0.000_025).title(),
        "f(x) = a*x + b - 1 with a = 0.000025, b = 0.5"
    );
    // Many are counted where they are spoken, and written where they are read.
    let mut many = FunctionSpec::new("a*x + b + c + d", [0.0, 1.0]);
    for (name, value) in [("a", 1.0), ("b", 2.0), ("c", 3.0), ("d", 4.0)] {
        many = many.with_variable(name, value);
    }
    let many = read_function(&many).unwrap();
    assert_eq!(many.title(), "f(x) = a*x + b + c + d with 4 values");
    assert!(many.spoken().contains("c + d with 4 values from"));
    assert!(
        many.summary()
            .contains("with a = 1, b = 2, c = 3, d = 4 from")
    );
    // Without values nothing changes.
    let plain = read_function(&FunctionSpec::new("x", [0.0, 1.0])).unwrap();
    assert_eq!(plain.title(), "f(x) = x");
}

/// C03-T08: a step below the four digits of a coordinate is not "a step of 0".
#[test]
fn c03_t08_a_small_step_is_said_with_its_digits() {
    let mut fine = FunctionSpec::new("x", [0.0, 0.01]);
    fine.step = Some(0.000_02);
    let summary = read_function(&fine).unwrap().summary();
    assert!(summary.contains("a step of 0.00002"), "{summary}");
}
