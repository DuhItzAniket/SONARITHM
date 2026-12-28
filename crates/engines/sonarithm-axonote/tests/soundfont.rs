// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! `SoundFont` playback (C04-T04): the provider's compile checks, loading untrusted bytes,
//! and the voices playing the tiny sine `SoundFont` that `sf2::sine_sf2` writes (none is
//! bundled, OD-22). Pitch stays continuous through per-note pitch bend (SDR-10); the voices
//! never allocate on the audio thread (coding-standards §11.5); and any render block size
//! gives the same samples.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::cast_precision_loss,
    clippy::float_cmp,
    reason = "integration test; clippy treats its helpers as non-test code"
)]

use std::sync::Arc;

use serde_json::{Value, json};
use sonarithm_axonote::codes;
use sonarithm_axonote::sf2::{sine_sf2, sine_sf2_with};
use sonarithm_axonote::soundfont::{Budgets, POLYPHONY, fading_glides};
use sonarithm_axonote::{Axonote, SoundFontProvider};
use sonarithm_compiler::{Compiled, Compiler, Failure, Platform};
use sonarithm_core::engine::{
    Budget, CancelToken, CompileContext, CompileError, InstrumentInfo, InstrumentVoices,
    PreparedInstrument, VoiceProvider,
};
use sonarithm_core::ids::{EngineId, TrackId};
use sonarithm_core::math;
use sonarithm_core::score::{
    Breakpoint, Glide, InstrumentRef, Note, ScoreEvent, ScoreTrack, TrackRole,
};
use sonarithm_core::{Cents, Seconds};
use sonarithm_data::DataBundle;
use sonarithm_numisona::Numisona;

const RATE: u32 = 48_000;

/// 11 periods of 440 Hz are exactly 1200 frames at 48 kHz, so the fixture is in tune.
fn font() -> Vec<u8> {
    sine_sf2(RATE, 440.0, 11)
}

fn info() -> InstrumentInfo {
    InstrumentInfo::new("piano", "soundfont", "fonts/piano.sf2")
}

fn prepared() -> Arc<dyn PreparedInstrument> {
    SoundFontProvider::new()
        .prepare(&info(), &font())
        .unwrap_or_else(|error| panic!("{error}"))
}

fn voices() -> Box<dyn InstrumentVoices> {
    prepared().voices(RATE)
}

/// Renders `frames` frames in pieces of `chunk`, returning the left channel.
fn render(voices: &mut dyn InstrumentVoices, frames: usize, chunk: usize) -> Vec<f32> {
    let mut left = vec![0.0; frames];
    let mut right = vec![0.0; frames];
    let mut done = 0;
    while done < frames {
        let n = chunk.min(frames - done);
        voices.render(&mut left[done..done + n], &mut right[done..done + n]);
        done += n;
    }
    left
}

fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |m, s| m.max(s.abs()))
}

/// The frequency of `samples` from its rising zero crossings, interpolated linearly.
fn frequency(samples: &[f32]) -> f64 {
    let mut first = None;
    let mut last = 0.0;
    let mut periods = 0_u32;
    for (i, pair) in samples.windows(2).enumerate() {
        let (a, b) = (f64::from(pair[0]), f64::from(pair[1]));
        if a < 0.0 && b >= 0.0 {
            let t = i as f64 + a / (a - b);
            if first.is_none() {
                first = Some(t);
            } else {
                periods += 1;
            }
            last = t;
        }
    }
    f64::from(periods) * f64::from(RATE) / (last - first.unwrap())
}

/// The frequency a note at `frequency` hertz sounds at, measured over 0.5 s after 0.05 s.
fn sounding(frequency_hz: f64) -> f64 {
    let mut voices = voices();
    voices.note_on(0, frequency_hz, 1.0, 0.0);
    let samples = render(voices.as_mut(), 26_400, 256);
    assert!(peak(&samples) > 0.01, "the note is silent");
    frequency(&samples[2_400..])
}

#[test]
fn sdr_10_a4_sounds_at_440_hz() {
    let measured = sounding(440.0);
    assert!((measured - 440.0).abs() < 1.0, "{measured} Hz");
}

#[test]
fn sdr_10_a_fractional_pitch_bends_instead_of_rounding_to_a_key() {
    let target = 440.0 * math::exp2(37.0 / 1200.0);
    let measured = sounding(target);
    assert!(
        (measured - target).abs() < 1.0,
        "{measured} Hz, wanted {target}"
    );
}

