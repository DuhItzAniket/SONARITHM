// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Voices and voice pools (06 §3). Real-time only after construction.
//!
//! A voice plays one planned event: a tone, a glide or an earcon. Pools are preallocated
//! from the plan's polyphony (05 §5), counted from how long voices sound, so a Score does
//! not steal at any supported speed (#443). When a pool is still full, a voice already
//! fading out is stolen first, then the oldest, a deterministic rule (coding-standards
//! §11.2); the steal is counted, and the graph fades the stolen voice's last output so it
//! does not click.
//!
//! Glides update pitch, gain, pan and brightness every [`CONTROL_PERIOD`] frames of the
//! voice's own clock, so the output does not depend on how the host splits blocks.
//!
//! A sounding voice follows a change of the transport's speed ([`Voice::change_speed`],
//! F-287): phase, filter and envelope run in device frames and are not touched, while the
//! curve of a glide, the reading of an audified series and the end of every voice are tied to
//! the score.

use sonarithm_core::{Cents, Db, Hz, Pan, SampleRate, Seconds};
use sonarithm_dsp::env::{MIN_RAMP, ramp_frames};
use sonarithm_dsp::{
    Adsr, AdsrParams, Biquad, BiquadKind, Oscillator, PanGains, Stage, Waveform, sine_turns,
    sine_turns_unit,
};

use crate::earcon::{Earcon, EarconSound};
use crate::plan::{EventKind, GlideRef, Instrument, PlannedBreakpoint, PlannedEvent, TrackPlan};

/// Frames between glide parameter updates (0.67 ms at 48 kHz).
pub(crate) const CONTROL_PERIOD: u32 = 32;

/// Mallet partial amplitudes, normalized so their sum is 1 (sound-design §3.1 proposal:
/// 1, 0.5, 0.25, 0.125).
const MALLET_PARTIALS: [f64; 4] = [8.0 / 15.0, 4.0 / 15.0, 2.0 / 15.0, 1.0 / 15.0];

/// The mallet's decay: a time constant of 150 ms towards 30 % of the peak. A05
/// provisional values; sound-design §3.1 asks only for "percussive decay within the note"
/// (B07 co-design).
const MALLET_DECAY: Seconds = Seconds(0.150);
const MALLET_SUSTAIN: f64 = 0.3;

/// The square preset's comfort low-pass never opens above 8 kHz (sound-design §11;
/// A05 provisional value).
const SQUARE_COMFORT_CUTOFF: f64 = 8_000.0;

/// The clarinet-like preset's low-pass: from 1.4 to 8 times the fundamental over the
/// brightness range, never above 4 kHz (C04-T03 proposal, INFER, TODO(verify) with HP-21).
const CLARINET_CUTOFF: (f64, f64, f64) = (0.5, 2.5, 4_000.0);

/// The soft pad's low-pass: from 1 to 4 times the fundamental, never above 2 kHz, so the
/// sustained pad stays dark (sound-design §11; C04-T03 proposal, INFER, TODO(verify) with
/// HP-21).
const PAD_CUTOFF: (f64, f64, f64) = (0.0, 2.0, 2_000.0);

/// The soft pad's onset and release, as multiples of the note's SDR-22 ramp (C04-T03
/// proposal, INFER, TODO(verify) with HP-21).
const PAD_RAMP_FACTOR: u32 = 2;

/// The highest partial frequency kept, as a fraction of the sample rate.
const PARTIAL_LIMIT: f64 = 0.45;

/// The mallet's brightness is a spectral tilt rather than a filter: partial `k` is weighted
/// by `t^(k−1)` with `t = 2^(2b − 1)` (0.5 at brightness 0, 1 at 0.5, 2 at 1; A05
/// provisional mapping), then the weights are normalized to sum to 1.
fn mallet_weights(increment: f64, brightness: f64) -> [f64; 4] {
    let tilt = sonarithm_core::math::exp2(2.0 * brightness.clamp(0.0, 1.0) - 1.0);
    let mut weights = [0.0; 4];
    let mut factor = 1.0;
    for (k, (weight, amplitude)) in weights.iter_mut().zip(MALLET_PARTIALS).enumerate() {
        // Band-limited: partials at or above 0.45 of the sample rate are left out.
        #[expect(clippy::cast_precision_loss, reason = "k is at most 4")]
        let harmonic = (k + 1) as f64;
        if harmonic * increment < PARTIAL_LIMIT {
            *weight = amplitude * factor;
        }
        factor *= tilt;
    }
    let sum: f64 = weights.iter().sum();
    if sum > 0.0 {
        for weight in &mut weights {
            *weight /= sum;
        }
    }
    weights
}

/// The low-pass cutoff for a brightness in [0, 1]: from 2 to 32 times the fundamental
/// (A05 provisional mapping), capped at 0.45 of the sample rate.
fn brightness_cutoff(
    frequency: f64,
    brightness: f64,
    instrument: Instrument,
    rate: SampleRate,
) -> Hz {
    let brightness = brightness.clamp(0.0, 1.0);
    let mapped = |(offset, span, cap): (f64, f64, f64)| {
        (frequency * sonarithm_core::math::exp2(offset + span * brightness)).min(cap)
    };
    let cutoff = match instrument {
        Instrument::ClarinetLike => mapped(CLARINET_CUTOFF),
        Instrument::SoftPad => mapped(PAD_CUTOFF),
        Instrument::Square => mapped((1.0, 4.0, SQUARE_COMFORT_CUTOFF)),
        _ => frequency * sonarithm_core::math::exp2(1.0 + 4.0 * brightness),
    };
    Hz(cutoff.min(PARTIAL_LIMIT * f64::from(rate.get())))
}

/// Samples per chunk when the mallet computes its phases ahead of its partials.
const MALLET_CHUNK: usize = 64;

/// The low-pass cutoff of the click (sound-design §7.1: "low-passed near 8 kHz for
/// comfort").
const CLICK_CUTOFF: Hz = Hz(8_000.0);

/// The sound source of a voice.
#[derive(Clone, Copy, Debug)]
#[expect(
    clippy::large_enum_variant,
    reason = "voices live in preallocated pools; boxing would allocate on the audio thread"
)]
enum Source {
    /// One oscillator: sine, triangle, saw or square.
    Wave(Oscillator),
    /// Harmonic partials of one phase (the mallet).
    Mallet {
        phase: f64,
        increment: f64,
        brightness: f64,
        weights: [f64; 4],
    },
    /// An earcon synthesizer.
    Earcon(Earcon),
    /// Seeded white noise through a low-pass (the click).
    Noise { state: u64, filter: Biquad },
    /// An audified series: a buffer of the track plan, read from `pos` in steps of `step`
    /// (the transport speed), linearly interpolated (RFC-0007 §3).
    Buffer { index: u32, pos: f64, step: f64 },
}

