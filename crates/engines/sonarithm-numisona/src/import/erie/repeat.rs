// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Erie's `repeat` channel: one sound for each value of a field.
//!
//! A repeat `by: "sequence"` becomes one spec per value, to be played in order, and one
//! `by: "overlay"` one track per value with a row filter. Repeating over the names that a
//! `fold` gives its fields needs no fold: each part reads its own field.
//!
//! Erie's documentation says that the streams of a sequence or an overlay share a scale when
//! they read the same field of the same dataset ("Encoding" page, scale consistency), and does
//! not say it of a repeat, whose parts always do. The importer takes it that they share it
//! too, and reports that. A SONARITHM scale spans the rows its track
//! plays, so [`Repeat::share_scales`] writes the shared span into every part.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use super::probe::{Group, Probe, col, extent};
use super::transforms::transforms;
use super::{ImportError, ImportReport, Ptr, Stream, data};

/// The most sounds one `repeat` is imported as.
const MAX_PARTS: usize = 64;

/// One sound of a repeat.
pub(super) struct Part {
    /// The Erie stream without its `repeat`.
    pub(super) stream: Map<String, Value>,
    /// The rows it plays, as an expression; `None` for every row.
    pub(super) filter: Option<String>,
    /// The rows it plays, when the data is at hand.
    rows: Option<Vec<usize>>,
}

/// The parts that play at the same time: one imported spec.
pub(super) struct Turn {
    /// The values this turn stands for in the repeats by sequence; empty without one.
    pub(super) label: String,
    /// The rows of the turn, as an expression.
    pub(super) filter: Option<String>,
    /// The parts, one track each.
    pub(super) parts: Vec<Part>,
}

/// An expanded `repeat`.
pub(super) struct Repeat {
    /// The turns, in play order.
    pub(super) turns: Vec<Turn>,
    /// Whether the turns come from a repeat by sequence.
    pub(super) in_sequence: bool,
    probe: Option<Probe>,
    at: Ptr,
}

/// One repeated field and its values, in play order.
struct Axis {
    field: String,
    overlay: bool,
    values: Vec<Group>,
    /// The values are the names of a `fold`'s fields.
    folded: bool,
}

/// A `fold` that ends the transforms: `(key, value, fields)`.
fn last_fold(transforms: &[Value]) -> Option<(String, String, Vec<Group>)> {
    let fold = transforms.last()?;
    let fields: Vec<Group> = fold
        .get("fold")?
        .as_array()?
        .iter()
        .filter(|field| field.is_string())
        .filter_map(Group::of)
        .collect();
    let name = |index: usize, default: &str| {
        fold.get("as")
            .and_then(|names| names.get(index)?.as_str())
            .unwrap_or(default)
            .to_owned()
    };
    Some((name(0, "key"), name(1, "value"), fields))
}

/// Puts `values` in the order the repeat asks for: `scale.order`, then the rest as they
/// appear; or sorted.
fn ordered(mut values: Vec<Group>, order: Option<&Value>, sort: Option<&Value>) -> Vec<Group> {
    if let Some(order) = order.and_then(Value::as_array) {
        let mut out: Vec<Group> = Vec::new();
        for group in order.iter().filter_map(Group::of) {
            if values.is_empty() || values.iter().any(|v| v.label == group.label) {
                out.push(group);
            }
        }
        for value in values {
            if !out.iter().any(|o| o.label == value.label) {
                out.push(value);
            }
        }
        return out;
    }
    if sort.and_then(Value::as_str) == Some("ascending") {
        let number = |group: &Group| group.label.parse::<f64>().ok();
        values.sort_by(|a, b| match (number(a), number(b)) {
            (Some(a), Some(b)) => a.total_cmp(&b),
            _ => a.label.cmp(&b.label),
        });
    }
    values
}