#[test]
fn sdr_10_set_frequency_moves_the_note_within_and_beyond_the_bend_range() {
    for target in [
        440.0 * math::exp2(150.0 / 1200.0),
        440.0 * math::exp2(7.0 / 12.0),
    ] {
        let mut voices = voices();
        voices.note_on(3, 440.0, 1.0, 0.0);
        render(voices.as_mut(), 4_800, 256);
        voices.set_frequency(3, target);
        let samples = render(voices.as_mut(), 26_400, 256);
        let measured = frequency(&samples[2_400..]);
        assert!(
            (measured - target).abs() < 1.0,
            "{measured} Hz, wanted {target}"
        );
    }
}

#[test]
fn note_off_releases_to_near_silence() {
    let mut voices = voices();
    voices.note_on(0, 440.0, 1.0, 0.0);
    render(voices.as_mut(), 4_800, 256);
    voices.note_off(0);
    let tail = render(voices.as_mut(), 14_400, 256);
    assert!(peak(&tail[4_800..]) < 1e-4, "peak {}", peak(&tail[4_800..]));
}

#[test]
fn reset_silences_at_once() {
    let mut voices = voices();
    for slot in 0..POLYPHONY {
        voices.note_on(slot, 220.0 + 20.0 * slot as f64, 0.5, 0.0);
    }
    render(voices.as_mut(), 4_810, 256);
    voices.reset();
    assert!(
        render(voices.as_mut(), 1_024, 100)
            .iter()
            .all(|s| *s == 0.0)
    );
    // The voices play again after a reset, with the same preset.
    voices.note_on(0, 440.0, 1.0, 0.0);
    assert!(peak(&render(voices.as_mut(), 4_800, 256)) > 0.01);
}

#[test]
fn render_adds_into_its_buffers() {
    let mut voices = voices();
    voices.note_on(0, 440.0, 1.0, 0.0);
    let mut left = vec![1.0; 512];
    let mut right = vec![1.0; 512];
    voices.render(&mut left, &mut right);
    assert!(left.iter().any(|s| *s != 1.0));
    let mut fresh = self::voices();
    fresh.note_on(0, 440.0, 1.0, 0.0);
    let alone = render(fresh.as_mut(), 512, 512);
    for (sum, part) in left.iter().zip(&alone) {
        assert_eq!(*sum, 1.0 + part);
    }
}

/// A scripted session, rendered between events in pieces of `chunk` frames.
fn session(chunk: usize) -> Vec<f32> {
    let mut voices = voices();
    let mut out = Vec::new();
    voices.note_on(0, 440.0, 0.8, -0.5);
    out.extend(render(voices.as_mut(), 1_000, chunk));
    voices.note_on(1, 523.25, 0.5, 0.5);
    out.extend(render(voices.as_mut(), 2_345, chunk));
    voices.set_frequency(0, 452.0);
    out.extend(render(voices.as_mut(), 777, chunk));
    voices.note_off(1);
    out.extend(render(voices.as_mut(), 3_000, chunk));
    voices.reset();
    voices.note_on(4, 330.0, 1.0, 0.0);
    out.extend(render(voices.as_mut(), 2_049, chunk));
    out
}

#[test]
fn any_render_block_size_gives_identical_output() {
    let reference = session(1024);
    assert!(peak(&reference) > 0.01);
    for chunk in [1, 64, 256] {
        assert!(session(chunk) == reference, "block size {chunk} differs");
    }
}

/// Fails if `f` allocated or freed memory on this thread.
fn assert_no_allocation(step: &str, f: impl FnOnce()) {
    let info = allocation_counter::measure(f);
    assert!(
        info.count_total == 0 && info.count_current == 0,
        "{step}: {info:?}"
    );
}