impl Source {
    /// A click with seeded noise (SDR-02), so every render of a Score sounds the same.
    fn click(seed: u64, rate: SampleRate) -> Self {
        Self::Noise {
            // xorshift needs a non-zero state.
            state: crate::earcon::splitmix(seed) | 1,
            filter: Biquad::new(
                BiquadKind::LowPass,
                CLICK_CUTOFF,
                sonarithm_dsp::filter::BUTTERWORTH_Q,
                rate,
            ),
        }
    }

    fn new(instrument: Instrument) -> Self {
        let wave = |waveform| Self::Wave(Oscillator::new(waveform));
        // Exhaustive, so a new preset cannot fall back to the mallet unnoticed (C04-T03). The
        // click's source is `Source::click`; it never comes here.
        match instrument {
            Instrument::Sine => wave(Waveform::Sine),
            Instrument::Square | Instrument::ClarinetLike => wave(Waveform::Square),
            Instrument::Triangle | Instrument::SoftPad => wave(Waveform::Triangle),
            Instrument::Saw => wave(Waveform::Saw),
            Instrument::Mallet | Instrument::Click => Self::Mallet {
                phase: 0.0,
                increment: 0.0,
                brightness: 0.5,
                weights: [0.0; 4],
            },
        }
    }

    fn set_frequency(&mut self, frequency: Hz, rate: SampleRate) {
        match self {
            Self::Wave(osc) => osc.set_frequency(frequency, rate),
            Self::Mallet {
                increment,
                brightness,
                weights,
                ..
            } => {
                let inc = frequency.0 / f64::from(rate.get());
                *increment = if inc.is_finite() && inc > 0.0 {
                    inc
                } else {
                    0.0
                };
                *weights = mallet_weights(*increment, *brightness);
            }
            Self::Earcon(_) | Self::Noise { .. } | Self::Buffer { .. } => {}
        }
    }

    /// Goes on from where `old`, a source of the same kind, is: its phase, or an earcon's or
    /// a click's whole state. Pitch and brightness stay this source's own. For a buffer see
    /// `Voice::read_on_from`.
    fn go_on_from(&mut self, old: &Self) {
        match (self, old) {
            (Self::Wave(osc), Self::Wave(old)) => osc.go_on_from(old),
            (Self::Mallet { phase, .. }, Self::Mallet { phase: old, .. }) => *phase = *old,
            (Self::Earcon(earcon), Self::Earcon(old)) => *earcon = *old,
            (
                Self::Noise { state, filter },
                Self::Noise {
                    state: old_state,
                    filter: old_filter,
                },
            ) => {
                *state = *old_state;
                *filter = *old_filter;
            }
            _ => {}
        }
    }

    /// Writes the next `out.len()` samples: the same samples as calling `next_sample` for
    /// each.
    fn fill(&mut self, out: &mut [f32]) {
        match self {
            Self::Wave(osc) => osc.fill(out),
            // With the phase in [0, 1) and an increment below 1/2 the phase stays in [0, 1),
            // so the partials can use the cheaper sine (PB-03). Any other mallet, which only
            // a frequency near the sample rate can produce, plays sample by sample.
            Self::Mallet {
                phase,
                increment,
                weights,
                ..
            } if *phase < 1.0 && *increment < 0.5 => {
                mallet_fill(out, phase, *increment, *weights);
            }
            _ => {
                for sample in out {
                    *sample = self.next_sample();
                }
            }
        }
    }

    /// Sets the brightness of the mallet's partials; other sources are filtered instead.
    fn set_brightness(&mut self, value: f64) {
        if let Self::Mallet {
            increment,
            brightness,
            weights,
            ..
        } = self
        {
            *brightness = value;
            *weights = mallet_weights(*increment, value);
        }
    }

    #[inline]
    fn next_sample(&mut self) -> f32 {
        match self {
            Self::Wave(osc) => osc.next_sample(),
            Self::Mallet {
                phase,
                increment,
                weights,
                ..
            } => {
                // sin(kθ) by the Chebyshev recurrence sin(kθ) = 2cos θ · sin((k−1)θ) −
                // sin((k−2)θ): two polynomial evaluations for all four partials.
                let p = *phase;
                let (s1, cos) = (sine_turns(p), sine_turns(p + 0.25));
                let s2 = 2.0 * cos * s1;
                let s3 = 2.0 * cos * s2 - s1;
                let s4 = 2.0 * cos * s3 - s2;
                let [w1, w2, w3, w4] = *weights;
                let sum = w1 * s1 + w2 * s2 + w3 * s3 + w4 * s4;
                *phase += *increment;
                if *phase >= 1.0 {
                    *phase -= 1.0;
                }
                to_f32(sum)
            }
            Self::Earcon(earcon) => earcon.next_sample(),
            // Buffers are read in `Voice::render`, which has the track plan.
            Self::Buffer { .. } => 0.0,
            Self::Noise { state, filter } => {
                *state ^= *state << 13;
                *state ^= *state >> 7;
                *state ^= *state << 17;
                // The top 24 bits as a uniform value in [−1, 1).
                #[expect(clippy::cast_precision_loss, reason = "24 bits fit an f32 exactly")]
                let uniform = (*state >> 40) as f32 / 8_388_608.0 - 1.0;
                filter.process(uniform)
            }
        }
    }
}

/// The mallet's samples for a phase in [0, 1) and an increment below 1/2: the same
/// arithmetic as `Source::next_sample`, with the phases of a chunk computed first so the
/// partials of several samples can be computed per instruction (PB-03).
fn mallet_fill(out: &mut [f32], phase: &mut f64, increment: f64, weights: [f64; 4]) {
    let [w1, w2, w3, w4] = weights;
    let mut phases = [0.0; MALLET_CHUNK];
    for chunk in out.chunks_mut(MALLET_CHUNK) {
        for slot in phases.iter_mut().take(chunk.len()) {
            *slot = *phase;
            *phase += increment;
            if *phase >= 1.0 {
                *phase -= 1.0;
            }
        }
        for (sample, &p) in chunk.iter_mut().zip(phases.iter()) {
            // p is in [0, 1) and p + 1/4 in [1/4, 5/4]: both in `sine_turns_unit`'s range.
            let (s1, cos) = (sine_turns_unit(p), sine_turns_unit(p + 0.25));
            let s2 = 2.0 * cos * s1;
            let s3 = 2.0 * cos * s2 - s1;
            let s4 = 2.0 * cos * s3 - s2;
            *sample = to_f32(w1 * s1 + w2 * s2 + w3 * s3 + w4 * s4);
        }
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "samples and gains are f32 (coding-standards §10)"
)]
#[inline]
fn to_f32(x: f64) -> f32 {
    x as f32
}