/// Expands the `repeat` of `stream`, whose data and transforms are its own or already copied
/// into it. `None` when it has none, or when it cannot be expanded, which is reported.
pub(super) fn expand(
    stream: &Map<String, Value>,
    datasets: &BTreeMap<String, Value>,
    at: &Ptr,
    report: &mut ImportReport,
) -> Result<Option<Repeat>, ImportError> {
    let Some(repeat) = stream
        .get("encoding")
        .and_then(|e| e.get("repeat"))
        .and_then(Value::as_object)
    else {
        return Ok(None);
    };
    let repeat_at = at.key("encoding").key("repeat");
    let mut stream = stream.clone();
    let mut fold = None;
    let names = list(repeat.get("field"));
    if let Some(steps) = stream.get_mut("transform").and_then(Value::as_array_mut)
        && let Some(found) = last_fold(steps)
        && names.contains(&found.0)
    {
        steps.pop();
        fold = Some(found);
    }
    // What the parts look like depends on the data; it is imported, and reported, later.
    let mut unreported = ImportReport::default();
    let (_, values) = data(&stream, datasets, at, &mut unreported)?;
    let probe = transforms(
        stream.get("transform"),
        at,
        values.as_deref().and_then(Probe::new),
        &mut unreported,
    )
    .probe;
    let mut axes = match axes(repeat, &names, fold.as_ref(), probe.as_ref()) {
        Ok(axes) => axes,
        Err(reason) => {
            report.unmapped(&repeat_at, "encoding.repeat", reason);
            return Ok(None);
        }
    };
    let count = axes
        .iter()
        .try_fold(1_usize, |n, axis| n.checked_mul(axis.values.len()));
    if count.is_none_or(|count| count > MAX_PARTS) {
        report.unmapped(
            &repeat_at,
            "encoding.repeat",
            format!("more than {MAX_PARTS} sounds; repeat over fewer values, or filter the data"),
        );
        return Ok(None);
    }
    // An overlay plays within a turn, so the sequences come first.
    axes.sort_by_key(|axis| axis.overlay);
    if let Some(encoding) = stream.get_mut("encoding").and_then(Value::as_object_mut) {
        encoding.remove("repeat");
    }
    let turns = turns(&stream, &axes, fold.as_ref(), probe.as_ref());
    if turns.is_empty() {
        report.unmapped(
            &repeat_at,
            "encoding.repeat",
            "no row has a value in the repeated fields",
        );
        return Ok(None);
    }
    notes(repeat, &axes, &repeat_at, report);
    Ok(Some(Repeat {
        turns,
        in_sequence: axes.iter().any(|axis| !axis.overlay),
        probe,
        at: repeat_at,
    }))
}

/// A string or a list of strings.
fn list(value: Option<&Value>) -> Vec<String> {
    match value {
        Some(Value::Array(list)) => list
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect(),
        other => other
            .and_then(Value::as_str)
            .map(str::to_owned)
            .into_iter()
            .collect(),
    }
}

/// The repeated fields with their values, or why they are not known.
fn axes(
    repeat: &Map<String, Value>,
    names: &[String],
    fold: Option<&(String, String, Vec<Group>)>,
    probe: Option<&Probe>,
) -> Result<Vec<Axis>, String> {
    if names.is_empty() {
        return Err("a repeat needs a `field`".to_owned());
    }
    let by = list(repeat.get("by"));
    let scale = |key: &str| repeat.get("scale").and_then(|s| s.get(key));
    names
        .iter()
        .enumerate()
        .map(|(i, field)| {
            // Several fields have one order each, as a list of lists.
            let order = scale("order").and_then(|order| match order.get(i) {
                Some(Value::Array(_)) => order.get(i),
                _ if names.len() == 1 => Some(order),
                _ => None,
            });
            let folded = fold.is_some_and(|(key, _, _)| key == field);
            let known = match (fold, probe) {
                (Some((_, _, fields)), _) if folded => fields.clone(),
                (_, Some(probe)) => {
                    let mut values: Vec<Group> = Vec::new();
                    for group in probe.groups(field).ok_or_else(|| {
                        format!("the data has no field `{field}` of text or numbers")
                    })?.into_iter().flatten() {
                        if !values.contains(&group) {
                            values.push(group);
                        }
                    }
                    values
                }
                _ => Vec::new(),
            };
            let values = ordered(known, order, scale("sort"));
            if values.is_empty() {
                return Err(format!(
                    "the values of `{field}` are not known without the data file; list them in `scale.order`, or split the data into one track per value with `filter`"
                ));
            }
            Ok(Axis {
                field: field.clone(),
                overlay: by.get(i).or(by.last()).is_some_and(|by| by == "overlay"),
                values,
                folded,
            })
        })
        .collect()
}

