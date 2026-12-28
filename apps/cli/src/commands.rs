// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The commands. Each one calls the facade and formats what it returns; none holds
//! business logic (02 §3 rule 6).

use std::fmt::Write as _;
use std::io::Read as _;
use std::path::{Component, Path, PathBuf};

use serde::Serialize;
use serde_json::{Value, json};
use sonarithm::query::{Answer, QueryError, Question, Statistic};
use sonarithm::score::{Score, ScoreEvent};
use sonarithm::{
    AudioFormat, Compiled, Diagnostics, Mark, Normalization, RenderManifest, RenderOptions,
    Rendered, SchemaKind, Severity, Sonarithm, Spec, WavEncoding,
};

use crate::cli::{
    Checked, Command, Devices, FormatArg, Inspect, MarkArg, Migrate, Output, Play, Query, Quick,
    Render, Schema, SpecCommand, StatArg, StudyCommand, Suggest,
};
use crate::output::{Counts, Exit, Out, counts, error, json_value, line, raw, shown};

/// Runs the parsed command line.
pub(crate) fn run(command: &Command, out: Out) -> Exit {
    match command {
        Command::Render(args) => render(args, out),
        Command::Play(args) => play(args, out),
        Command::Devices(args) => devices(args, out),
        Command::Validate(args) => validate(args, out),
        Command::Inspect(args) => inspect(args, out),
        Command::Lint(args) => lint(args, out),
        Command::Query(args) => query(args, out),
        Command::Suggest(args) => suggest(args, out),
        Command::Quick(args) => quick(args, out),
        Command::Schema(args) => schema(args),
        Command::Spec(SpecCommand::Migrate(args)) => migrate(args, out),
        Command::Study(StudyCommand::Check(args)) => crate::study::check(args, out),
        Command::Study(StudyCommand::Run(args)) => crate::study::run(args, out),
    }
}

/// A spec file's name (never its directory, P8), text and directory.
struct Source {
    name: String,
    text: String,
    base: PathBuf,
}

/// The last path component, for messages and output.
fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.to_string_lossy().into_owned(),
        |name| name.to_string_lossy().into_owned(),
    )
}

fn read_source(path: &Path) -> Result<Source, String> {
    if path == Path::new("-") {
        let mut text = String::new();
        std::io::stdin()
            .read_to_string(&mut text)
            .map_err(|err| format!("standard input cannot be read: {err}"))?;
        return Ok(Source {
            name: "stdin.json".to_owned(),
            text,
            base: PathBuf::from("."),
        });
    }
    let name = file_name(path);
    let text =
        std::fs::read_to_string(path).map_err(|err| format!("`{name}` cannot be read: {err}"))?;
    // A bare file name has the empty path as its parent: the current directory.
    let base = path
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf);
    Ok(Source { name, text, base })
}

impl Source {
    fn spec(&self) -> Result<Spec, Diagnostics> {
        Spec::from_json_str(self.text.clone())
            .map(|spec| spec.with_name(&self.name).with_base_dir(&self.base))
            .map_err(|err| err.diagnostics())
    }
}

/// A command that could not start: the spec or data cannot be read.
fn unreadable(out: Out, name: &str, message: &str) -> Exit {
    if out.json() {
        json_value(&json!({ "spec": name, "ok": false, "error": message, "diagnostics": [] }));
    } else {
        error(message);
    }
    Exit::Errors
}

#[derive(Serialize)]
struct Checked_<'a> {
    spec: &'a str,
    ok: bool,
    counts: Counts,
    diagnostics: &'a Diagnostics,
}

fn validate(args: &Checked, out: Out) -> Exit {
    let source = match read_source(&args.spec) {
        Ok(source) => source,
        Err(message) => return unreadable(out, &file_name(&args.spec), &message),
    };
    let diagnostics = match source.spec() {
        Ok(spec) => spec.validate(),
        Err(diagnostics) => diagnostics,
    };
    let exit = Exit::of(&diagnostics, args.deny_warnings);
    if out.json() {
        json_value(&Checked_ {
            spec: &source.name,
            ok: !diagnostics.has_errors(),
            counts: Counts::of(&diagnostics),
            diagnostics: &diagnostics,
        });
        return exit;
    }
    let verdict = if diagnostics.has_errors() {
        "is not valid"
    } else {
        "is valid"
    };
    line(format!(
        "{} {verdict}: {}.",
        source.name,
        counts(&diagnostics)
    ));
    out.diagnostics(&source.name, &source.text, &diagnostics, args.verbose);
    hint_verbose(out, &diagnostics, args.verbose);
    exit
}

/// Points at `--verbose` when Info diagnostics were left out.
fn hint_verbose(out: Out, diagnostics: &Diagnostics, verbose: bool) {
    if !verbose && diagnostics.iter().any(|d| d.severity == Severity::Info) {
        out.note("--verbose lists the applied defaults and automatic choices.");
    }
}

/// Why a command produced no result.
enum Failed {
    /// Spec, data or engine diagnostics.
    Diagnostics(Diagnostics),
    /// An error that carries no diagnostic, such as a file that cannot be read.
    Message(String),
}

impl From<sonarithm::Error> for Failed {
    fn from(err: sonarithm::Error) -> Self {
        let diagnostics = err.diagnostics();
        if diagnostics.is_empty() {
            Self::Message(err.to_string())
        } else {
            Self::Diagnostics(diagnostics)
        }
    }
}

/// Compiles a spec.
fn compile(source: &Source) -> Result<Compiled, Failed> {
    let spec = source.spec().map_err(Failed::Diagnostics)?;
    Ok(Sonarithm::new().compile(&spec)?)
}

/// Compiles a spec with navigation (AUDAXIS) registered, for the two commands that write no
/// Score: `lint`, whose job is to report everything about a design, a reference tone that
/// AUDAXIS had to leave out included (`SNR-ENG-105`, ADR-0032), and `query`, whose answers come from the navigation tree. The
/// other commands keep their registration, so their Scores do not change.
fn compile_with_navigation(source: &Source) -> Result<Compiled, Failed> {
    let spec = source.spec().map_err(Failed::Diagnostics)?;
    let sonarithm = Sonarithm::builder()
        .with_default_engines()
        .with_navigation()
        .build()
        .map_err(Failed::from)?;
    Ok(sonarithm.compile(&spec)?)
}

#[derive(Serialize)]
struct Inspected<'a> {
    spec: &'a str,
    ok: bool,
    summary: Option<sonarithm::Summary>,
    description: Option<sonarithm::Description>,
    /// With `--describe`: what the description is worded from. Its format is experimental.
    #[serde(skip_serializing_if = "Option::is_none")]
    facts: Option<sonarithm::FactList>,
    #[serde(skip_serializing_if = "Option::is_none")]
    function: Option<FunctionJson>,
    counts: Counts,
    diagnostics: &'a Diagnostics,
    #[serde(skip_serializing_if = "Option::is_none")]
    score: Option<&'a Score>,
}