#[test]
fn the_voices_never_allocate_after_construction() {
    let mut voices = voices();
    let mut left = vec![0.0; 1_500];
    let mut right = vec![0.0; 1_500];
    // Warm up every path once, as a graph would before playing.
    voices.note_on(0, 440.0, 1.0, 0.0);
    voices.render(&mut left, &mut right);
    voices.reset();

    assert_no_allocation("note_on on every slot", || {
        for slot in 0..POLYPHONY {
            voices.note_on(slot, 200.0 + 30.0 * slot as f64, 0.5, 0.0);
        }
    });
    assert_no_allocation("render", || {
        for _ in 0..50 {
            voices.render(&mut left, &mut right);
        }
    });
    assert_no_allocation("set_frequency, bend and retrigger", || {
        for slot in 0..POLYPHONY {
            voices.set_frequency(slot, 210.0 + 30.0 * slot as f64);
            voices.set_frequency(slot, 800.0 + 30.0 * slot as f64);
        }
        voices.render(&mut left, &mut right);
    });
    // C04-T11: a glide widens its bend range on the way up and moves its gain and pan.
    assert_no_allocation("wide glides with gain and pan", || {
        for step in 0..100_u8 {
            let x = f64::from(step) / 100.0;
            for slot in 0..POLYPHONY {
                voices.set_frequency(slot, 100.0 * math::exp2(4.0 * x));
                voices.set_level(slot, 0.1 + 0.005 * f32::from(step), 0.01 * f32::from(step));
            }
            voices.render(&mut left[..64], &mut right[..64]);
        }
    });
    assert_no_allocation("note_off and the release", || {
        for slot in 0..POLYPHONY {
            voices.note_off(slot);
        }
        voices.render(&mut left, &mut right);
    });
    assert_no_allocation("out-of-range slots and frequencies", || {
        voices.note_on(POLYPHONY, 440.0, 1.0, 0.0);
        voices.note_on(0, f64::NAN, f32::NAN, f32::NAN);
        voices.set_frequency(99, 440.0);
        voices.set_level(99, 1.0, 0.0);
        voices.note_off(99);
        voices.render(&mut left[..7], &mut right[..7]);
    });
    assert_no_allocation("reset", || {
        voices.note_on(2, 440.0, 1.0, 0.0);
        voices.reset();
        voices.render(&mut left, &mut right);
    });
}

/// F-284, C04-T11, AGENTS rule 2: a font whose loop is only just long enough for notes. Every
/// glide past ±2 semitones starts the note again, all over the keyboard, and neither reads
/// outside the samples nor allocates.
#[test]
fn f_284_wide_glides_over_a_very_short_loop_stay_inside_it() {
    let mut voices = SoundFontProvider::new()
        .prepare(&info(), &with_loop(100, 171))
        .unwrap()
        .voices(sonarithm_axonote::soundfont::MIN_OUTPUT_RATE);
    let mut left = vec![0.0; 64];
    let mut right = vec![0.0; 64];
    voices.note_on(0, 8.0, 1.0, 0.0);
    assert_no_allocation("glides that start again", || {
        for step in 0..2_000_u32 {
            // Up and down over ten octaves and past both ends of the keyboard.
            let x = f64::from(step % 400) / 200.0;
            let x = if x > 1.0 { 2.0 - x } else { x };
            voices.set_frequency(0, 8.0 * math::exp2(11.0 * x));
            voices.set_frequency(0, 8.0 * math::exp2(11.0 * (1.0 - x)));
            voices.set_frequency(0, 8.0 * math::exp2(11.0 * x));
            voices.render(&mut left, &mut right);
        }
    });
    assert!(left.iter().all(|s| s.is_finite()));
}

fn track(notes: usize, glide: bool) -> ScoreTrack {
    let mut track = ScoreTrack::new(
        TrackId::new("v"),
        TrackRole::Data,
        EngineId::new("numisona"),
        InstrumentRef("piano".to_owned()),
    );
    for i in 0..notes {
        let t = 0.01 * i as f64;
        track.events.push(ScoreEvent::Note(Note::new(
            Seconds(t),
            Seconds(1.0),
            Cents(0.0),
        )));
    }
    if glide {
        track.events.push(ScoreEvent::Glide(Glide::new(
            Seconds(2.0),
            Seconds(3.0),
            vec![
                Breakpoint::new(Seconds(2.0), Cents(0.0)),
                Breakpoint::new(Seconds(3.0), Cents(700.0)),
            ],
        )));
    }
    track
}

fn context() -> CompileContext {
    CompileContext::new(0, Budget::default(), CancelToken::new())
}

#[test]
fn sdr_10_sixteen_overlapping_notes_are_a_compile_error() {
    let provider = SoundFontProvider::new();
    let mut cx = context();
    assert!(
        provider
            .check_track(&info(), &track(POLYPHONY, false), 0, &mut cx)
            .is_ok()
    );
    match provider.check_track(&info(), &track(POLYPHONY + 1, false), 0, &mut cx) {
        Err(CompileError::Diagnostic(diagnostic)) => {
            assert_eq!(diagnostic.code.as_str(), codes::SOUNDFONT_POLYPHONY.code);
            assert!(diagnostic.message.contains("16"), "{}", diagnostic.message);
        }
        other => panic!("expected SNR-ENG-520, got {other:?}"),
    }
}

