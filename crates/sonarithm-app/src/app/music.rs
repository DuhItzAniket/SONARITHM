// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The musical settings of the inspector (C04-T09; ADR-0017 "Musical settings"): what each
//! scale costs before it is chosen (SDR-10), the instruments a track can play, and a short
//! phrase to hear one by.
//!
//! The phrase is a spec of three values, compiled like any other, so it sounds as the track
//! will: its instrument, its pitch range and, in Presentation mode, its scale. Its notes, low,
//! middle and high, are a sound-design proposal (INFER) until the listening check (HP-21).

use std::sync::Arc;

use serde_json::{Map, Value, json};
use sonarithm::music::{DEFAULT, Evidence, MODES, Scale, library};
use sonarithm::{Compiled, Datasets, Spec};
use sonarithm_core::score::PitchRange;

use super::{App, first_error};
use crate::codes;
use crate::ipc::{InstrumentInfo, IpcError, PreviewRefusal, Reply, Request, ScaleInfo};

/// The rate of the preview's three notes, in notes per second, so that all of them take less
/// than the 1 s that a preview may last (HS-04). Both are proposals (INFER, HP-21).
const PREVIEW_RATE: f64 = 4.0;

/// How long each of them is, in seconds: shorter than the time to the next one, so that they do
/// not run into each other with an instrument that ends slowly (INFER, HP-21).
const PREVIEW_NOTE_S: f64 = 0.2;

/// The kind of a library preset, beside the kinds of the spec's `instruments`.
const LIBRARY: &str = "library";

impl App {
    /// The commands of the musical settings.
    pub(super) fn music_request(&self, request: Request) -> Result<Reply, IpcError> {
        match request {
            Request::MusicScales { track, tonic } => self.music_scales(&track, &tonic),
            Request::InstrumentPreview { track } => self.instrument_preview(&track),
            other => Err(IpcError::new(
                &codes::BAD_REQUEST,
                format!("{} is not a command of the musical settings.", other.name()),
            )),
        }
    }

    /// `music_scales`: what each scale on `tonic`, and the one in the spec, costs in the pitch
    /// range of `track`. The range is the compiler's own, whatever unit the spec writes it in.
    fn music_scales(&self, track: &str, tonic: &str) -> Result<Reply, IpcError> {
        let effective = self.spec_with_defaults()?;
        let at = track_of(&effective, track)?;
        // Without the scale, whose range it is, so that one that cannot be read is no obstacle.
        let compiled = self.compile_preview(&effective, at, false)?;
        let range = compiled
            .score()
            .tracks
            .iter()
            .find_map(|track| track.pitch_range)
            .ok_or_else(|| {
                IpcError::new(&codes::COMPILE_FAILED, "The track has no pitch range.")
            })?;
        let even = evenly_spread(at);
        let quantize = effective.pointer("/music/quantize");
        let tuning = quantize.and_then(|quantize| quantize.get("tuning"));
        // A custom scale brings its own cents, and another scale takes its place.
        let named = |mode: &str| {
            let name = Value::String(format!("{tonic} {mode}"));
            Scale::from_spec(&name, tuning).or_else(|_| Scale::from_spec(&name, None))
        };
        let scales = MODES
            .iter()
            .map(|(mode, _)| named(mode).map(|scale| info(mode, &scale, range, even)))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| {
                IpcError::new(
                    &codes::BAD_REQUEST,
                    "A tonic is a letter from A to G, with # or b if need be.",
                )
            })?;
        let current = quantize
            .and_then(|quantize| Scale::from_spec(quantize.get("scale")?, tuning).ok())
            .map(|scale| info(scale.label(), &scale, range, even));
        Ok(Reply::MusicScales {
            low_hz: range.low.to_hz().0,
            high_hz: range.high.to_hz().0,
            scales,
            current,
        })
    }

    /// `instrument_preview`: plays three notes as `track` will play them.
    fn instrument_preview(&self, track: &str) -> Result<Reply, IpcError> {
        let refused = |reason| Reply::InstrumentPreview {
            played: false,
            reason: Some(reason),
            diagnostics: Vec::new(),
        };
        // Sonification off silences this too, as it does a point cue (sound-design §3.2).
        if !self.interaction().modalities[0] {
            return Ok(refused(PreviewRefusal::SonificationOff));
        }
        let effective = self.spec_with_defaults()?;
        let at = track_of(&effective, track)?;
        let compiled = self.compile_preview(&effective, at, true)?;
        let (instruments, diagnostics) = self.prepare_instruments(&compiled);
        let score = Arc::new(compiled.score().clone());
        Ok(match self.transport.preview(score, instruments)? {
            None => Reply::InstrumentPreview {
                played: true,
                reason: None,
                diagnostics,
            },
            Some(reason) => refused(reason),
        })
    }

    /// The session's spec as it sounds: the profile's values, then the compiler's defaults.
    fn spec_with_defaults(&self) -> Result<Value, IpcError> {
        let text = self
            .spec
            .as_deref()
            .ok_or_else(|| IpcError::new(&codes::NO_SPEC, "The session has no spec."))?;
        let (text, _) = self.effective_spec(text)?;
        let effective = sonarithm_spec::prepare::effective(&text).map_err(|diagnostics| {
            diagnostics.iter().find(|d| d.is_error()).map_or_else(
                || IpcError::new(&codes::COMPILE_FAILED, "The spec cannot be read."),
                IpcError::from_diagnostic,
            )
        })?;
        serde_json::from_str(&effective.canonical)
            .map_err(|err| IpcError::new(&codes::COMPILE_FAILED, format!("{err}.")))
    }

    /// Compiles the three notes of `track` in `effective`, with the spec's scale if `scale`.
    fn compile_preview(
        &self,
        effective: &Value,
        track: &Value,
        scale: bool,
    ) -> Result<Compiled, IpcError> {
        let spec = preview_spec(effective, track, scale);
        let spec = Spec::from_json_str(spec.to_string()).map_err(|err| first_error(&err))?;
        self.snr
            .compile_with(&spec, &Datasets::new())
            .map_err(|err| first_error(&err))
    }
}