/// The description, or in words that the spec's levels leave none: silence would read as
/// "there is nothing in this data".
fn print_description(compiled: &Compiled) {
    let description = compiled.describe();
    if description.l1.is_empty() && description.l2.is_empty() {
        line(
            "No description: `analysis.describe.levels` in the spec asks for neither L1 nor L2, and L3 is not available yet.",
        );
        return;
    }
    line("Description:");
    raw(&description.to_string());
}

fn inspect(args: &Inspect, out: Out) -> Exit {
    let checked = &args.checked;
    if let Some(chart) = chart_file(&checked.spec) {
        return inspect_chart(args, chart, out);
    }
    let source = match read_source(&checked.spec) {
        Ok(source) => source,
        Err(message) => return unreadable(out, &file_name(&checked.spec), &message),
    };
    let compiled = match compile(&source) {
        Ok(compiled) => Ok(compiled),
        Err(Failed::Diagnostics(diagnostics)) => Err(diagnostics),
        Err(Failed::Message(message)) => return unreadable(out, &source.name, &message),
    };
    let diagnostics = match &compiled {
        Ok(compiled) => compiled.diagnostics().clone(),
        Err(diagnostics) => diagnostics.clone(),
    };
    let exit = Exit::of(&diagnostics, checked.deny_warnings);
    // A function source's critical points, as text (C03-T07).
    let function = source
        .spec()
        .ok()
        .and_then(|spec| sonarithm::Function::from_spec(&spec))
        .and_then(Result::ok);
    if out.json() {
        let compiled = compiled.as_ref().ok();
        json_value(&Inspected {
            spec: &source.name,
            ok: compiled.is_some(),
            summary: compiled.map(Compiled::summary),
            description: compiled.map(Compiled::describe),
            facts: compiled.filter(|_| args.describe).map(Compiled::facts),
            function: function.as_ref().map(FunctionJson::of),
            counts: Counts::of(&diagnostics),
            diagnostics: &diagnostics,
            score: compiled.filter(|_| args.tree).map(Compiled::score),
        });
        return exit;
    }
    match &compiled {
        Ok(compiled) => {
            print_summary(compiled);
            print_function(function.as_ref(), compiled);
            if args.describe {
                print_description(compiled);
            }
            if args.tree {
                raw(&outline(compiled.score(), out.drawn()));
            }
        }
        Err(_) => line(format!(
            "{} did not compile: {}.",
            source.name,
            counts(&diagnostics)
        )),
    }
    out.diagnostics(&source.name, &source.text, &diagnostics, checked.verbose);
    hint_verbose(out, &diagnostics, checked.verbose);
    exit
}

/// File extensions that hold charts and never specs.
const CHART_EXTENSIONS: [&str; 7] = ["xlsx", "pptx", "docx", "svg", "pdf", "html", "htm"];

/// The chart in `path`, when it is a chart file rather than a spec (C01-T12): a file with a
/// chart extension, or any other file PLOTSONA reads that is not a JSON spec.
fn chart_file(path: &Path) -> Option<Result<sonarithm::Chart, sonarithm::Error>> {
    if path == Path::new("-") {
        return None;
    }
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    if CHART_EXTENSIONS.contains(&extension.as_str()) {
        return Some(sonarithm::read_chart(path));
    }
    let bytes = std::fs::read(path).ok()?;
    if let Ok(Value::Object(object)) = serde_json::from_slice::<Value>(&bytes)
        && object.contains_key("specVersion")
    {
        return None;
    }
    sonarithm::read_chart(path).ok().map(Ok)
}

#[derive(Serialize)]
struct InspectedChart<'a> {
    chart: &'a str,
    ok: bool,
    summary: String,
    template: Option<&'static str>,
    report: &'a sonarithm::ExtractionReport,
    #[serde(skip_serializing_if = "Option::is_none")]
    score: Option<sonarithm::Summary>,
    counts: Counts,
    diagnostics: &'a Diagnostics,
}

/// `inspect` for a chart file: the extraction report, the summary sentence of 10 §5 from the
/// catalogue, and the Score its chart-type template gives.
fn inspect_chart(
    args: &Inspect,
    chart: Result<sonarithm::Chart, sonarithm::Error>,
    out: Out,
) -> Exit {
    let checked = &args.checked;
    let name = file_name(&checked.spec);
    let chart = match chart {
        Ok(chart) => chart,
        Err(err) => {
            let diagnostics = err.diagnostics();
            if out.json() {
                json_value(&json!({
                    "chart": name, "ok": false, "error": err.to_string(), "diagnostics": diagnostics,
                }));
            } else {
                error(&format!("`{name}` cannot be read as a chart."));
                out.diagnostics(&name, "", &diagnostics, checked.verbose);
            }
            return Exit::Errors;
        }
    };
    let report = chart.report();
    let mut diagnostics = Diagnostics::new();
    for diagnostic in &report.diagnostics {
        diagnostics.push(diagnostic.clone());
    }
    let compiled = chart.spec().map(|spec| Sonarithm::new().compile(&spec));
    match &compiled {
        Some(Ok(compiled)) => diagnostics.extend(compiled.diagnostics().clone()),
        Some(Err(err)) => diagnostics.extend(err.diagnostics()),
        None => {}
    }
    let exit = Exit::of(&diagnostics, checked.deny_warnings);
    let compiled = compiled.and_then(Result::ok);
    if out.json() {
        json_value(&InspectedChart {
            chart: &name,
            ok: true,
            summary: chart.summary(),
            template: chart.template(),
            report,
            score: compiled.as_ref().map(Compiled::summary),
            counts: Counts::of(&diagnostics),
            diagnostics: &diagnostics,
        });
        return exit;
    }
    let kind = report
        .chart_type
        .and_then(|t| serde_json::to_value(t).ok())
        .and_then(|t| t.as_str().map(|t| format!(", a {t} chart")))
        .unwrap_or_default();
    line(format!(
        "{name}: {}{kind}, read by {}.",
        report.container.name(),
        report.extractor
    ));
    line(format!("{}.", chart.summary()));
    for series in &report.series {
        let class = serde_json::to_value(series.class)
            .ok()
            .and_then(|c| c.as_str().map(str::to_owned))
            .unwrap_or_default();
        let mut text = format!("Series {}: {} points, {class}", series.name, series.points);
        if series.missing > 0 {
            let _ = write!(text, ", {} missing", series.missing);
        }
        if let Some(confidence) = series.confidence {
            let _ = write!(text, ", confidence {confidence:.2}");
        }
        if let Some(residual) = series.residual {
            let _ = write!(text, ", residual {:.3} %", residual * 100.0);
        }
        line(format!("{text}."));
    }
    match (chart.template(), &compiled) {
        (Some(template), Some(compiled)) => {
            line(format!("Template: {template}."));
            print_summary(compiled);
        }
        (Some(template), None) => line(format!("Template: {template}; it did not compile.")),
        (None, _) => line("No chart-type template plays this chart yet; write a spec's tracks."),
    }
    out.diagnostics(&name, "", &diagnostics, checked.verbose);
    hint_verbose(out, &diagnostics, checked.verbose);
    exit
}