/// C04-T11: a glide takes a channel as a note does, so it counts towards the 15.
#[test]
fn sdr_10_a_glide_counts_as_a_sounding_note() {
    let provider = SoundFontProvider::new();
    let mut cx = context();
    // The notes begin within 0.15 s and last 1 s; the glide sounds beside them.
    let with_glide = |notes: usize| {
        let mut track = track(notes, false);
        track.events.push(ScoreEvent::Glide(Glide::new(
            Seconds(0.0),
            Seconds(1.0),
            vec![Breakpoint::new(Seconds(0.0), Cents(0.0))],
        )));
        track
    };
    let most = with_glide(POLYPHONY - 1);
    assert!(provider.check_track(&info(), &most, 0, &mut cx).is_ok());
    match provider.check_track(&info(), &with_glide(POLYPHONY), 0, &mut cx) {
        Err(CompileError::Diagnostic(diagnostic)) => {
            assert_eq!(diagnostic.code.as_str(), codes::SOUNDFONT_POLYPHONY.code);
        }
        other => panic!("expected SNR-ENG-520, got {other:?}"),
    }
    assert!(
        cx.diagnostics().is_empty(),
        "a glide is nothing to warn about"
    );
}

/// C04-T11: glides on a preset that fades out by itself warn, naming the track and the
/// instrument; notes on it do not, nor do glides on one that holds.
#[test]
fn c04_t11_glides_on_a_fading_soundfont_warn() {
    let fading = SoundFontProvider::new()
        .prepare(&info(), &sine_sf2_with(RATE, 440.0, 11, &[]))
        .unwrap();
    assert!(!fading.holds());
    let glides = track(2, true);
    let warning = fading_glides(&info(), &glides, fading.as_ref()).unwrap();
    assert_eq!(warning.code.as_str(), "SNR-ENG-525");
    assert!(!warning.is_error());
    for part in ["`v`", "`piano`", "fades out by itself"] {
        assert!(
            warning.message.contains(part),
            "{part}: {}",
            warning.message
        );
    }
    assert!(fading_glides(&info(), &track(2, false), fading.as_ref()).is_none());
    let holding = prepared();
    assert!(holding.holds());
    assert!(fading_glides(&info(), &glides, holding.as_ref()).is_none());
}

/// C04-T11: the gain and pan of a sounding note move, without a new onset and without a step
/// in the output; a slot with no note is left alone.
#[test]
fn c04_t11_set_level_moves_gain_and_pan_without_a_click() {
    let mut voices = voices();
    voices.set_level(2, 1.0, 1.0);
    assert!(render(voices.as_mut(), 640, 64).iter().all(|s| *s == 0.0));
    let both = |voices: &mut dyn InstrumentVoices, frames: usize| {
        let (mut left, mut right) = (vec![0.0; frames], vec![0.0; frames]);
        voices.render(&mut left, &mut right);
        (left, right)
    };
    voices.note_on(2, 440.0, 0.25, 0.0);
    let (mut signal, centre) = both(voices.as_mut(), 4_800);
    assert!((peak(&signal[2_400..]) / peak(&centre[2_400..]) - 1.0).abs() < 0.01);
    let quiet = peak(&signal[2_400..]);
    voices.set_level(2, 1.0, -1.0);
    let (left, right) = both(voices.as_mut(), 4_800);
    // Hard left from the centre is another 3 dB, on top of the 12 dB of the gain.
    let ratio = peak(&left[2_400..]) / quiet;
    assert!(
        (ratio - 4.0 * std::f32::consts::SQRT_2).abs() < 0.1,
        "{ratio}"
    );
    assert!(peak(&right[2_400..]) < 1e-3 * quiet, "nothing on the right");
    // The steepest step of a 440 Hz sine at the louder level, with 5 % for the ramp.
    let steepest = 1.05 * peak(&left[2_400..]) * std::f32::consts::TAU * 440.0 / 48_000.0;
    signal.extend(left);
    let step = signal
        .windows(2)
        .fold(0.0_f32, |most, pair| most.max((pair[1] - pair[0]).abs()));
    assert!(step <= steepest, "{step} against {steepest}");
}