/// A glide's position in its breakpoint list.
#[derive(Clone, Copy, Debug)]
pub(crate) struct GlideState {
    first: u32,
    count: u32,
    /// The breakpoint at or before the current frame, relative to `first`.
    segment: u32,
}

/// A glide's parameters at one score frame.
#[derive(Clone, Copy, Debug)]
pub(crate) struct GlidePoint {
    pub(crate) cents: f64,
    pub(crate) gain_db: f64,
    /// The stereo position, track pan included.
    pub(crate) pan: f64,
    brightness: f64,
}

impl GlideState {
    /// `glide` at its first breakpoint.
    pub(crate) fn new(glide: GlideRef) -> Self {
        Self {
            first: glide.first,
            count: glide.count,
            segment: 0,
        }
    }

    /// The glide's breakpoints in `track`.
    fn points(self, track: &TrackPlan) -> &[PlannedBreakpoint] {
        track
            .breakpoints
            .get(self.first as usize..(self.first + self.count) as usize)
            .unwrap_or_default()
    }

    /// Goes to the breakpoint at or before the score `frame`, forwards or back. RT-safe: a
    /// binary search.
    pub(crate) fn place(&mut self, track: &TrackPlan, frame: u64) {
        let passed = self
            .points(track)
            .partition_point(|point| point.frame <= frame);
        self.segment = u32::try_from(passed.saturating_sub(1)).unwrap_or(u32::MAX);
    }

    /// The parameters at the score `frame`, which is not before the last one asked for:
    /// linear between breakpoints, and the first or last breakpoint's outside them. `None`
    /// without breakpoints.
    pub(crate) fn at(&mut self, track: &TrackPlan, frame: u64) -> Option<GlidePoint> {
        let points = self.points(track);
        while (self.segment as usize + 1) < points.len()
            && points
                .get(self.segment as usize + 1)
                .is_some_and(|p| p.frame <= frame)
        {
            self.segment += 1;
        }
        let &a = points.get(self.segment as usize)?;
        let b = points.get(self.segment as usize + 1).copied().unwrap_or(a);
        let w = if b.frame > a.frame && frame > a.frame {
            #[expect(clippy::cast_precision_loss, reason = "frame counts below 2^53")]
            let w = ((frame - a.frame) as f64 / (b.frame - a.frame) as f64).min(1.0);
            w
        } else {
            0.0
        };
        let mix = |x: f64, y: f64| x + (y - x) * w;
        Some(GlidePoint {
            cents: mix(a.cents, b.cents),
            gain_db: mix(a.gain_db, b.gain_db),
            pan: mix(a.pan, b.pan),
            brightness: mix(a.brightness, b.brightness),
        })
    }
}

/// The device frames in which `frames` score frames pass at `speed`, to the nearest one.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "frame counts below 2^53, speed validated positive by the transport"
)]
fn device_frames(frames: f64, speed: f64) -> u64 {
    (frames / speed).round() as u64
}

/// The device frames that the score `position` is into an event that starts at `onset`, at
/// `speed`; at least one, because a voice at its first frame has its full onset.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "frame counts below 2^53; speed is positive"
)]
pub(crate) fn frames_into(onset: u64, position: f64, speed: f64) -> u64 {
    ((position - onset as f64) / speed).max(1.0) as u64
}

/// The line from a voice's frames to score frames: at the voice's frame `pos` the score is at
/// `frame`, and each frame moves it by `speed`. It starts at the event's onset, and at the
/// transport's position, to the whole frame, after a change of speed (F-287).
#[derive(Clone, Copy, Debug)]
struct ScoreClock {
    pos: u64,
    frame: u64,
    speed: f64,
}

impl ScoreClock {
    /// The score frame at the voice's frame `pos`, which is not before the clock's own.
    fn at(self, pos: u64) -> u64 {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss,
            reason = "frame counts below 2^53; speed validated positive"
        )]
        let passed = (pos.saturating_sub(self.pos) as f64 * self.speed) as u64;
        self.frame + passed
    }
}

/// A forced fade-out (seek, loop wrap, pause) of `total` frames.
#[derive(Clone, Copy, Debug)]
struct Fade {
    remaining: u32,
    total: u32,
}

/// One sounding event.
#[derive(Clone, Copy, Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "facts that hold independently of each other, not one state in pieces"
)]
pub(crate) struct Voice {
    active: bool,
    /// Started, and no frame played yet.
    fresh: bool,
    /// The event's first score frame and what it plays: with the track, what tells one
    /// event from another across a plan swap (F-263).
    onset: u64,
    kind: EventKind,
    /// Whether a voice of the graph that replaces this one's goes on with this sound.
    handed_over: bool,
    /// Start order, for oldest-first stealing.
    age: u64,
    /// Score frames the event lasts.
    length: u64,
    /// The fewest frames the voice lasts, its two ramps (#443).
    least: u64,
    /// Frames played since the event's start (offset included).
    pos: u64,
    /// Where the voice is in the score.
    clock: ScoreClock,
    /// The frame at which the sound ends.
    len: u64,
    /// The frame at which the release starts.
    release_at: u64,
    /// Whether a change of speed made the release start early, and shorter (F-287).
    shortened: bool,
    env: Adsr,
    fade: Option<Fade>,
    source: Source,
    filter: Option<Biquad>,
    glide: Option<GlideState>,
    instrument: Instrument,
    left: f32,
    right: f32,
    /// Per-frame steps of `left` and `right` towards the next glide control point.
    step_left: f32,
    step_right: f32,
    countdown: u32,
    /// The last frame this voice added to its bus, per channel: what a steal must fade
    /// from (#443).
    last: [f32; 2],
}

impl Default for Voice {
    fn default() -> Self {
        let rate = SampleRate::HZ_48000;
        Self {
            active: false,
            fresh: false,
            onset: 0,
            kind: EventKind::Earcon {
                kind: EarconSound::Stream,
                gain: 0.0,
            },
            handed_over: false,
            age: 0,
            length: 0,
            least: 0,
            pos: 0,
            clock: ScoreClock {
                pos: 0,
                frame: 0,
                speed: 1.0,
            },
            len: 0,
            release_at: 0,
            shortened: false,
            env: Adsr::new(&AdsrParams::note(Seconds(1.0)), rate),
            fade: None,
            source: Source::new(Instrument::Sine),
            filter: None,
            glide: None,
            instrument: Instrument::Sine,
            left: 0.0,
            right: 0.0,
            step_left: 0.0,
            step_right: 0.0,
            countdown: 0,
            last: [0.0; 2],
        }
    }
}