/// The summary as sentences, one fact per line.
fn print_summary(compiled: &Compiled) {
    let summary = compiled.summary();
    line(format!(
        "{}: spec version {}, {} mode, seed {}.",
        summary.spec,
        summary.spec_version,
        mode_name(summary.mode),
        summary.seed
    ));
    line(format!("Duration: {:.3} seconds.", summary.duration_s));
    let engines: Vec<String> = summary
        .engines
        .iter()
        .map(|(id, version)| format!("{id} {version}"))
        .collect();
    line(format!("Engines: {}.", engines.join(", ")));
    for track in &summary.tracks {
        let mut text = format!(
            "Track {}: {} track, {} events",
            track.id,
            role_name(track.role),
            track.events
        );
        let mut kinds = Vec::new();
        for (count, one, many) in [
            (track.notes, "note", "notes"),
            (track.glides, "glide", "glides"),
            (track.earcons, "earcon", "earcons"),
            (track.speech, "speech event", "speech events"),
            (track.audifications, "audified series", "audified series"),
        ] {
            if count > 0 {
                kinds.push(format!("{count} {}", if count == 1 { one } else { many }));
            }
        }
        if !kinds.is_empty() {
            let _ = write!(text, " ({})", kinds.join(", "));
        }
        if let (Some(start), Some(end)) = (track.start_s, track.end_s) {
            let _ = write!(text, ", {start:.3} to {end:.3} seconds");
        }
        if let Some([low, high]) = track.pitch_range_hz {
            let _ = write!(text, ", pitch {low:.2} to {high:.2} Hz");
        }
        if track.estimated > 0 {
            let _ = write!(text, ", {} from estimated data", track.estimated);
        }
        let _ = write!(text, ", instrument {}.", track.instrument);
        line(text);
    }
    if let Some(hash) = &summary.score_hash {
        line(format!("Score hash: {hash}."));
    }
    line(format!("Diagnostics: {}.", counts(compiled.diagnostics())));
}

fn mode_name(mode: sonarithm::Mode) -> &'static str {
    match mode {
        sonarithm::Mode::Analysis => "analysis",
        sonarithm::Mode::Presentation => "presentation",
        sonarithm::Mode::Monitoring => "monitoring",
    }
}

fn role_name(role: sonarithm::TrackRole) -> &'static str {
    match role {
        sonarithm::TrackRole::Data => "data",
        sonarithm::TrackRole::Context => "context",
        sonarithm::TrackRole::Earcon => "earcon",
        sonarithm::TrackRole::Speech => "speech",
        sonarithm::TrackRole::Monitor => "monitoring",
    }
}

/// Every event as an outline: indented in plain text, drawn with box characters on a
/// terminal.
fn outline(score: &Score, drawn: bool) -> String {
    let mut text = String::from("Score\n");
    let count = score.tracks.len();
    for (index, track) in score.tracks.iter().enumerate() {
        let last_track = index + 1 == count;
        let (branch, stem) = match (drawn, last_track) {
            (false, _) => ("  ", "    "),
            (true, false) => ("├─ ", "│  "),
            (true, true) => ("└─ ", "   "),
        };
        let _ = writeln!(
            text,
            "{branch}Track {} ({} events)",
            track.id,
            track.events.len()
        );
        let events = track.events.len();
        for (i, event) in track.events.iter().enumerate() {
            let leaf = match (drawn, i + 1 == events) {
                (false, _) => "",
                (true, false) => "├─ ",
                (true, true) => "└─ ",
            };
            let _ = writeln!(text, "{stem}{leaf}{}", event_line(event));
        }
    }
    text
}

fn hz(cents: sonarithm::units::Cents) -> f64 {
    cents.to_hz().0
}

fn event_line(event: &ScoreEvent) -> String {
    match event {
        ScoreEvent::Note(note) => {
            let mut line = format!(
                "note at {:.3} s for {:.3} s, {:.2} Hz",
                note.t.0,
                note.dur.0,
                hz(note.pitch)
            );
            if note.taps > 1 {
                let _ = write!(line, ", {} taps", note.taps);
            }
            if let Some(row) = note.src {
                let _ = write!(line, ", row {}", row.row);
            }
            if let Some(conf) = note.conf {
                let _ = write!(line, ", confidence {:.2}", f32::from(conf));
            }
            line
        }
        ScoreEvent::Glide(glide) => {
            let (first, last) = (glide.curve.first(), glide.curve.last());
            let mut line = format!(
                "glide from {:.3} to {:.3} s, {} points",
                glide.t0.0,
                glide.t1.0,
                glide.curve.len()
            );
            if let (Some(first), Some(last)) = (first, last) {
                let _ = write!(line, ", {:.2} to {:.2} Hz", hz(first.pitch), hz(last.pitch));
            }
            line
        }
        ScoreEvent::Earcon(earcon) => {
            let kind = serde_json::to_value(earcon.kind)
                .ok()
                .and_then(|v| v.as_str().map(str::to_owned))
                .unwrap_or_default();
            format!("earcon {kind} at {:.3} s", earcon.t.0)
        }
        ScoreEvent::Speech(speech) => format!("speech at {:.3} s: {}", speech.t.0, speech.text),
        other => format!("event at {:.3} s", other.start().0),
    }
}

/// The render options a command line asks for.
fn render_options(audio: &Output) -> RenderOptions {
    let mut options = RenderOptions::new();
    if let Some(format) = audio.format {
        options = options.with_format(match format {
            FormatArg::Wav => AudioFormat::Wav(WavEncoding::Pcm24),
            FormatArg::Flac => AudioFormat::Flac,
        });
    }
    if let Some(hz) = audio.sample_rate {
        options = options.with_sample_rate(hz);
    }
    if audio.preserve_level {
        options = options.with_normalization(Normalization::Preserve);
    }
    if audio.no_cues {
        options = options.without_cues();
    }
    if audio.stems {
        options = options.with_stems();
    }
    options
}

/// What `render` and `quick -o` print in JSON.
#[derive(Serialize)]
struct RenderedJson<'a> {
    audio: &'a str,
    manifest_file: String,
    cues: Option<String>,
    manifest: &'a RenderManifest,
}

impl<'a> RenderedJson<'a> {
    fn of(rendered: &'a Rendered) -> Self {
        Self {
            audio: &rendered.manifest.output.file,
            manifest_file: file_name(&rendered.manifest_path),
            cues: rendered.cues.as_deref().map(file_name),
            manifest: &rendered.manifest,
        }
    }
}

/// Renders `compiled` to `path`, announcing it as a text line first (11 §2: progress as
/// text lines, never a spinner).
fn write_audio_files(
    out: Out,
    compiled: &Compiled,
    path: &Path,
    audio: &Output,
) -> Result<Rendered, String> {
    if !out.json() {
        line(format!("Rendering {} ...", file_name(path)));
    }
    Sonarithm::new()
        .render_to_file(compiled, path, &render_options(audio))
        .map_err(|err| err.to_string())
}