/// The track named `id` of `spec`.
fn track_of<'a>(spec: &'a Value, id: &str) -> Result<&'a Value, IpcError> {
    spec["tracks"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|track| track["id"] == id)
        .ok_or_else(|| {
            IpcError::new(
                &codes::BAD_REQUEST,
                format!("The spec has no track with the ID {id}."),
            )
        })
}

/// A spec of three values, low, middle and high, that plays them as `track` of `spec` does:
/// its instrument, pitch range and pitch space, and with `scale` the spec's scale.
fn preview_spec(spec: &Value, track: &Value, scale: bool) -> Value {
    let written = &track["channels"]["pitch"];
    let mut pitch = Map::from_iter([
        ("field".to_owned(), json!("value")),
        // Low to high, whichever way the data goes.
        ("polarity".to_owned(), json!("positive")),
    ]);
    for key in ["range", "space"] {
        if let Some(value) = written.get(key) {
            pitch.insert(key.to_owned(), value.clone());
        }
    }
    let mut preview = json!({
        "specVersion": spec["specVersion"],
        "data": { "source": { "kind": "inline", "values": [
            { "at": 0, "value": 0 }, { "at": 1, "value": 1 }, { "at": 2, "value": 2 }
        ] } },
        "substrate": { "time": { "field": "at", "pace": { "pointsPerSecond": PREVIEW_RATE } } },
        "context": { "ticks": { "enabled": false }, "reference": { "kind": "none" } },
        "tracks": [{ "id": track["id"], "mark": "tone", "channels": {
            "pitch": pitch, "duration": { "value": { "s": PREVIEW_NOTE_S } }
        } }]
    });
    if let Some(name) = track["instrument"].as_str() {
        preview["tracks"][0]["instrument"] = json!(name);
        // Only the one that is played: another whose file is gone is no obstacle.
        if let Some(definition) = spec["instruments"].get(name) {
            preview["instruments"] = json!({ name: definition });
        }
    }
    if scale && let Some(quantize) = spec.pointer("/music/quantize") {
        preview["mode"] = json!("presentation");
        preview["music"] = json!({ "quantize": quantize });
    }
    preview
}

