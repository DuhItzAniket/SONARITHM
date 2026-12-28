// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Erie shorthands written out, before a stream is read.
//!
//! An Erie channel can bin or aggregate its own field, time can be given in beats, and a tick
//! can be named and defined elsewhere. This module writes each out as the longer Erie spec
//! that means the same: a `bin` or `aggregate` transform and the field it makes, seconds, and
//! the tick's definition in its place. What cannot be written out stays, and is reported
//! where the stream is read.

use serde_json::{Map, Value, json};

use super::transforms::{ORIGIN, aggregate_name, aggregates};
use super::{ImportReport, Ptr, is_continued};

/// Erie's default tempo, in beats per minute ("Config" page).
const DEFAULT_TEMPO: f64 = 100.0;

/// `stream` with its shorthands written out. `root` holds what the stream shares.
pub(super) fn write_out(
    stream: &Map<String, Value>,
    root: Option<&Map<String, Value>>,
    at: &Ptr,
    report: &mut ImportReport,
) -> Map<String, Value> {
    let mut out = stream.clone();
    let Some(mut encoding) = stream.get("encoding").and_then(Value::as_object).cloned() else {
        return out;
    };
    let encoding_at = at.key("encoding");
    let beat = beat(stream, root, at, report);
    tick(&mut encoding, stream, root, beat);
    if let Some(beat) = beat {
        in_seconds(&mut encoding, beat);
    }
    let mut added = bins(&mut encoding, is_continued(stream), &encoding_at);
    added.extend(inline_aggregates(&mut encoding, &encoding_at, report));
    if !added.is_empty() {
        let mut transforms = stream
            .get("transform")
            .or_else(|| root?.get("transform"))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        transforms.extend(added);
        out.insert("transform".to_owned(), Value::Array(transforms));
    }
    out.insert("encoding".to_owned(), Value::Object(encoding));
    out
}

/// The seconds of one beat when times are in beats (`config.timeUnit`).
fn beat(
    stream: &Map<String, Value>,
    root: Option<&Map<String, Value>>,
    at: &Ptr,
    report: &mut ImportReport,
) -> Option<f64> {
    // The closest `config` counts ("Config" page).
    let (config, at) = match (stream.get("config"), root) {
        (Some(config), _) => (config, at.clone()),
        (None, Some(root)) => (root.get("config")?, Ptr::root()),
        (None, None) => return None,
    };
    let unit = config.get("timeUnit")?;
    if unit.get("unit").and_then(Value::as_str) != Some("beat") {
        return None;
    }
    let at = at.key("config").key("timeUnit");
    let tempo = match unit.get("tempo").and_then(Value::as_f64) {
        Some(tempo) if tempo > 0.0 => tempo,
        Some(_) => {
            report.unmapped(
                &at.key("tempo"),
                "config.timeUnit.tempo",
                format!(
                    "a tempo is above 0; Erie's default of {DEFAULT_TEMPO} beats per minute is used"
                ),
            );
            DEFAULT_TEMPO
        }
        None => DEFAULT_TEMPO,
    };
    if unit.get("rounding").and_then(Value::as_str) != Some("never") {
        report.approximated(
            &at,
            "config.timeUnit.rounding",
            format!(
                "beats are imported as seconds at {tempo} beats per minute, but tones are not moved to whole beats"
            ),
        );
    }
    Some(60.0 / tempo)
}

/// Writes a time in seconds without the noise of the conversion (nanoseconds).
fn round(seconds: f64) -> f64 {
    (seconds * 1e9).round() / 1e9
}

/// Multiplies a number, or a list of numbers, by `factor`.
fn multiply(object: &mut Map<String, Value>, key: &str, factor: f64) {
    let Some(value) = object.get_mut(key) else {
        return;
    };
    if let Some(x) = value.as_f64() {
        *value = json!(round(x * factor));
    } else if let Some(list) = value.as_array_mut() {
        for item in list {
            if let Some(x) = item.as_f64() {
                *item = json!(round(x * factor));
            }
        }
    }
}

/// Writes the channels' beats as seconds; tap speeds are taps per beat.
fn in_seconds(encoding: &mut Map<String, Value>, beat: f64) {
    for (name, value, scale) in [
        ("time", None, &["length", "band", "range"][..]),
        ("duration", Some(beat), &["range"]),
        ("tapCount", None, &["band", "pauseLength"]),
        ("tapSpeed", Some(1.0 / beat), &["band"]),
    ] {
        let Some(channel) = encoding.get_mut(name).and_then(Value::as_object_mut) else {
            continue;
        };
        if let Some(factor) = value {
            multiply(channel, "value", factor);
        }
        if let Some(object) = channel.get_mut("scale").and_then(Value::as_object_mut) {
            for key in scale {
                multiply(object, key, beat);
            }
            if name == "tapSpeed" {
                multiply(object, "range", 1.0 / beat);
            }
        }
    }
}