/// "Wrote temps.flac: 3.25 seconds at 48000 Hz, -16.0 LUFS, true peak -9.1 dBTP. Also
/// wrote temps.render.json and temps.cues.vtt."
fn print_rendered(rendered: &Rendered) {
    let manifest = &rendered.manifest;
    let output = &manifest.output;
    let loudness = output.integrated_lufs.map_or_else(
        || "silent".to_owned(),
        |lufs| format!("{lufs:.1} LUFS integrated"),
    );
    line(format!(
        "Wrote {}: {:.2} seconds at {} Hz, {loudness}, true peak {:.1} dBTP.",
        output.file, manifest.render.duration_s, manifest.render.sample_rate, output.true_peak_dbtp
    ));
    let mut also = vec![file_name(&rendered.manifest_path)];
    if let Some(cues) = &rendered.cues {
        also.push(file_name(cues));
    }
    also.extend(rendered.stems.iter().map(|stem| file_name(stem)));
    line(format!("Also wrote {}.", also.join(" and ")));
    if output.limited_frames > 0 {
        line(format!(
            "The master limiter reduced the level in {} frames.",
            output.limited_frames
        ));
    }
}

#[derive(Serialize)]
struct RenderJson<'a> {
    spec: &'a str,
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    rendered: Option<RenderedJson<'a>>,
    counts: Counts,
    diagnostics: &'a Diagnostics,
}

/// The spec with the command line's data file and seed applied.
fn overridden(source: &Source, data: Option<&Path>, seed: Option<u64>) -> Result<Spec, Failed> {
    let spec = source.spec().map_err(Failed::Diagnostics)?;
    if data.is_none() && seed.is_none() {
        return Ok(spec);
    }
    let mut value: Value = serde_json::from_str(spec.text())
        .map_err(|err| Failed::Message(format!("{} is not JSON: {err}", source.name)))?;
    if let Some(seed) = seed {
        value["seed"] = json!(seed);
    }
    if let Some(data) = data {
        let relative = relative_path(&source.base, data).ok_or_else(|| {
            Failed::Message(format!(
                "`{}` cannot be read, or cannot be named relative to the spec (on another drive)",
                file_name(data)
            ))
        })?;
        value["data"]["source"] = json!({ "kind": "file", "path": relative });
    }
    Ok(Spec::from_value(&value)
        .with_name(&source.name)
        .with_base_dir(&source.base))
}

fn render(args: &Render, out: Out) -> Exit {
    let source = match read_source(&args.spec) {
        Ok(source) => source,
        Err(message) => return unreadable(out, &file_name(&args.spec), &message),
    };
    let compiled = overridden(&source, args.data.as_deref(), args.seed)
        .and_then(|spec| Ok(Sonarithm::new().compile(&spec)?));
    let (compiled, mut diagnostics) = match compiled {
        Ok(compiled) => {
            let diagnostics = compiled.diagnostics().clone();
            (Some(compiled), diagnostics)
        }
        Err(Failed::Diagnostics(diagnostics)) => (None, diagnostics),
        Err(Failed::Message(message)) => return unreadable(out, &source.name, &message),
    };
    let mut exit = Exit::of(&diagnostics, args.deny_warnings);
    let mut rendered = None;
    if let (Some(compiled), Exit::Success) = (&compiled, exit) {
        match write_audio_files(out, compiled, &args.output, &args.audio) {
            Ok(done) => {
                diagnostics.extend(done.diagnostics.clone());
                rendered = Some(done);
            }
            Err(message) => {
                if out.json() {
                    json_value(
                        &json!({ "spec": source.name, "ok": false, "error": message, "diagnostics": diagnostics }),
                    );
                } else {
                    error(&message);
                }
                return Exit::Errors;
            }
        }
        exit = Exit::of(&diagnostics, args.deny_warnings);
    }
    if out.json() {
        json_value(&RenderJson {
            spec: &source.name,
            ok: rendered.is_some(),
            rendered: rendered.as_ref().map(RenderedJson::of),
            counts: Counts::of(&diagnostics),
            diagnostics: &diagnostics,
        });
        return exit;
    }
    match &rendered {
        Some(rendered) => print_rendered(rendered),
        None if compiled.is_some() => line(format!(
            "{} has warnings and --deny-warnings is set; nothing was written.",
            source.name
        )),
        None => line(format!(
            "{} did not compile: {}.",
            source.name,
            counts(&diagnostics)
        )),
    }
    out.diagnostics(&source.name, &source.text, &diagnostics, args.verbose);
    hint_verbose(out, &diagnostics, args.verbose);
    exit
}

#[derive(Serialize)]
struct PlayJson<'a> {
    spec: &'a str,
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    played: Option<crate::play::Played>,
    counts: Counts,
    diagnostics: &'a Diagnostics,
}

fn play(args: &Play, out: Out) -> Exit {
    let source = match read_source(&args.spec) {
        Ok(source) => source,
        Err(message) => return unreadable(out, &file_name(&args.spec), &message),
    };
    let compiled = overridden(&source, args.data.as_deref(), args.seed)
        .and_then(|spec| Ok(Sonarithm::new().compile(&spec)?));
    let (compiled, diagnostics) = match compiled {
        Ok(compiled) => {
            let diagnostics = compiled.diagnostics().clone();
            (Some(compiled), diagnostics)
        }
        Err(Failed::Diagnostics(diagnostics)) => (None, diagnostics),
        Err(Failed::Message(message)) => return unreadable(out, &source.name, &message),
    };
    let exit = Exit::of(&diagnostics, args.deny_warnings);
    let mut played = None;
    if let (Some(compiled), Exit::Success) = (&compiled, exit) {
        // Diagnostics come first, so a screen reader hears warnings before the sound.
        if !out.json() {
            out.diagnostics(&source.name, &source.text, &diagnostics, args.verbose);
        }
        let settings = crate::play::Playback {
            name: &source.name,
            device: args.device.as_deref(),
            speed: args.speed,
            json: out.json(),
            osc: args.osc.as_deref(),
            midi_out: args.midi_out.as_deref(),
        };
        match crate::play::play(compiled, args.backend, &settings) {
            Ok(done) => played = Some(done),
            Err(message) => return unreadable(out, &source.name, &message),
        }
    }
    if out.json() {
        json_value(&PlayJson {
            spec: &source.name,
            ok: played.is_some(),
            played,
            counts: Counts::of(&diagnostics),
            diagnostics: &diagnostics,
        });
        return exit;
    }
    match (&compiled, &played) {
        (_, Some(_)) => {}
        (Some(_), None) => line(format!(
            "{} has warnings and --deny-warnings is set; nothing was played.",
            source.name
        )),
        (None, _) => line(format!(
            "{} did not compile: {}.",
            source.name,
            counts(&diagnostics)
        )),
    }
    if played.is_none() {
        out.diagnostics(&source.name, &source.text, &diagnostics, args.verbose);
    }
    hint_verbose(out, &diagnostics, args.verbose);
    exit
}

#[derive(Serialize)]
struct DeviceJson {
    id: String,
    name: String,
    is_default: bool,
    sample_rate: Option<u32>,
    channels: Option<u16>,
}