/// How a voice starts: at its onset, or part-way through (after a seek or resume).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Start {
    /// Device frames to skip into the event.
    pub(crate) offset: u64,
    /// Playback speed (score frames per device frame).
    pub(crate) speed: f64,
    /// Start order.
    pub(crate) age: u64,
    /// Seed for noise sources.
    pub(crate) noise_seed: u64,
}

impl Voice {
    pub(crate) fn is_active(&self) -> bool {
        self.active
    }

    pub(crate) fn age(&self) -> u64 {
        self.age
    }

    /// Whether the voice is fading out (a seek, loop wrap or pause).
    pub(crate) fn is_fading(&self) -> bool {
        self.fade.is_some()
    }

    /// The score frame after the event's last one.
    fn end(&self) -> u64 {
        self.onset.saturating_add(self.length)
    }

    /// The last frame the voice added to its bus, per channel (#443).
    pub(crate) fn last_output(&self) -> [f32; 2] {
        self.last
    }

    /// Starts `event` of `track`. RT-safe: arithmetic and `libm` only.
    pub(crate) fn start(
        &mut self,
        event: &PlannedEvent,
        track: &TrackPlan,
        rate: SampleRate,
        at: Start,
    ) {
        let sound = Sound::of(event, track, rate, at.noise_seed);
        let least = 2 * u64::from(sound.ramp);
        let params = envelope(
            event.kind,
            sound.instrument,
            sound.ramp,
            rate,
            at.offset > 0,
        );
        let mut env = Adsr::new(&params, rate);
        env.trigger();
        let gain = sound.gain * track.gain;
        let Sound {
            instrument,
            pan,
            frequency,
            brightness,
            source,
            ..
        } = sound;
        *self = Self {
            active: true,
            fresh: true,
            onset: event.start,
            kind: event.kind,
            handed_over: false,
            age: at.age,
            length: event.length,
            least,
            // `place` sets these.
            pos: 0,
            clock: ScoreClock {
                pos: 0,
                frame: event.start,
                speed: at.speed,
            },
            len: 0,
            release_at: 0,
            shortened: false,
            env,
            fade: None,
            source,
            filter: None,
            glide: match event.kind {
                EventKind::Glide(glide) => Some(GlideState::new(glide)),
                _ => None,
            },
            instrument,
            left: gain * pan.left,
            right: gain * pan.right,
            step_left: 0.0,
            step_right: 0.0,
            countdown: 0,
            last: [0.0; 2],
        };
        self.source.set_brightness(brightness);
        self.source.set_frequency(Hz(frequency), rate);
        self.place(at.offset, at.speed);
        // The sine is pure, the mallet tilts its partials, earcons are fixed: the other
        // waveforms get a brightness low-pass.
        if matches!(self.source, Source::Wave(_)) && instrument != Instrument::Sine {
            let cutoff = brightness_cutoff(frequency, brightness, instrument, rate);
            self.filter = Some(Biquad::new(
                BiquadKind::LowPass,
                cutoff,
                sonarithm_dsp::filter::BUTTERWORTH_Q,
                rate,
            ));
        }
    }

    /// Puts a voice that has not sounded yet `offset` device frames into its event at `speed`.
    fn place(&mut self, offset: u64, speed: f64) {
        self.pos = offset;
        self.clock = ScoreClock {
            pos: 0,
            frame: self.onset,
            speed,
        };
        #[expect(clippy::cast_precision_loss, reason = "frame counts below 2^53")]
        let len = device_frames(self.length as f64, speed).max(self.least);
        self.len = len;
        self.release_at = len.saturating_sub(u64::from(self.env.release_frames()));
        self.active = offset < len;
        // A buffer starts part-way through after a seek, and follows the transport speed.
        if let Source::Buffer { pos, step, .. } = &mut self.source {
            #[expect(clippy::cast_precision_loss, reason = "frame offsets below 2^53")]
            let offset = offset as f64;
            *pos = offset * speed;
            *step = speed;
        }
    }