/// Puts a named tick's definition in the `time` channel, with its interval in seconds.
fn tick(
    encoding: &mut Map<String, Value>,
    stream: &Map<String, Value>,
    root: Option<&Map<String, Value>>,
    beat: Option<f64>,
) {
    let Some(tick) = encoding.get_mut("time").and_then(|t| t.get_mut("tick")) else {
        return;
    };
    if let Some(name) = tick.as_str() {
        let defined = [Some(stream), root]
            .into_iter()
            .flatten()
            .filter_map(|object| object.get("tick")?.as_array())
            .flatten()
            .find(|tick| tick.get("name").and_then(Value::as_str) == Some(name));
        let Some(defined) = defined else {
            return;
        };
        *tick = defined.clone();
    }
    if let Some(tick) = tick.as_object_mut() {
        // Erie's default interval ("Time" page): 0.5 s, or 2 beats.
        let default = if beat.is_some() { 2.0 } else { 0.5 };
        let interval = tick
            .get("interval")
            .and_then(Value::as_f64)
            .unwrap_or(default);
        tick.insert(
            "interval".to_owned(),
            json!(round(interval * beat.unwrap_or(1.0))),
        );
    }
}

/// Writes `bin` in a channel as a `bin` transform. A binned time keeps each bin's end, which
/// Erie encodes as the tone's duration ("Time" page).
fn bins(encoding: &mut Map<String, Value>, continued: bool, at: &Ptr) -> Vec<Value> {
    let mut added: Vec<Value> = Vec::new();
    let mut ends = None;
    for (name, channel) in encoding.iter_mut() {
        let Some(channel) = channel.as_object_mut() else {
            continue;
        };
        let options = match channel.get("bin") {
            Some(Value::Bool(true)) => Map::new(),
            Some(Value::Object(options)) => options.clone(),
            Some(Value::Bool(false)) => {
                channel.remove("bin");
                continue;
            }
            _ => continue,
        };
        let Some(field) = channel.get("field").and_then(Value::as_str) else {
            continue;
        };
        let at = at.key(name);
        let transform = |output: &str| {
            let mut transform = options.clone();
            transform.insert("bin".to_owned(), json!(field));
            transform.insert("as".to_owned(), json!(output));
            transform
        };
        let shared = format!("{field}__bin");
        let same = |written: &Value, wanted: &Map<String, Value>| {
            let mut written = written.as_object().cloned().unwrap_or_default();
            written.remove(ORIGIN);
            written == *wanted
        };
        let taken = added
            .iter()
            .find(|t| t.get("as").and_then(Value::as_str) == Some(&shared));
        let (output, new) = match taken {
            None => (shared.clone(), true),
            Some(written) if same(written, &transform(&shared)) => (shared.clone(), false),
            Some(_) => (format!("{shared}_{name}"), true),
        };
        if new {
            let mut transform = transform(&output);
            transform.insert(ORIGIN.to_owned(), json!(at.key("bin").0));
            added.push(Value::Object(transform));
        }
        channel.remove("bin");
        channel.insert("field".to_owned(), json!(output));
        if name == "time" {
            ends = Some((format!("{output}_end"), at.key("bin")));
        }
    }
    if let Some((field, at)) = ends
        && !continued
        && !encoding.contains_key("duration")
    {
        encoding.insert("time2".to_owned(), json!({ "field": field, ORIGIN: at.0 }));
    }
    added
}

/// Writes the channels' own `aggregate`s as one transform, grouped by what the other
/// channels read.
fn inline_aggregates(
    encoding: &mut Map<String, Value>,
    at: &Ptr,
    report: &mut ImportReport,
) -> Option<Value> {
    let mut groupby: Vec<String> = Vec::new();
    let mut ops = Vec::new();
    for (name, channel) in encoding.iter() {
        let field = channel.get("field");
        if let Some(op) = channel.get("aggregate") {
            let op = op.as_str()?;
            let p = channel.get("p").and_then(Value::as_f64);
            if !aggregates(op, p) {
                // Reported where the channel is read.
                return None;
            }
            ops.push((name.clone(), op.to_owned(), field.cloned(), p));
        } else {
            let fields = match field {
                Some(Value::Array(list)) => list.iter().filter_map(Value::as_str).collect(),
                other => Vec::from_iter(other.and_then(Value::as_str)),
            };
            for field in fields {
                if !groupby.iter().any(|g| g == field) {
                    groupby.push(field.to_owned());
                }
            }
        }
    }
    if ops.is_empty() {
        return None;
    }
    let mut written: Vec<Value> = Vec::new();
    for (name, op, field, p) in ops {
        let field = field.as_ref().and_then(Value::as_str);
        let output = aggregate_name(&op, field);
        let at = at.key(&name).key("aggregate");
        if !written.iter().any(|w| w["as"] == output) {
            let mut entry = json!({ "op": op, "as": output, ORIGIN: at.0 });
            if let (Some(field), Some(entry)) = (field, entry.as_object_mut()) {
                entry.insert("field".to_owned(), json!(field));
            }
            if let (Some(p), Some(entry)) = (p, entry.as_object_mut()) {
                entry.insert("p".to_owned(), json!(p));
            }
            written.push(entry);
        }
        let groups: Vec<String> = groupby.iter().map(|g| format!("`{g}`")).collect();
        report.approximated(
            &at,
            &format!("encoding.{name}.aggregate"),
            format!(
                "Erie's documentation does not say how it groups the rows; here they are grouped by the fields of the other channels ({})",
                if groups.is_empty() { "none, so there is one value".to_owned() } else { groups.join(", ") }
            ),
        );
        if let Some(channel) = encoding.get_mut(&name).and_then(Value::as_object_mut) {
            channel.remove("aggregate");
            channel.remove("p");
            channel.insert("field".to_owned(), json!(output));
        }
    }
    Some(json!({ "aggregate": written, "groupby": groupby }))
}