fn devices(args: &Devices, out: Out) -> Exit {
    if args.midi {
        return midi_ports(out);
    }
    let devices = match crate::play::devices(args.backend) {
        Ok(devices) => devices,
        Err(message) => return unreadable(out, "devices", &message),
    };
    if out.json() {
        let list: Vec<DeviceJson> = devices
            .iter()
            .map(|d| DeviceJson {
                id: d.id.clone(),
                name: d.name.clone(),
                is_default: d.is_default,
                sample_rate: d.sample_rate,
                channels: d.channels,
            })
            .collect();
        json_value(&json!({ "ok": true, "devices": list }));
        return Exit::Success;
    }
    line(match devices.len() {
        0 => "No output devices.".to_owned(),
        1 => "1 output device:".to_owned(),
        n => format!("{n} output devices:"),
    });
    for device in &devices {
        let mut facts = Vec::new();
        if device.is_default {
            facts.push("default".to_owned());
        }
        if let Some(rate) = device.sample_rate {
            facts.push(format!("{rate} Hz"));
        }
        if let Some(channels) = device.channels {
            facts.push(format!(
                "{channels} {}",
                if channels == 1 { "channel" } else { "channels" }
            ));
        }
        if facts.is_empty() {
            line(format!("{}.", device.name));
        } else {
            line(format!("{}: {}.", device.name, facts.join(", ")));
        }
    }
    Exit::Success
}

#[derive(Serialize)]
struct Linted<'a> {
    spec: &'a str,
    ok: bool,
    /// Always `false` since C05-T07: the perceptual lint runs. Kept so the JSON shape does
    /// not change for readers of the earlier stub.
    stub: bool,
    counts: Counts,
    diagnostics: Diagnostics,
}

/// The lint findings: the lint pass's (`SNR-LINT-*`, ADR-0032), every other diagnostic that
/// carries a rule `lint` governs (SDR-14's flagged concept from NUMISONA, and the SDR-17
/// reference tone AUDAXIS left out, under their own codes), and
/// any error, which stops the compile before lint can say anything.
fn lint_findings(all: &Diagnostics) -> Diagnostics {
    let mut kept = Diagnostics::new();
    for diagnostic in all {
        let governed = diagnostic
            .rules
            .iter()
            .any(|rule| sonarithm::LINT_RULES.contains(&rule.as_str()));
        if diagnostic.code.as_str().starts_with("SNR-LINT-")
            || governed
            || diagnostic.severity == sonarithm::Severity::Error
        {
            kept.push(diagnostic.clone());
        }
    }
    kept
}

fn lint(args: &Checked, out: Out) -> Exit {
    let source = match read_source(&args.spec) {
        Ok(source) => source,
        Err(message) => return unreadable(out, &file_name(&args.spec), &message),
    };
    let compiled = match compile_with_navigation(&source) {
        Ok(compiled) => compiled.diagnostics().clone(),
        Err(Failed::Diagnostics(diagnostics)) => diagnostics,
        Err(Failed::Message(message)) => return unreadable(out, &source.name, &message),
    };
    // The perceptual lint (C05-T07): its findings, at their levels, decide the exit code.
    let diagnostics = lint_findings(&compiled);
    let exit = Exit::of(&diagnostics, args.deny_warnings);
    let findings = shown(&diagnostics, args.verbose);
    if out.json() {
        json_value(&Linted {
            spec: &source.name,
            ok: !diagnostics.has_errors(),
            stub: false,
            counts: Counts::of(&diagnostics),
            diagnostics: findings,
        });
        return exit;
    }
    line(format!("{}: {}.", source.name, counts(&diagnostics)));
    out.diagnostics(&source.name, &source.text, &diagnostics, args.verbose);
    exit
}

impl StatArg {
    fn question(self) -> Question {
        match self {
            Self::Minimum => Question::Minimum,
            Self::Maximum => Question::Maximum,
            Self::Range => Question::Range,
            Self::Mean => Question::Statistic(Statistic::Mean),
            Self::Median => Question::Statistic(Statistic::Median),
            Self::Mode => Question::Statistic(Statistic::Mode),
            Self::StandardDeviation => Question::Statistic(Statistic::StandardDeviation),
            Self::Sum => Question::Statistic(Statistic::Sum),
            Self::Count => Question::Statistic(Statistic::Count),
        }
    }
}

#[derive(Serialize)]
struct QueriedJson<'a> {
    spec: &'a str,
    ok: bool,
    answers: Vec<Answer>,
    counts: Counts,
    diagnostics: &'a Diagnostics,
}

/// The answers to the command line's questions, series by series.
fn answers(compiled: &Compiled, args: &Query) -> Result<Vec<Answer>, QueryError> {
    let queries = compiled.queries()?;
    let series = match &args.series {
        Some(name) => queries.named(name)?,
        None => queries.series(),
    };
    if series.is_empty() {
        return Err(QueryError::NoSeries);
    }
    let mut questions: Vec<Question> = args.stat.iter().map(|stat| stat.question()).collect();
    if questions.is_empty() && args.at.is_none() {
        questions.extend(Question::ALL);
    }
    questions.extend(args.at.clone().map(Question::ValueAt));
    series
        .into_iter()
        .flat_map(|id| questions.iter().map(move |question| (id, question)))
        .map(|(id, question)| queries.ask(id, question))
        .collect()
}

/// `query` (C05-T06): each answer is one line, with the rows it cites (A11Y-24).
fn query(args: &Query, out: Out) -> Exit {
    let checked = &args.checked;
    let source = match read_source(&checked.spec) {
        Ok(source) => source,
        Err(message) => return unreadable(out, &file_name(&checked.spec), &message),
    };
    let (compiled, diagnostics) = match compile_with_navigation(&source) {
        Ok(compiled) => {
            let diagnostics = compiled.diagnostics().clone();
            (Some(compiled), diagnostics)
        }
        Err(Failed::Diagnostics(diagnostics)) => (None, diagnostics),
        Err(Failed::Message(message)) => return unreadable(out, &source.name, &message),
    };
    let exit = Exit::of(&diagnostics, checked.deny_warnings);
    let answers = match compiled.as_ref().map(|compiled| answers(compiled, args)) {
        Some(Ok(answers)) => answers,
        Some(Err(err)) => return unreadable(out, &source.name, &err.to_string()),
        None => Vec::new(),
    };
    if out.json() {
        json_value(&QueriedJson {
            spec: &source.name,
            ok: compiled.is_some(),
            answers,
            counts: Counts::of(&diagnostics),
            diagnostics: &diagnostics,
        });
        return exit;
    }
    if compiled.is_none() {
        line(format!(
            "{} did not compile: {}.",
            source.name,
            counts(&diagnostics)
        ));
    }
    for answer in &answers {
        let rows: Vec<(u64, u64)> = answer.rows.iter().map(|r| (r.start, r.end)).collect();
        let cited = cited_rows(&rows).map(|rows| format!(" {rows}."));
        line(format!("{}.{}", answer.text, cited.unwrap_or_default()));
    }
    out.diagnostics(&source.name, &source.text, &diagnostics, checked.verbose);
    hint_verbose(out, &diagnostics, checked.verbose);
    exit
}