    /// Follows a change of the transport's speed at the score `position` (F-287, 06 §5). From
    /// here on the voice is where the transport is: a glide goes along its curve and an
    /// audification reads its series at the new speed, and the sound ends at the score frame
    /// where one started at that speed would.
    ///
    /// What sounds goes on from where it is: phase, filter, envelope and level are not touched,
    /// so nothing steps. When less is left than the release takes, the release starts now and
    /// is as long as what is left, but never under `min_ramp`, the shortest ramp (SDR-22): such
    /// a voice may end that much late. A voice that is already in its release or fading out
    /// finishes as it is. One that has not sounded yet, because a seek or Play came just before
    /// the change, starts as if the change had come first.
    ///
    /// RT-safe: arithmetic, and a binary search in a glide's breakpoints.
    pub(crate) fn change_speed(
        &mut self,
        speed: f64,
        position: f64,
        track: &TrackPlan,
        min_ramp: u32,
    ) {
        if !self.active
            || self.fade.is_some()
            || !matches!(
                self.env.stage(),
                Stage::Attack | Stage::Decay | Stage::Sustain
            )
            // The same bits: the speed was not changed, or it was changed back.
            || self.clock.speed.to_bits() == speed.to_bits()
        {
            return;
        }
        if self.fresh {
            self.place(frames_into(self.onset, position, speed), speed);
            return;
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "the position is a non-negative frame count below 2^53"
        )]
        let frame = position.floor() as u64;
        self.clock = ScoreClock {
            pos: self.pos,
            frame,
            speed,
        };
        #[expect(clippy::cast_precision_loss, reason = "frame counts below 2^53")]
        let left = (self.end() as f64 - position).max(0.0);
        self.len = (self.pos + device_frames(left, speed)).max(self.least);
        self.fit_release(min_ramp);
        self.read_to_the_end();
        if let Some(glide) = &mut self.glide {
            // The control point ahead was set for the old speed. The next one starts now, from
            // the levels the voice has; the breakpoint is looked up again, because a slower
            // glide may not reach the one it was heading for yet.
            self.countdown = 0;
            glide.place(track, frame);
        }
    }

    /// Sets the start of the release for the voice's end. When less is left than the release
    /// takes, it starts now and is as long as what is left, but never under `min_ramp`: then
    /// the voice ends that much later (F-287).
    fn fit_release(&mut self, min_ramp: u32) {
        let release = u64::from(self.env.release_frames());
        if self.pos + release > self.len {
            let left = self
                .len
                .saturating_sub(self.pos)
                .max(u64::from(min_ramp).min(release));
            self.env
                .release_over(u32::try_from(left).unwrap_or(u32::MAX));
            self.len = self.pos + left;
            self.release_at = self.pos;
            self.shortened = true;
        } else {
            self.release_at = self.len - release;
        }
    }

    /// Sets how fast an audified series is read: at the transport's speed, or, where that would
    /// not bring its end and the voice's together, at the pace that does (F-287). The voice's
    /// ramps can outlast a short series or its last part, and running out of samples under a
    /// ramp would click; after another change what was read too slowly is made up for.
    fn read_to_the_end(&mut self) {
        if let Source::Buffer { pos, step, .. } = &mut self.source {
            #[expect(clippy::cast_precision_loss, reason = "frame counts below 2^53")]
            let (left, frames) = (
                (self.length as f64 - *pos).max(0.0),
                self.len.saturating_sub(self.pos).max(1) as f64,
            );
            let speed = self.clock.speed;
            // Rounding makes it a frame, and the start of the voice between two frames a little
            // more in the other direction.
            let apart = left - frames * speed;
            *step = if apart < -speed || apart > 2.0 * crate::graph::SPEED_RANGE.1 {
                left / frames
            } else {
                speed
            };
        }
    }

    /// Whether `old`, a voice of the same track in the plan before, plays the same event.
    ///
    /// - A note or an earcon starts at the same score frame, give or take the rounding of a
    ///   live window's place on the timeline. Its pitch may differ: a new window can move the
    ///   track's pitch scale.
    /// - A glide or an audification covers the window, so its start moves with it: the one
    ///   sounding on the track is the same one, if the two have some of the timeline in common.
    fn plays_the_event_of(&self, old: &Self) -> bool {
        let same_onset = self.onset.abs_diff(old.onset) <= 1;
        // A line with a gap is two glides, and the first may still ring in the second.
        let overlap = self.onset < old.end() && old.onset < self.end();
        match (self.kind, old.kind) {
            (EventKind::Tone(_), EventKind::Tone(_)) => {
                same_onset && self.instrument == old.instrument
            }
            (EventKind::Earcon { kind, .. }, EventKind::Earcon { kind: old, .. }) => {
                same_onset && kind == old
            }
            (EventKind::Glide(_), EventKind::Glide(_)) => {
                overlap && self.instrument == old.instrument
            }
            (EventKind::Audify { .. }, EventKind::Audify { .. }) => overlap,
            _ => false,
        }
    }

    /// Goes on with the sound of `old` instead of starting again, if `old` plays the same
    /// event: its phase, filter and envelope, and a glide's level. This voice was just
    /// started part-way into its event, and keeps its own pitch, length and breakpoints.
    /// Returns whether it did. `old` itself plays on, under the swap's crossfade, but is
    /// handed over only once.
    ///
    /// A release that has begun is finished as `old` finishes it when the event ends at the same
    /// place in both plans, also if a change of speed means that this voice would not be in its
    /// release yet (F-287). Only a glide or an audification whose release such a change had
    /// brought forward, and which goes on in the new window, rises again from the level it has.
    ///
    /// RT-safe: arithmetic only.
    fn carry_on(&mut self, old: &mut Self, min_ramp: u32) -> bool {
        let released = old.env.stage() == Stage::Release;
        let ending = self.pos >= self.release_at;
        let window = matches!(self.kind, EventKind::Glide(_) | EventKind::Audify { .. });
        let same_end = self.end().abs_diff(old.end()) <= 1;
        let rises = released && !ending && !same_end && window && old.shortened;
        if !self.active
            || !old.active
            || old.handed_over
            || old.is_fading()
            || !self.plays_the_event_of(old)
            // An envelope that has begun its release cannot go back to its sustain.
            || (released && !ending && !same_end && !rises)
            // The release starts this long before the end; a longer one would be cut off.
            || (self.env.release_frames() != old.env.release_frames() && !old.shortened)
        {
            return false;
        }
        old.handed_over = true;
        self.fresh = false;
        self.source.go_on_from(&old.source);
        self.read_on_from(old, released && !rises);
        if let (Some(filter), Some(old)) = (&mut self.filter, &old.filter) {
            filter.go_on_from(old);
        }
        self.last = old.last;
        // What `old` has played counts for the two ramps that a voice lasts at least.
        self.least = self.pos + old.least.saturating_sub(old.pos);
        if rises {
            self.env.trigger_from(&old.env);
        } else {
            self.env = old.env;
            if released {
                self.len = self.pos + old.len.saturating_sub(old.pos);
                self.release_at = self.pos;
                self.shortened = old.shortened;
                // A release does not follow the transport, so its place is `old`'s.
                self.clock = ScoreClock {
                    pos: self.pos,
                    frame: old.clock.at(old.pos),
                    speed: old.clock.speed,
                };
            } else {
                #[expect(clippy::cast_precision_loss, reason = "frame counts below 2^53")]
                let due = device_frames(self.length as f64, self.clock.speed);
                self.len = due.max(self.least);
                self.fit_release(min_ramp);
                self.read_to_the_end();
            }
        }
        if self.glide.is_some() {
            // The next control step moves them to the new breakpoints' levels.
            self.left = old.left;
            self.right = old.right;
        }
        true
    }

    /// Reads an audified series on from exactly where `old` is: this voice started at a whole
    /// frame, and `old` may have been read more slowly than the transport went. With a release
    /// that has begun (`released`) it takes over the pace too.
    fn read_on_from(&mut self, old: &Self, released: bool) {
        if let (
            Source::Buffer { pos, step, .. },
            Source::Buffer {
                pos: before,
                step: pace,
                ..
            },
        ) = (&mut self.source, &old.source)
        {
            #[expect(clippy::cast_precision_loss, reason = "frame counts below 2^53")]
            let exact = before + old.onset as f64 - self.onset as f64;
            *pos = exact.max(0.0);
            if released {
                *step = *pace;
            }
        }
    }

    /// Fades the voice out over `frames` (at least one), from whatever it is playing.
    pub(crate) fn fade_out(&mut self, frames: u32) {
        if self.active {
            let frames = frames.max(1);
            self.fade = Some(match self.fade {
                Some(fade) if fade.remaining <= frames => fade,
                _ => Fade {
                    remaining: frames,
                    total: frames,
                },
            });
        }
    }

    /// Adds `left.len()` frames into the bus buffers. The work is done in runs between
    /// the voice's own events (release point, end, glide control points), each run in
    /// tight loops over `scratch`: source, filter, envelope and fade, then mix. Every frame
    /// gets the same operations in the same order whatever the run boundaries, so the
    /// output does not depend on the block size.
    ///
    /// RT-safe: bounded by the buffer length; `scratch` is preallocated by the graph.
    pub(crate) fn render(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        track: &TrackPlan,
        rate: SampleRate,
        scratch: &mut [f32],
    ) {
        let frames = left.len().min(right.len());
        self.fresh = false;
        let mut done = 0;
        while done < frames && self.active {
            if self.glide.is_some() && self.countdown == 0 {
                self.control(track, rate);
            }
            // `>=`: a voice resumed past its release point releases at once.
            if self.pos >= self.release_at
                && matches!(
                    self.env.stage(),
                    Stage::Attack | Stage::Decay | Stage::Sustain
                )
            {
                self.env.release();
            }
            let mut run = (frames - done).min(scratch.len());
            if self.pos < self.release_at {
                run = run.min(usize::try_from(self.release_at - self.pos).unwrap_or(usize::MAX));
            }
            run = run.min(usize::try_from(self.len.saturating_sub(self.pos)).unwrap_or(usize::MAX));
            if self.glide.is_some() {
                run = run.min(self.countdown as usize);
            }
            let (Some(buffer), Some(l), Some(r)) = (
                scratch.get_mut(..run),
                left.get_mut(done..done + run),
                right.get_mut(done..done + run),
            ) else {
                break;
            };
            if run == 0 {
                self.active = false;
                break;
            }
            match (&mut self.source, &mut self.filter) {
                // One pass, so the oscillator's arithmetic overlaps the filter's (PB-03).
                (Source::Wave(osc), Some(filter)) => osc.fill_through(buffer, filter),
                (Source::Buffer { index, pos, step }, _) => {
                    let samples = track
                        .buffers
                        .get(*index as usize)
                        .map_or(&[][..], |b| &b[..]);
                    for sample in buffer.iter_mut() {
                        *sample = read_buffer(samples, *pos);
                        *pos += *step;
                    }
                }
                (source, filter) => {
                    source.fill(buffer);
                    if let Some(filter) = filter {
                        filter.process_buffer(buffer);
                    }
                }
            }
            if let Some(fade) = &mut self.fade {
                for sample in buffer.iter_mut() {
                    let mut level = self.env.next_level();
                    let x = f64::from(fade.remaining) / f64::from(fade.total);
                    let s = sine_turns(x / 4.0);
                    level *= to_f32(s * s);
                    fade.remaining = fade.remaining.saturating_sub(1);
                    *sample *= level;
                }
            } else {
                self.env.apply(buffer);
            }
            if self.glide.is_some() {
                for ((l, r), sample) in l.iter_mut().zip(r.iter_mut()).zip(buffer.iter()) {
                    self.left += self.step_left;
                    self.right += self.step_right;
                    *l += sample * self.left;
                    *r += sample * self.right;
                }
                self.countdown -= u32::try_from(run).unwrap_or(u32::MAX).min(self.countdown);
            } else {
                let (gain_left, gain_right) = (self.left, self.right);
                for ((l, r), sample) in l.iter_mut().zip(r.iter_mut()).zip(buffer.iter()) {
                    *l += sample * gain_left;
                    *r += sample * gain_right;
                }
            }
            // Once per run, not per sample: the gains are those of the run's last frame.
            if let Some(&sample) = buffer.last() {
                self.last = [sample * self.left, sample * self.right];
            }
            self.pos += run as u64;
            done += run;
            let faded = self.fade.is_some_and(|fade| fade.remaining == 0);
            if self.pos >= self.len || !self.env.is_active() || faded {
                self.active = false;
            }
        }
    }

    /// The glide control step: parameters at the next control point, reached linearly.
    fn control(&mut self, track: &TrackPlan, rate: SampleRate) {
        self.countdown = CONTROL_PERIOD;
        let Some(glide) = &mut self.glide else { return };
        // The score frame of the next control point.
        let frame = self.clock.at(self.pos + u64::from(CONTROL_PERIOD));
        let Some(point) = glide.at(track, frame) else {
            return;
        };
        let frequency = Cents(point.cents).to_hz();
        self.source.set_frequency(frequency, rate);
        let gain = to_f32(Db(point.gain_db).to_gain()) * track.gain;
        let pan = PanGains::constant_power(Pan(point.pan));
        let period = f32::from(u16::try_from(CONTROL_PERIOD).unwrap_or(u16::MAX));
        self.step_left = (gain * pan.left - self.left) / period;
        self.step_right = (gain * pan.right - self.right) / period;
        let brightness = point.brightness;
        self.source.set_brightness(brightness);
        if let Some(filter) = &mut self.filter {
            let cutoff = brightness_cutoff(frequency.0, brightness, self.instrument, rate);
            filter.set(cutoff, sonarithm_dsp::filter::BUTTERWORTH_Q, rate);
        }
    }
}