/// C04-T11: past the bend range the note goes on sounding, however far it moves inside the
/// safe range: its phase is continuous, so no step is steeper than the sine itself.
#[test]
fn sdr_10_a_wide_move_has_no_new_onset() {
    let mut voices = voices();
    voices.note_on(0, 220.0, 1.0, 0.0);
    let mut signal = render(voices.as_mut(), 4_800, 256);
    let top = 220.0 * math::exp2(2.0);
    for step in 1..=200 {
        voices.set_frequency(0, 220.0 * math::exp2(f64::from(step) / 100.0));
        signal.extend(render(voices.as_mut(), 64, 64));
    }
    let level = f64::from(peak(&signal[2_400..]));
    let steepest = 1.05 * level * std::f64::consts::TAU * top / f64::from(RATE);
    let most = signal.windows(2).fold(0.0_f64, |most, pair| {
        most.max(f64::from((pair[1] - pair[0]).abs()))
    });
    assert!(most <= steepest, "{most} against {steepest}");
    // Never silent on the way, as it would be at a release.
    let least = signal[2_400..]
        .as_chunks::<480>()
        .0
        .iter()
        .map(|part| peak(part))
        .fold(f32::MAX, f32::min);
    assert!(f64::from(least) > 0.95 * level, "{least} of {level}");
}

#[test]
fn malformed_bytes_are_refused_without_panicking() {
    let provider = SoundFontProvider::new();
    let good = font();
    let mut inputs: Vec<Vec<u8>> = vec![
        Vec::new(),
        b"RIFF".to_vec(),
        vec![0xFF; 4096],
        good[..good.len() / 2].to_vec(),
        good[..good.len() - 1].to_vec(),
    ];
    // Every bag index set out of range.
    let mut bad_index = good.clone();
    let at = bad_index.windows(4).position(|w| w == b"pbag").unwrap() + 8;
    bad_index[at..at + 2].copy_from_slice(&u16::MAX.to_le_bytes());
    inputs.push(bad_index);
    for (i, bytes) in inputs.iter().enumerate() {
        match provider.prepare(&info(), bytes) {
            Err(error) => assert_eq!(error.code, codes::SOUNDFONT_UNREADABLE.code, "input {i}"),
            Ok(_) => panic!("input {i} was accepted"),
        }
    }
}

#[test]
fn a_file_over_budget_is_refused() {
    let mut budgets = Budgets::DEFAULT;
    budgets.max_file_bytes = 1_000;
    let error = SoundFontProvider::with_budgets(budgets)
        .prepare(&info(), &font())
        .unwrap_err();
    assert_eq!(error.code, codes::SOUNDFONT_BUDGET.code);
}

#[test]
fn a_missing_bank_and_program_is_refused() {
    let error = SoundFontProvider::new()
        .prepare(&info().with_patch(1, 0), &font())
        .unwrap_err();
    assert_eq!(error.code, codes::SOUNDFONT_NO_PRESET.code);
    assert!(error.message.contains("0:0"), "{}", error.message);
}

#[test]
fn prepared_instruments_report_their_name_and_polyphony() {
    let instrument = prepared();
    assert_eq!(instrument.name(), "piano");
    assert_eq!(instrument.polyphony(), POLYPHONY);
}

#[test]
fn sdr_29_the_mallet_is_a_builtin_preset() {
    let provider = SoundFontProvider::new();
    assert!(provider.is_builtin("mallet"));
    assert!(!provider.is_builtin("piano"));
}

/// A v0.2 spec whose one tone track plays the instrument `name`, defined as a `SoundFont`.
fn spec(name: &str) -> Value {
    let rows: Vec<Value> = [3.0, 3.4, 4.1, 4.6]
        .iter()
        .zip(0_u32..)
        .map(|(v, t)| json!({ "t": t, "v": v }))
        .collect();
    json!({
        "specVersion": "0.2",
        "data": { "source": { "kind": "inline", "values": rows } },
        "substrate": { "time": { "field": "t" } },
        "tracks": [
            {
                "id": "v",
                "mark": "tone",
                "instrument": name,
                "channels": { "pitch": { "field": "v" } }
            }
        ],
        "instruments": { name: { "kind": "soundfont", "path": "fonts/piano.sf2" } }
    })
}