/// A suggestion in words, with what `--json` adds.
#[derive(Serialize)]
struct SuggestedJson {
    title: String,
    reasons: Vec<String>,
    rules: Vec<String>,
    experimental: bool,
    suggestion: sonarithm::suggest::Kind,
    options: Vec<OptionJson>,
}

#[derive(Serialize)]
struct OptionJson {
    label: String,
    patch: Value,
}

/// `suggest` (C05-T09): what the design rules propose. It reads the spec and changes nothing.
fn suggest(args: &Suggest, out: Out) -> Exit {
    use sonarithm::suggest::{I18nError, Localizer, SOURCE_LOCALE};
    let source = match read_source(&args.spec) {
        Ok(source) => source,
        Err(message) => return unreadable(out, &file_name(&args.spec), &message),
    };
    let found = source
        .spec()
        .map_err(Failed::Diagnostics)
        .and_then(|spec| Ok(Sonarithm::new().suggest(&spec, &sonarithm::Datasets::new())?));
    let found = match found {
        Ok(found) => found,
        Err(Failed::Message(message)) => return unreadable(out, &source.name, &message),
        Err(Failed::Diagnostics(diagnostics)) => {
            if out.json() {
                json_value(&json!({
                    "spec": source.name, "ok": false, "suggestions": [], "diagnostics": diagnostics,
                }));
            } else {
                line(format!(
                    "{} cannot be read: {}.",
                    source.name,
                    counts(&diagnostics)
                ));
                out.diagnostics(&source.name, &source.text, &diagnostics, false);
            }
            return Exit::Errors;
        }
    };
    let worded = Localizer::new(SOURCE_LOCALE).and_then(|localizer| {
        let list = found
            .list
            .iter()
            .map(|suggestion| {
                let words = suggestion.words(&localizer)?;
                Ok(SuggestedJson {
                    title: words.title,
                    reasons: words.reasons,
                    rules: suggestion.rules.iter().map(ToString::to_string).collect(),
                    experimental: suggestion.experimental,
                    suggestion: suggestion.what.clone(),
                    options: words
                        .options
                        .into_iter()
                        .zip(&suggestion.options)
                        .map(|(label, option)| OptionJson {
                            label,
                            patch: option.patch.clone(),
                        })
                        .collect(),
                })
            })
            .collect::<Result<Vec<_>, I18nError>>()?;
        Ok((list, found.notes(&localizer)?))
    });
    let (list, notes) = match worded {
        Ok(worded) => worded,
        Err(err) => return unreadable(out, &source.name, &err.to_string()),
    };
    if out.json() {
        json_value(&json!({
            "spec": source.name, "ok": true, "suggestions": list,
            "left_out": found.left_out, "notes": notes, "diagnostics": [],
        }));
        return Exit::Success;
    }
    line(match list.len() {
        0 => format!("{}: no suggestions.", source.name),
        1 => format!("{}: 1 suggestion.", source.name),
        n => format!("{}: {n} suggestions.", source.name),
    });
    for (index, suggestion) in list.iter().enumerate() {
        line(format!("{}. {}.", index + 1, suggestion.title));
        for reason in &suggestion.reasons {
            line(format!("   {reason}"));
        }
        if suggestion.options.len() > 1 {
            for option in &suggestion.options {
                line(format!("   Option: {}.", option.label));
            }
        }
    }
    for note in &notes {
        line(note);
    }
    if !list.is_empty() {
        out.note("Nothing was changed. --json gives each option as a JSON Patch for the spec.");
    }
    Exit::Success
}

/// The most row ranges a line names; `--json` lists them all.
const RANGES_NAMED: usize = 5;

/// The rows an answer cites as words, such as "Rows 0 to 4 and 7"; `None` without rows.
/// Each range is its first row and one past its last.
fn cited_rows(rows: &[(u64, u64)]) -> Option<String> {
    let mut parts: Vec<String> = rows
        .iter()
        .take(RANGES_NAMED)
        .map(|&(start, end)| match end - start {
            1 => start.to_string(),
            _ => format!("{start} to {}", end - 1),
        })
        .collect();
    let left: u64 = rows
        .iter()
        .skip(RANGES_NAMED)
        .map(|(start, end)| end - start)
        .sum();
    if left > 0 {
        parts.push(format!("{left} more"));
    }
    let one = matches!(rows, [(start, end)] if end - start == 1);
    let last = parts.pop()?;
    let named = if parts.is_empty() {
        last
    } else {
        format!("{} and {last}", parts.join(", "))
    };
    Some(format!("{} {named}", if one { "Row" } else { "Rows" }))
}

#[derive(Serialize)]
struct Quicked<'a> {
    data: &'a str,
    spec: &'a str,
    spec_written: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rendered: Option<RenderedJson<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    played: Option<crate::play::Played>,
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    function: Option<FunctionJson>,
    summary: Option<sonarithm::Summary>,
    description: Option<sonarithm::Description>,
    counts: Counts,
    diagnostics: &'a Diagnostics,
}

/// The quick builder with the command line's choices.
fn configure(mut quick: sonarithm::Quick, args: &Quick) -> sonarithm::Quick {
    if let Some(x) = &args.x {
        quick = quick.x(x);
    }
    if let Some(y) = &args.y {
        quick = quick.y(y);
    }
    if let Some(mark) = args.mark {
        quick = quick.mark(match mark {
            MarkArg::Tone => Mark::Tone,
            MarkArg::Glide => Mark::Glide,
            MarkArg::Auto => Mark::Auto,
        });
    }
    if let Some((low, high)) = args.range {
        quick = quick.range_hz(low, high);
    }
    if let Some(concept) = &args.concept {
        quick = quick.concept(concept);
    }
    if let Some(name) = &args.name {
        quick = quick.name(name);
    }
    quick
}

/// What `quick` compiles: the generated spec and what it came from.
struct Prepared {
    /// The data file's name, or `function`, for messages.
    label: String,
    spec: Spec,
    written: Option<String>,
    compiled: Result<Compiled, Diagnostics>,
    function: Option<sonarithm::Function>,
}

/// `quick` on a data file: NUMISONA's `line-overview` template.
fn quick_data(args: &Quick, data: &Path) -> Result<Prepared, (String, String)> {
    let label = file_name(data);
    let failed = |message: String| (label.clone(), message);
    let quick = Sonarithm::new()
        .quick()
        .data_file(data)
        .map(|quick| configure(quick, args))
        .map_err(|err| failed(err.to_string()))?;
    let spec = quick.spec().map_err(|err| failed(err.to_string()))?;
    let written = match &args.spec_out {
        Some(path) => {
            write_spec(&spec, data, path).map_err(failed)?;
            Some(file_name(path))
        }
        None => None,
    };
    let compiled = match quick.compile().map_err(Failed::from) {
        Ok(compiled) => Ok(compiled),
        Err(Failed::Diagnostics(diagnostics)) => Err(diagnostics),
        Err(Failed::Message(message)) => return Err(failed(message)),
    };
    Ok(Prepared {
        label,
        spec,
        written,
        compiled,
        function: None,
    })
}