/// What a voice plays, resolved from its event.
struct Sound {
    instrument: Instrument,
    ramp: u32,
    gain: f32,
    pan: PanGains,
    frequency: f64,
    brightness: f64,
    source: Source,
}

impl Sound {
    fn of(event: &PlannedEvent, track: &TrackPlan, rate: SampleRate, seed: u64) -> Self {
        match event.kind {
            EventKind::Tone(tone) => Self {
                instrument: tone.instrument,
                ramp: tone.ramp,
                gain: tone.gain,
                pan: tone.pan,
                frequency: tone.frequency.0,
                brightness: f64::from(tone.brightness),
                source: if tone.instrument == Instrument::Click {
                    Source::click(seed, rate)
                } else {
                    Source::new(tone.instrument)
                },
            },
            EventKind::Glide(glide) => {
                let point = track
                    .breakpoints
                    .get(glide.first as usize)
                    .copied()
                    .unwrap_or_else(|| silent_point(event.start));
                Self {
                    instrument: glide.instrument,
                    ramp: glide.ramp,
                    gain: to_f32(Db(point.gain_db).to_gain()),
                    pan: PanGains::constant_power(Pan(point.pan)),
                    frequency: Cents(point.cents).to_hz().0,
                    brightness: point.brightness,
                    source: if glide.instrument == Instrument::Click {
                        Source::click(seed, rate)
                    } else {
                        Source::new(glide.instrument)
                    },
                }
            }
            EventKind::Earcon { kind, gain } => Self {
                instrument: Instrument::Sine,
                ramp: ramp_frames(MIN_RAMP, rate),
                gain,
                pan: PanGains::constant_power(Pan::CENTRE),
                frequency: 0.0,
                brightness: 1.0,
                source: Source::Earcon(Earcon::new(kind, rate, seed)),
            },
            // SDR-22's minimum ramps at both ends; centred, so nothing is in pan (A11Y-14).
            EventKind::Audify { buffer, gain } => Self {
                instrument: Instrument::Sine,
                ramp: ramp_frames(MIN_RAMP, rate),
                gain,
                pan: PanGains::constant_power(Pan::CENTRE),
                frequency: 0.0,
                brightness: 1.0,
                source: Source::Buffer {
                    index: buffer,
                    pos: 0.0,
                    step: 1.0,
                },
            },
        }
    }
}