/// Whether equal steps of the data are equal steps of pitch in cents, so that a part of the
/// pitch range is the same part of the data's.
fn evenly_spread(track: &Value) -> bool {
    let pitch = &track["channels"]["pitch"];
    pitch["scale"]["type"] == "linear" && pitch["space"] == "log-frequency"
}

/// What `scale` costs in `range`, under `name`.
fn info(name: &str, scale: &Scale, range: PitchRange, even: bool) -> ScaleInfo {
    let cost = scale.cost_within(range);
    let span = range.high.0 - range.low.0;
    ScaleInfo {
        name: name.to_owned(),
        pitches: cost.map_or(0, |cost| u32::try_from(cost.pitches).unwrap_or(u32::MAX)),
        largest_shift_cents: cost.map_or(0.0, |cost| cost.largest_shift.0),
        same_within: cost
            .filter(|_| even && span > 0.0)
            .map(|cost| cost.widest.0 / span),
    }
}

/// The instruments a track can name: the library's, then those that `spec` defines. One that a
/// definition of the same name hides is not listed twice.
pub(super) fn instruments(spec: Option<&Value>) -> Vec<InstrumentInfo> {
    let defined = spec
        .and_then(|spec| spec.get("instruments"))
        .and_then(Value::as_object);
    let hidden = |name: &str| defined.is_some_and(|defined| defined.contains_key(name));
    library()
        .filter(|preset| !hidden(preset.name))
        .map(|preset| InstrumentInfo {
            name: preset.name.to_owned(),
            kind: LIBRARY.to_owned(),
            rules: preset.rules.iter().map(|&rule| rule.to_owned()).collect(),
            proposal: preset.evidence != Evidence::Rule,
            default: preset.name == DEFAULT,
        })
        .chain(
            defined
                .into_iter()
                .flatten()
                .map(|(name, definition)| InstrumentInfo {
                    name: name.clone(),
                    kind: definition["kind"].as_str().unwrap_or_default().to_owned(),
                    rules: Vec::new(),
                    proposal: false,
                    default: name == DEFAULT,
                }),
        )
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use sonarithm::{Sonarithm, Spec};
    use sonarithm_core::ScoreEvent;

    use super::preview_spec;

    /// HS-04 (sound-design §12): an instrument preview lasts at most 1 s, with each preset, and
    /// in Presentation mode with a scale.
    #[test]
    fn hs_04_an_instrument_preview_lasts_at_most_a_second() {
        let snr = Sonarithm::builder()
            .with_default_engines()
            .with_navigation()
            .build()
            .unwrap();
        for preset in sonarithm::music::library() {
            let track = json!({ "id": "t", "instrument": preset.name,
                "channels": { "pitch": { "field": "y" } } });
            for scale in [false, true] {
                let spec = json!({ "specVersion": "0.4", "mode": "presentation",
                    "music": { "quantize": { "scale": "C major" } } });
                let phrase = preview_spec(&spec, &track, scale);
                let compiled = snr
                    .compile(&Spec::from_json_str(phrase.to_string()).unwrap())
                    .unwrap();
                let score = compiled.score();
                assert_eq!(score.tracks[0].events.len(), 3);
                assert!(
                    score.header.duration.0 <= 1.0,
                    "{:?}",
                    score.header.duration
                );
                // A note's release lies inside its length, so notes that do not touch in the
                // Score do not run into each other, whatever the instrument.
                let notes: Vec<(f64, f64)> = score.tracks[0]
                    .events
                    .iter()
                    .filter_map(|event| match event {
                        ScoreEvent::Note(note) => Some((note.t.0, note.t.0 + note.dur.0)),
                        _ => None,
                    })
                    .collect();
                assert_eq!(notes.len(), 3);
                for pair in notes.windows(2) {
                    let gap = pair[1].0 - pair[0].1;
                    assert!(gap > 0.0, "{}: {gap}", preset.name);
                }
            }
        }
    }
}