/// Every combination of the axes' values, the last axis running fastest.
fn combinations(axes: &[&Axis]) -> Vec<Vec<Group>> {
    axes.iter().fold(vec![Vec::new()], |rows, axis| {
        rows.iter()
            .flat_map(|row| {
                axis.values.iter().map(|value| {
                    let mut row = row.clone();
                    row.push(value.clone());
                    row
                })
            })
            .collect()
    })
}

/// The filter that keeps the rows of one combination.
fn filter(axes: &[&Axis], values: &[Group]) -> Option<String> {
    let tests: Vec<String> = axes
        .iter()
        .zip(values)
        .filter(|(axis, _)| !axis.folded)
        .map(|(axis, value)| format!("{} == {}", col(&axis.field), value.literal))
        .collect();
    (!tests.is_empty()).then(|| tests.join(" && "))
}

/// What one combination is called: its values, a number with its field (`cylinders 4`).
fn label(axes: &[&Axis], values: &[Group]) -> String {
    let labels: Vec<String> = axes
        .iter()
        .zip(values)
        .map(|(axis, value)| {
            if value.label.starts_with(|c: char| c.is_alphabetic()) {
                value.label.clone()
            } else {
                format!("{} {}", axis.field, value.label)
            }
        })
        .collect();
    labels.join(", ")
}

/// The turns and parts that have rows.
fn turns(
    stream: &Map<String, Value>,
    axes: &[Axis],
    fold: Option<&(String, String, Vec<Group>)>,
    probe: Option<&Probe>,
) -> Vec<Turn> {
    let (overlays, sequences): (Vec<&Axis>, Vec<&Axis>) = axes.iter().partition(|a| a.overlay);
    let columns: Vec<_> = sequences
        .iter()
        .chain(&overlays)
        .map(|axis| {
            (!axis.folded)
                .then(|| probe.and_then(|p| p.groups(&axis.field)))
                .flatten()
        })
        .collect();
    let rows_of = |values: &[&Group]| {
        let count = columns.iter().flatten().map(Vec::len).max()?;
        Some(
            (0..count)
                .filter(|&row| {
                    columns.iter().zip(values).all(|(column, value)| {
                        column.as_ref().is_none_or(|column| {
                            column[row]
                                .as_ref()
                                .is_some_and(|group| group.label == value.label)
                        })
                    })
                })
                .collect::<Vec<usize>>(),
        )
    };
    let mut out = Vec::new();
    for turn in combinations(&sequences) {
        let mut parts = Vec::new();
        for overlay in combinations(&overlays) {
            let values: Vec<&Group> = turn.iter().chain(&overlay).collect();
            let rows = rows_of(&values);
            if rows.as_ref().is_some_and(Vec::is_empty) {
                continue;
            }
            let mut part = stream.clone();
            if let Some((key, value, _)) = fold {
                let field = sequences
                    .iter()
                    .chain(&overlays)
                    .zip(&values)
                    .find(|(axis, _)| axis.folded && axis.field == *key)
                    .map(|(_, group)| group.label.clone());
                if let Some(field) = field {
                    read_instead(&mut part, value, &field);
                }
            }
            if !overlay.is_empty() {
                part.insert("name".to_owned(), json!(label(&overlays, &overlay)));
            }
            parts.push(Part {
                stream: part,
                filter: filter(&overlays, &overlay),
                rows,
            });
        }
        if !parts.is_empty() {
            out.push(Turn {
                label: label(&sequences, &turn),
                filter: filter(&sequences, &turn),
                parts,
            });
        }
    }
    out
}

/// Makes the channels that read `from` read `to`.
fn read_instead(stream: &mut Map<String, Value>, from: &str, to: &str) {
    let channels = stream.get_mut("encoding").and_then(Value::as_object_mut);
    for (_, channel) in channels.into_iter().flatten() {
        if let Some(field) = channel.get_mut("field")
            && field == from
        {
            *field = json!(to);
        }
    }
}

/// Reports how the repeat was imported.
fn notes(repeat: &Map<String, Value>, axes: &[Axis], at: &Ptr, report: &mut ImportReport) {
    for axis in axes {
        let field = &axis.field;
        report.approximated(
            at,
            "encoding.repeat",
            if axis.overlay {
                format!("each value of `{field}` is imported as a track of its own, named after the value; Erie speaks the value")
            } else {
                format!("each value of `{field}` is imported as its own spec, to be played in order; its name ends in the value, which Erie speaks")
            },
        );
    }
    for key in repeat.keys() {
        if !["field", "type", "by", "speech", "scale"].contains(&key.as_str()) {
            report.unmapped(
                &at.key(key),
                &format!("encoding.repeat.{key}"),
                "no v0.1 equivalent",
            );
        }
    }
    Stream::scale_rest(
        repeat.get("scale"),
        &["order", "sort"],
        at,
        "repeat",
        report,
    );
}