/// The envelope for an event. A resumed voice fades in over the minimum ramp instead of
/// its full onset.
fn envelope(
    kind: EventKind,
    instrument: Instrument,
    ramp: u32,
    rate: SampleRate,
    resumed: bool,
) -> AdsrParams {
    let params = match (kind, instrument) {
        (EventKind::Earcon { kind, .. }, _) => crate::earcon::envelope(kind),
        (EventKind::Tone(_), Instrument::Mallet) => AdsrParams {
            decay: MALLET_DECAY,
            sustain: MALLET_SUSTAIN,
            ..ramped(ramp, rate)
        },
        (EventKind::Tone(_), Instrument::SoftPad) => {
            ramped(ramp.saturating_mul(PAD_RAMP_FACTOR), rate)
        }
        _ => ramped(ramp, rate),
    };
    if resumed {
        AdsrParams {
            attack: MIN_RAMP,
            ..params
        }
    } else {
        params
    }
}

fn ramped(ramp: u32, rate: SampleRate) -> AdsrParams {
    let ramp = sonarithm_core::Frames(u64::from(ramp)).to_seconds(rate);
    AdsrParams {
        attack: ramp,
        decay: MIN_RAMP,
        sustain: 1.0,
        release: ramp,
    }
}

/// The buffer at a fractional position, linearly interpolated; 0 outside it.
fn read_buffer(samples: &[f32], pos: f64) -> f32 {
    if pos.is_nan() || pos < 0.0 {
        return 0.0;
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "checked non-negative; positions below 2^53"
    )]
    let index = pos.floor() as usize;
    let Some(&a) = samples.get(index) else {
        return 0.0;
    };
    let b = samples.get(index + 1).copied().unwrap_or(0.0);
    #[expect(clippy::cast_precision_loss, reason = "positions below 2^53")]
    let frac = to_f32(pos - index as f64);
    a + (b - a) * frac
}

fn silent_point(frame: u64) -> PlannedBreakpoint {
    PlannedBreakpoint {
        frame,
        cents: 0.0,
        gain_db: f64::NEG_INFINITY,
        pan: 0.0,
        brightness: 0.5,
    }
}

/// A fixed set of voices for one track.
#[derive(Debug)]
pub(crate) struct VoicePool {
    voices: Vec<Voice>,
}

impl VoicePool {
    /// A pool of `size` idle voices. Allocates: call off the audio thread.
    pub(crate) fn new(size: usize) -> Self {
        Self {
            voices: vec![Voice::default(); size.max(1)],
        }
    }

    /// A free voice; if none is free, the oldest voice already fading out (a seek or
    /// pause fade, #443), else the oldest. Returns the voice and whether it was stolen; the
    /// caller fades a stolen voice's last output (`Graph`'s de-click). RT-safe: bounded by
    /// the pool size.
    pub(crate) fn allocate(&mut self) -> (&mut Voice, bool) {
        let free = self.voices.iter().position(|voice| !voice.is_active());
        let (index, stolen) = if let Some(index) = free {
            (index, false)
        } else {
            let oldest = self
                .voices
                .iter()
                .enumerate()
                .min_by_key(|(_, voice)| (!voice.is_fading(), voice.age()))
                .map_or(0, |(index, _)| index);
            (oldest, true)
        };
        // The pool is never empty (`new` keeps at least one voice).
        let len = self.voices.len();
        let voice = &mut self.voices[index.min(len - 1)];
        (voice, stolen)
    }

    /// Lets `voice`, just started for a new plan, carry on the sound of the voice in this
    /// pool that plays the same event, if there is one (F-263). RT-safe: bounded by the
    /// pool size.
    pub(crate) fn hand_over(&mut self, voice: &mut Voice, min_ramp: u32) {
        for old in &mut self.voices {
            if voice.carry_on(old, min_ramp) {
                break;
            }
        }
    }

    /// Copies the voices of `other`, a pool of the same size and purpose in the graph
    /// before. RT-safe: voices are `Copy`.
    pub(crate) fn copy_from(&mut self, other: &Self) {
        for (voice, old) in self.voices.iter_mut().zip(&other.voices) {
            *voice = *old;
        }
    }

    pub(crate) fn iter_mut(&mut self) -> impl Iterator<Item = &mut Voice> {
        self.voices.iter_mut()
    }

    pub(crate) fn active(&self) -> usize {
        self.voices.iter().filter(|voice| voice.is_active()).count()
    }
}

#[cfg(test)]
mod tests {
    use sonarithm_core::TrackId;

    use super::*;
    use crate::plan::{Bus, Tone};

    fn tone_track() -> (TrackPlan, PlannedEvent) {
        let tone = Tone {
            frequency: Hz(440.0),
            gain: 1.0,
            pan: PanGains::constant_power(Pan::CENTRE),
            brightness: 0.5,
            instrument: Instrument::Sine,
            ramp: 240,
            position: Pan::CENTRE,
            external: false,
        };
        let event = PlannedEvent {
            start: 0,
            length: 4_800,
            source: 0,
            kind: EventKind::Tone(tone),
        };
        let track = TrackPlan {
            id: TrackId::new("t"),
            bus: Bus::Data,
            gain: 1.0,
            instrument: Instrument::Sine,
            polyphony: 1,
            voices: 2,
            longest: 4_800,
            noise_seed: 0,
            events: vec![event],
            breakpoints: Vec::new(),
            buffers: Vec::new(),
            external: None,
        };
        (track, event)
    }