fn compile(spec: &Value) -> Result<Compiled, Failure> {
    assert!(sonarithm_axonote::is_used_by(spec));
    let platform = Platform::new();
    let numisona = Numisona::new();
    let axonote = Axonote::for_spec(spec);
    let compiler: Compiler<DataBundle> = Compiler::new(&[&platform, &numisona, &axonote]).unwrap();
    compiler.compile(&spec.to_string(), &CancelToken::new())
}

#[test]
fn a_soundfont_instrument_compiles_and_records_axonote() {
    let compiled = compile(&spec("piano")).unwrap_or_else(|f| panic!("{f:?}"));
    assert_eq!(compiled.instruments.len(), 1);
    let instrument = &compiled.instruments[0];
    assert_eq!(instrument.name, "piano");
    assert_eq!(instrument.kind, "soundfont");
    assert_eq!(instrument.path, "fonts/piano.sf2");
    assert_eq!((instrument.bank, instrument.program), (0, 0));
    assert!(
        compiled
            .score
            .header
            .engines
            .keys()
            .any(|id| id.as_str() == "axonote")
    );
}

#[test]
fn a_soundfont_named_like_a_preset_hides_it() {
    let compiled = compile(&spec("mallet")).unwrap_or_else(|f| panic!("{f:?}"));
    assert!(
        compiled
            .diagnostics
            .iter()
            .any(|d| d.code.as_str() == "SNR-COMP-035")
    );
}

/// The fixture with its sample header's loop points set to `start_loop` and `end_loop`.
fn with_loop(start_loop: u32, end_loop: u32) -> Vec<u8> {
    let mut bytes = font();
    let at = bytes
        .windows(4)
        .position(|w| w == b"shdr")
        .expect("the fixture has a sample header chunk")
        + 8;
    bytes[at + 28..at + 32].copy_from_slice(&start_loop.to_le_bytes());
    bytes[at + 32..at + 36].copy_from_slice(&end_loop.to_le_bytes());
    bytes
}

/// F-284 (found by the seeded `sf2_prepare` fuzz run): a loop that reaches past the sample
/// data would make rustysynth read out of bounds on the audio thread, so prepare refuses
/// it with `SNR-ENG-521`.
#[test]
fn f_284_a_loop_past_the_sample_data_is_refused() {
    let Err(error) = SoundFontProvider::new().prepare(&info(), &with_loop(0, 1_000_000)) else {
        panic!("a loop past the data must be refused");
    };
    assert_eq!(error.code, "SNR-ENG-521");
}

/// F-284: a loop shorter than the step its highest pitch takes per sample would make the
/// reader step past the loop's end in one sample, so prepare refuses it.
#[test]
fn f_284_a_loop_shorter_than_the_largest_step_is_refused() {
    let Err(error) = SoundFontProvider::new().prepare(&info(), &with_loop(100, 102)) else {
        panic!("a two-sample loop must be refused");
    };
    assert_eq!(error.code, "SNR-ENG-521");
    assert!(error.message.contains("step"), "{}", error.message);
}

/// The fixture's 1200-sample loop is long enough at every key, so it still prepares.
#[test]
fn f_284_the_fixture_s_loop_is_safe() {
    assert!(SoundFontProvider::new().prepare(&info(), &font()).is_ok());
}

/// Below the lowest output rate the step bound assumes, the voices are silent.
#[test]
fn voices_below_the_lowest_output_rate_are_silent() {
    let mut voices = prepared().voices(sonarithm_axonote::soundfont::MIN_OUTPUT_RATE - 1);
    voices.note_on(0, 440.0, 1.0, 0.0);
    let samples = render(voices.as_mut(), 2_048, 256);
    assert!(samples.iter().all(|s| *s == 0.0));
}

/// Maintenance review of F-284: rustysynth reads a sample's rate as i32, so a stored rate
/// of 2^31 or more is negative, which would walk a looping reader below the data on the
/// audio thread. A region whose sample has no positive rate is refused.
#[test]
fn f_284_a_negative_sample_rate_is_refused() {
    let mut bytes = font();
    let at = bytes
        .windows(4)
        .position(|w| w == b"shdr")
        .expect("the fixture has a sample header chunk")
        + 8;
    bytes[at + 36..at + 40].copy_from_slice(&u32::MAX.to_le_bytes());
    let Err(error) = SoundFontProvider::new().prepare(&info(), &bytes) else {
        panic!("a negative sample rate must be refused");
    };
    assert_eq!(error.code, "SNR-ENG-521");
    assert!(error.message.contains("sample rate"), "{}", error.message);
}