impl Repeat {
    /// Gives the parts the scale and the time they share in Erie. `streams` are the parts of
    /// every turn, in order.
    pub(super) fn share_scales(&self, streams: &mut [Stream], report: &mut ImportReport) {
        let mut names: Vec<String> = streams
            .iter()
            .filter_map(|s| s.track.get("channels")?.as_object())
            .flat_map(|channels| channels.keys().cloned())
            .collect();
        names.sort_unstable();
        names.dedup();
        let mut shared = false;
        for name in names {
            shared |= self.share_scale(&name, streams, report);
        }
        if shared {
            report.approximated(
                &self.at,
                "encoding.repeat.scale",
                "Erie's documentation does not say whether the parts share their scales; here they do, so that they can be compared",
            );
        }
        self.late_starts(streams, report);
    }

    /// Writes the span of all parts into a channel's domain; whether it did.
    fn share_scale(&self, name: &str, streams: &mut [Stream], report: &mut ImportReport) -> bool {
        let mut fields: Vec<String> = Vec::new();
        for channel in streams.iter().filter_map(|s| s.channel(name)) {
            let scale = |key: &str| channel.get("scale").and_then(|s| s.get(key));
            let Some(field) = channel.get("field").and_then(Value::as_str) else {
                return false;
            };
            if scale("domain").is_some_and(Value::is_array) {
                return false;
            }
            let kind = scale("type").and_then(Value::as_str);
            if name == "timbre" || matches!(kind, Some("band" | "ordinal")) {
                report.approximated(
                    &self.at,
                    &format!("encoding.repeat.{name}"),
                    format!(
                        "each part places its own categories of `{field}` on `{name}`; a category can sound different in two parts that do not have the same ones"
                    ),
                );
                return false;
            }
            fields.push(field.to_owned());
        }
        let extents: Option<Vec<[f64; 2]>> = fields
            .iter()
            .map(|field| self.probe.as_ref()?.extent(field))
            .collect();
        let Some(shared) = extents.and_then(|e| extent(e.into_iter().flatten())) else {
            report.approximated(
                &self.at,
                &format!("encoding.repeat.{name}"),
                format!(
                    "the range of the data is not known, so `{name}` spans each part's own values; write a `domain` so that the parts can be compared"
                ),
            );
            return false;
        };
        let mut written = false;
        for stream in streams {
            let Some(channel) = stream.channel_mut(name) else {
                continue;
            };
            let scale = channel
                .entry("scale")
                .or_insert_with(|| Value::Object(Map::new()));
            let Some(scale) = scale.as_object_mut() else {
                continue;
            };
            let zero = scale.get("domain").and_then(Value::as_str) == Some("zero-based");
            let [low, high] = if zero {
                [shared[0].min(0.0), shared[1].max(0.0)]
            } else {
                shared
            };
            if low < high {
                scale.insert("domain".to_owned(), json!([low, high]));
                written = true;
            }
        }
        written
    }

    /// A track starts at its first value (04 §5.1), so a part whose first time is later than
    /// the others' loses the silence before it.
    fn late_starts(&self, streams: &[Stream], report: &mut ImportReport) {
        let Some(probe) = &self.probe else {
            return;
        };
        let parts = self.turns.iter().flat_map(|turn| &turn.parts);
        let starts: Vec<f64> = streams
            .iter()
            .zip(parts)
            .filter_map(|(stream, part)| {
                let field = stream
                    .time
                    .as_ref()
                    .filter(|t| t.is_absolute())?
                    .field
                    .as_ref()?;
                let numbers = probe.numbers(field)?;
                let rows = part.rows.as_ref()?;
                let own = rows.iter().filter_map(|&row| numbers.get(row).copied());
                extent(own).map(|[start, _]| start)
            })
            .collect();
        if extent(starts).is_some_and(|[first, last]| first < last) {
            report.approximated(
                &self.at,
                "encoding.repeat.time",
                "the parts do not begin at the same time value; each plays from its own first value, without the silence before it",
            );
        }
    }
}