/// `quick --function`: the function as a glide with its critical points as earcons
/// (C03-T07, the shape of 04 §6.3).
fn quick_function(args: &Quick, expr: &str) -> Result<Prepared, (String, String)> {
    let label = "function".to_owned();
    let failed = |message: String| (label.clone(), message);
    let (low, high) = args
        .domain
        .ok_or_else(|| failed("--function needs --domain MIN,MAX".to_owned()))?;
    let mut source = sonarithm::FunctionSpec::new(expr, [low, high]);
    if let Some(samples) = args.samples {
        source = source.with_samples(samples);
    }
    let seconds = args.duration.unwrap_or(sonarithm::FUNCTION_DURATION_S);
    let mut value: Value = serde_json::from_str(sonarithm::function_spec(&source, seconds).text())
        .map_err(|err| failed(err.to_string()))?;
    if let Some(mark) = args.mark {
        value["tracks"][0]["mark"] = json!(match mark {
            MarkArg::Tone => "tone",
            MarkArg::Glide => "glide",
            MarkArg::Auto => "auto",
        });
    }
    if let Some((low, high)) = args.range {
        value["tracks"][0]["channels"]["pitch"]["range"] = json!({ "hz": [low, high] });
    }
    let name = args.name.clone().unwrap_or_else(|| "function".to_owned());
    value["name"] = json!(name);
    let spec = Spec::from_value(&value).with_name(format!("{name}.spec.json"));
    let written = match &args.spec_out {
        Some(path) => {
            write_json(&value, path).map_err(failed)?;
            Some(file_name(path))
        }
        None => None,
    };
    let compiled = match Sonarithm::new().compile(&spec).map_err(Failed::from) {
        Ok(compiled) => Ok(compiled),
        Err(Failed::Diagnostics(diagnostics)) => Err(diagnostics),
        Err(Failed::Message(message)) => return Err(failed(message)),
    };
    let function = sonarithm::Function::from_spec(&spec).and_then(Result::ok);
    Ok(Prepared {
        label,
        spec,
        written,
        compiled,
        function,
    })
}

fn quick(args: &Quick, out: Out) -> Exit {
    let prepared = match (&args.function, &args.data) {
        (Some(expr), _) => quick_function(args, expr),
        (None, Some(data)) => quick_data(args, data),
        (None, None) => Err((
            "quick".to_owned(),
            "quick needs a data file or --function".to_owned(),
        )),
    };
    let Prepared {
        label,
        spec,
        written,
        compiled,
        function,
    } = match prepared {
        Ok(prepared) => prepared,
        Err((label, message)) => return unreadable(out, &label, &message),
    };
    let mut diagnostics = match &compiled {
        Ok(compiled) => compiled.diagnostics().clone(),
        Err(diagnostics) => diagnostics.clone(),
    };
    let mut exit = Exit::of(&diagnostics, args.deny_warnings);
    let mut rendered = None;
    if let (Some(path), Ok(compiled), Exit::Success) = (&args.output, &compiled, exit) {
        match write_audio_files(out, compiled, path, &args.audio) {
            Ok(done) => {
                diagnostics.extend(done.diagnostics.clone());
                rendered = Some(done);
            }
            Err(message) => return unreadable(out, &label, &message),
        }
        exit = Exit::of(&diagnostics, args.deny_warnings);
    }
    // Without -o, quick plays: after the summary, description and diagnostics, so a screen
    // reader hears them first.
    let playable = compiled
        .as_ref()
        .ok()
        .filter(|_| args.output.is_none() && exit == Exit::Success);
    let settings = crate::play::Playback {
        name: spec.name(),
        device: args.device.as_deref(),
        speed: None,
        json: out.json(),
        osc: None,
        midi_out: None,
    };
    if out.json() {
        let played = match playable {
            Some(compiled) => match crate::play::play(compiled, args.backend, &settings) {
                Ok(played) => Some(played),
                Err(message) => return unreadable(out, &label, &message),
            },
            None => None,
        };
        let compiled = compiled.as_ref().ok();
        json_value(&Quicked {
            data: &label,
            spec: spec.name(),
            spec_written: written.as_deref(),
            rendered: rendered.as_ref().map(RenderedJson::of),
            played,
            ok: compiled.is_some(),
            function: function.as_ref().map(FunctionJson::of),
            summary: compiled.map(Compiled::summary),
            description: compiled.map(Compiled::describe),
            counts: Counts::of(&diagnostics),
            diagnostics: &diagnostics,
        });
        return exit;
    }
    if let Some(written) = &written {
        line(format!("Wrote the spec to {written}."));
    }
    match &compiled {
        Ok(compiled) => {
            print_summary(compiled);
            print_function(function.as_ref(), compiled);
            print_description(compiled);
            if let Some(rendered) = &rendered {
                print_rendered(rendered);
            }
        }
        Err(_) => line(format!(
            "{} did not compile: {}.",
            spec.name(),
            counts(&diagnostics)
        )),
    }
    out.diagnostics(spec.name(), spec.text(), &diagnostics, args.verbose);
    hint_verbose(out, &diagnostics, args.verbose);
    if let Some(compiled) = playable
        && let Err(message) = crate::play::play(compiled, args.backend, &settings)
    {
        return unreadable(out, &label, &message);
    }
    exit
}

/// A function's summary and critical points in `--json` (C03-T07).
#[derive(Serialize)]
struct FunctionJson {
    expr: String,
    summary: String,
    critical_points: Vec<sonarithm::CriticalPoint>,
}

impl FunctionJson {
    fn of(function: &sonarithm::Function) -> Self {
        Self {
            expr: function.expr().to_owned(),
            summary: function.summary(),
            critical_points: function.critical_points(),
        }
    }
}

/// The text equivalents of a function's cues (A11Y-24, A11Y-28): its summary and its
/// critical points, one per line, then the audification calculator's readout (SDR-31).
fn print_function(function: Option<&sonarithm::Function>, compiled: &Compiled) {
    if let Some(function) = function {
        // Not capitalized: the summary starts with `f(x)`.
        line(format!("Function: {}.", function.summary()));
        let points = function.critical_points();
        if !points.is_empty() {
            line("Critical points:");
            for point in &points {
                line(format!("{}.", sentence(&point.text)));
            }
        }
    }
    for diagnostic in compiled
        .diagnostics()
        .iter()
        .filter(|d| d.code.as_str() == "SNR-ENG-460")
    {
        line(&diagnostic.message);
    }
}