    /// coding-standards §11.2: a full pool steals its oldest voice, a deterministic rule.
    #[test]
    fn a_full_pool_steals_the_oldest_voice() {
        let (track, event) = tone_track();
        let mut pool = VoicePool::new(2);
        for age in [5, 3] {
            let (voice, stolen) = pool.allocate();
            assert!(!stolen);
            voice.start(
                &event,
                &track,
                SampleRate::HZ_48000,
                Start {
                    offset: 0,
                    speed: 1.0,
                    age,
                    noise_seed: 0,
                },
            );
        }
        let (voice, stolen) = pool.allocate();
        assert!(stolen);
        assert_eq!(voice.age(), 3);
        assert_eq!(pool.active(), 2);
    }

    /// PB-03 (#185): the mallet's chunked fill gives exactly the samples of its per-sample
    /// path, for any buffer size, and a mallet outside the fast path's range still plays
    /// sample by sample.
    #[test]
    fn the_mallet_fill_matches_its_per_sample_path_bit_for_bit() {
        for hz in [400.0, 1_400.0, 9_000.0, 30_000.0] {
            for brightness in [0.0, 0.5, 1.0] {
                let mallet = || {
                    let mut source = Source::new(Instrument::Mallet);
                    source.set_brightness(brightness);
                    source.set_frequency(Hz(hz), SampleRate::HZ_48000);
                    source
                };
                let mut by_sample = mallet();
                let expected: Vec<u32> = (0..3_000)
                    .map(|_| by_sample.next_sample().to_bits())
                    .collect();
                let mut by_fill = mallet();
                let mut actual = vec![0.0_f32; 3_000];
                for chunk in actual.chunks_mut(83) {
                    by_fill.fill(chunk);
                }
                let actual: Vec<u32> = actual.iter().map(|s| s.to_bits()).collect();
                assert_eq!(actual, expected, "{hz} Hz, brightness {brightness}");
            }
        }
    }

    #[test]
    fn a_tone_ends_silent_at_its_length() {
        let (track, event) = tone_track();
        let mut voice = Voice::default();
        voice.start(
            &event,
            &track,
            SampleRate::HZ_48000,
            Start {
                offset: 0,
                speed: 1.0,
                age: 0,
                noise_seed: 0,
            },
        );
        let (mut left, mut right) = (vec![0.0; 5_000], vec![0.0; 5_000]);
        voice.render(
            &mut left,
            &mut right,
            &track,
            SampleRate::HZ_48000,
            &mut vec![0.0; 256],
        );
        assert!(!voice.is_active());
        assert!(
            left[4_799].abs() < 1e-6,
            "released to silence by the last frame"
        );
        assert!(left[4_800..].iter().all(|s| *s == 0.0));
    }

    /// Renders one 0.1 s tone of `instrument` at 440 Hz and returns its left channel.
    fn render_tone(instrument: Instrument, brightness: f32) -> Vec<f32> {
        let (mut track, mut event) = tone_track();
        if let EventKind::Tone(tone) = &mut event.kind {
            tone.instrument = instrument;
            tone.brightness = brightness;
        }
        track.instrument = instrument;
        track.events = vec![event];
        let mut voice = Voice::default();
        voice.start(
            &event,
            &track,
            SampleRate::HZ_48000,
            Start {
                offset: 0,
                speed: 1.0,
                age: 0,
                noise_seed: 0,
            },
        );
        let (mut left, mut right) = (vec![0.0; 5_000], vec![0.0; 5_000]);
        voice.render(
            &mut left,
            &mut right,
            &track,
            SampleRate::HZ_48000,
            &mut vec![0.0; 256],
        );
        left
    }

    /// SDR-22 (MUST): every preset's tone ramps in and out over at least the minimum ramp,
    /// and the soft pad's ramps are longer than the note's (C04-T03 proposal).
    #[test]
    fn sdr_22_every_preset_ramps_in_and_out() {
        let ramp = 240;
        let rate = SampleRate::HZ_48000;
        let (_, event) = tone_track();
        for instrument in Instrument::ALL {
            let params = envelope(event.kind, instrument, ramp, rate, false);
            assert!(params.attack.0 >= MIN_RAMP.0, "{instrument:?} attack");
            assert!(params.release.0 >= MIN_RAMP.0, "{instrument:?} release");
        }
        let pad = envelope(event.kind, Instrument::SoftPad, ramp, rate, false);
        let plain = envelope(event.kind, Instrument::Sine, ramp, rate, false);
        assert!(pad.attack.0 > plain.attack.0 && pad.release.0 > plain.release.0);
    }

    /// SDR-29: the BLV square keeps its comfort low-pass at 8 kHz; the clarinet-like and
    /// soft-pad presets are darker still (sound-design §11; C04-T03 proposals).
    #[test]
    fn sdr_29_blv_square_and_new_presets_keep_their_low_pass_caps() {
        let rate = SampleRate::HZ_48000;
        let square = brightness_cutoff(4_000.0, 1.0, Instrument::Square, rate);
        assert!(square.0 <= SQUARE_COMFORT_CUTOFF);
        let clarinet = brightness_cutoff(4_000.0, 1.0, Instrument::ClarinetLike, rate);
        assert!(clarinet.0 <= CLARINET_CUTOFF.2);
        let pad = brightness_cutoff(4_000.0, 1.0, Instrument::SoftPad, rate);
        assert!(pad.0 <= PAD_CUTOFF.2);
        for brightness in [0.0, 0.5, 1.0] {
            let at = |instrument| brightness_cutoff(220.0, brightness, instrument, rate).0;
            assert!(at(Instrument::SoftPad) < at(Instrument::ClarinetLike));
            assert!(at(Instrument::ClarinetLike) < at(Instrument::Square));
        }
    }

    /// C04-T03: each new preset sounds, with its own waveform and filter (not the mallet's
    /// fallback), and ends silent.
    #[test]
    fn the_new_presets_sound_and_differ_from_the_mallet() {
        let mallet = render_tone(Instrument::Mallet, 0.5);
        for instrument in [Instrument::ClarinetLike, Instrument::SoftPad] {
            let samples = render_tone(instrument, 0.5);
            assert!(
                samples.iter().any(|s| s.abs() > 0.05),
                "{instrument:?} is silent"
            );
            assert!(samples.iter().all(|s| s.is_finite()));
            assert_ne!(samples, mallet, "{instrument:?} fell back to the mallet");
            assert!(samples[4_800..].iter().all(|s| *s == 0.0));
        }
        assert_ne!(
            render_tone(Instrument::ClarinetLike, 0.5),
            render_tone(Instrument::Square, 0.5)
        );
    }
}