/// `text` with a capital first letter.
fn sentence(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// Writes a generated spec as pretty JSON to `path`.
fn write_json(value: &Value, path: &Path) -> Result<(), String> {
    let mut text = serde_json::to_string_pretty(value).map_err(|err| err.to_string())?;
    text.push('\n');
    std::fs::write(path, text)
        .map_err(|err| format!("`{}` cannot be written: {err}", file_name(path)))
}

/// Writes the quick spec as pretty JSON to `path`, with its data path relative to the
/// spec's own directory (P8).
fn write_spec(spec: &Spec, data: &Path, path: &Path) -> Result<(), String> {
    let mut value: Value = serde_json::from_str(spec.text()).map_err(|err| err.to_string())?;
    let spec_dir = match path.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir.to_path_buf(),
        _ => PathBuf::from("."),
    };
    let relative = relative_path(&spec_dir, data).ok_or_else(|| {
        format!(
            "the spec must be saved where it can name `{}` by a relative path (on the same drive)",
            file_name(data)
        )
    })?;
    value["data"]["source"]["path"] = json!(relative);
    let mut text = serde_json::to_string_pretty(&value).map_err(|err| err.to_string())?;
    text.push('\n');
    std::fs::write(path, text)
        .map_err(|err| format!("`{}` cannot be written: {err}", file_name(path)))
}

/// `file` relative to `dir`, with `/` separators, or `None` across drives.
fn relative_path(dir: &Path, file: &Path) -> Option<String> {
    let dir = std::fs::canonicalize(dir).ok()?;
    let file = std::fs::canonicalize(file).ok()?;
    let from: Vec<Component<'_>> = dir.components().collect();
    let to: Vec<Component<'_>> = file.components().collect();
    let common = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
    if common == 0 {
        return None;
    }
    let mut parts: Vec<String> = vec!["..".to_owned(); from.len() - common];
    parts.extend(
        to[common..]
            .iter()
            .map(|part| part.as_os_str().to_string_lossy().into_owned()),
    );
    Some(parts.join("/"))
}

fn schema(args: &Schema) -> Exit {
    let kind = match args.kind {
        crate::cli::SchemaArg::Spec => SchemaKind::Spec,
    };
    raw(&sonarithm::schema(kind));
    Exit::Success
}

#[derive(Serialize)]
struct Migrated<'a> {
    spec: &'a str,
    ok: bool,
    from: Option<String>,
    to: Option<String>,
    changed: bool,
    written: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<&'a str>,
    diagnostics: Diagnostics,
}

fn migrate(args: &Migrate, out: Out) -> Exit {
    let source = match read_source(&args.spec) {
        Ok(source) => source,
        Err(message) => return unreadable(out, &file_name(&args.spec), &message),
    };
    let target = if let Some(text) = &args.to {
        if let Ok(version) = text.parse::<sonarithm::SpecVersion>() {
            version
        } else {
            error(&format!(
                "`{text}` is not a spec version; write MAJOR.MINOR, for example 0.1"
            ));
            return Exit::Usage;
        }
    } else {
        sonarithm::SPEC_VERSION
    };
    if args.in_place && args.spec == Path::new("-") {
        error("--in-place needs a file, not standard input");
        return Exit::Usage;
    }
    let migration = source
        .spec()
        .map_err(Failed::Diagnostics)
        .and_then(|spec| spec.migrate_to(target).map_err(Failed::from));
    let migration = match migration {
        Ok(migration) => migration,
        Err(Failed::Message(message)) => return unreadable(out, &source.name, &message),
        Err(Failed::Diagnostics(diagnostics)) => {
            if out.json() {
                json_value(&Migrated {
                    spec: &source.name,
                    ok: false,
                    from: None,
                    to: None,
                    changed: false,
                    written: false,
                    text: None,
                    diagnostics,
                });
            } else {
                line(format!("{} cannot be migrated.", source.name));
                out.diagnostics(&source.name, &source.text, &diagnostics, false);
            }
            return Exit::Errors;
        }
    };
    let mut written = false;
    if args.in_place && migration.changed {
        if let Err(err) = std::fs::write(&args.spec, &migration.text) {
            return unreadable(
                out,
                &source.name,
                &format!("`{}` cannot be written: {err}", source.name),
            );
        }
        written = true;
    }
    if out.json() {
        json_value(&Migrated {
            spec: &source.name,
            ok: true,
            from: Some(migration.from.to_string()),
            to: Some(migration.to.to_string()),
            changed: migration.changed,
            written,
            text: (!args.in_place).then_some(migration.text.as_str()),
            diagnostics: Diagnostics::new(),
        });
        return Exit::Success;
    }
    if args.in_place {
        let message = if written {
            format!(
                "Migrated {} from spec version {} to {}.",
                source.name, migration.from, migration.to
            )
        } else {
            format!(
                "{} is already at spec version {}; nothing to do.",
                source.name, migration.to
            )
        };
        line(message);
    } else {
        if !migration.changed {
            out.note(&format!(
                "{} is already at spec version {}; printing it unchanged.",
                source.name, migration.to
            ));
        }
        raw(&migration.text);
    }
    Exit::Success
}

/// `sonarithm devices --midi`: the MIDI output ports `play --midi-out` accepts (C04-T06).
fn midi_ports(out: Out) -> Exit {
    let ports = match sonarithm_axonote_live::MidiSink::ports() {
        Ok(ports) => ports,
        Err(err) => return unreadable(out, "devices", &err.to_string()),
    };
    if out.json() {
        json_value(&json!({ "ok": true, "midiPorts": ports }));
        return Exit::Success;
    }
    line(match ports.len() {
        0 => "No MIDI output ports.".to_owned(),
        1 => "1 MIDI output port:".to_owned(),
        n => format!("{n} MIDI output ports:"),
    });
    for (index, port) in ports.iter().enumerate() {
        line(format!("{index}: {port}"));
    }
    Exit::Success
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cited_rows_are_words_and_a_long_list_is_counted() {
        assert_eq!(cited_rows(&[]), None);
        assert_eq!(cited_rows(&[(4, 5)]).as_deref(), Some("Row 4"));
        assert_eq!(cited_rows(&[(0, 10)]).as_deref(), Some("Rows 0 to 9"));
        assert_eq!(
            cited_rows(&[(2, 3), (5, 6), (7, 10)]).as_deref(),
            Some("Rows 2, 5 and 7 to 9")
        );
        let many: Vec<(u64, u64)> = (0..7).map(|k| (k * 10, k * 10 + 2)).collect();
        assert_eq!(
            cited_rows(&many).as_deref(),
            Some("Rows 0 to 1, 10 to 11, 20 to 21, 30 to 31, 40 to 41 and 4 more")
        );
    }

    #[test]
    fn relative_paths_climb_and_descend() {
        let root =
            std::env::temp_dir().join(format!("sonarithm-cli-relative-{}", std::process::id()));
        std::fs::create_dir_all(root.join("data")).unwrap();
        std::fs::create_dir_all(root.join("specs")).unwrap();
        std::fs::write(root.join("data/t.csv"), "x,y\n1,2\n").unwrap();
        assert_eq!(
            relative_path(&root.join("data"), &root.join("data/t.csv")).as_deref(),
            Some("t.csv")
        );
        assert_eq!(
            relative_path(&root.join("specs"), &root.join("data/t.csv")).as_deref(),
            Some("../data/t.csv")
        );
        assert_eq!(
            relative_path(&root, &root.join("data/t.csv")).as_deref(),
            Some("data/t.csv")
        );
    }
}
