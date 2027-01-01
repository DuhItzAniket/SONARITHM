// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The render graph: voice pools per track, four buses, the master stage, a
//! sample-accurate scheduler and the transport (06 §3, §5).
//!
//! [`Graph::process`] is the one render path for real-time playback and offline export
//! (P4). It is real-time safe: no allocation, locks, I/O or panics, and every loop is
//! bounded by the block size, the voice pools, the track count or a fixed cap.
//!
//! **Score time and device time.** The transport maps score frames (the plan's frames) to
//! device frames: one device frame advances the score by `speed` frames. Speed changes only
//! the mapping, never the pitch (06 §5). The score position is computed from an anchor,
//! never accumulated, so it does not drift. The voices that are sounding follow a change of
//! speed too (F-287): once a block, before anything is rendered, so of several changes only
//! the last counts, and one that is taken back changes no voice. External notes need nothing:
//! they are released on the transport's score position. External glides look their place on the
//! curve up again.
//!
//! **Sample-accurate dispatch.** Each block is split at every event onset inside it, and
//! each event starts at its exact sample. The output is therefore the same for any block
//! size.
//!
//! **External instruments (C04-T04).** A track with an
//! [`ExternalTrack`](crate::plan::ExternalTrack) gets the
//! instrument's [`InstrumentVoices`] in [`Graph::new`], with a table of its slots. Its notes
//! start in the lowest free slot at their onset and are released at their end, both
//! sample-accurately and both on the transport's score position (like dispatch), so a note
//! that ends where the next starts frees its slot first at any speed. The external voices
//! render in pieces split at every onset and every release, so each note on and off reaches
//! them at the same device frame for any block size. An instrument whose output does not depend on how its render calls are cut
//! then sounds the same for any block size. rustysynth qualifies: it renders lazily in
//! 64-frame blocks counted from its creation (or last reset), so an event between two
//! calls takes effect at the same internal block boundary however the calls are cut.
//! A note with every slot busy is skipped and counted in [`GraphStats::skipped`]; the
//! compiler already limits a track to the instrument's polyphony, so this is a safety net.
//! A seek, a loop wrap, Pause, Stop and "stop all audio" release the voices
//! ([`InstrumentVoices::note_off`]), so their tails ring out as the instrument's envelopes
//! shape them and nothing clicks (SDR-22); the graph never calls
//! [`InstrumentVoices::reset`]. Notes that began before a new position are not resumed,
//! unlike built-in voices. A plan swap starts with fresh external voices.
//!
//! **External glides (C04-T11).** A glide is one held note. Every 32 device frames from its
//! onset, the control period of the built-in voices, the graph moves it ([`InstrumentVoices::set_frequency`] and
//! [`set_level`](InstrumentVoices::set_level)) to where the curve is one period later, as the
//! built-in voices do, read at the transport's position, so it follows a change of speed. The
//! pieces are split at those frames too, so any block size still gives the same output. A
//! glide that began before a new position does go on part-way through, with the instrument's
//! own onset: a line chart is often one glide, and would otherwise stay silent after Pause and
//! Play.
//!
//! **Plan swaps (06 §4, F-263).** The graph that replaces another goes on with the sounds
//! both plans hold ([`Graph::adopt`]), so a live window does not restart them.

use sonarithm_core::engine::InstrumentVoices;
use sonarithm_core::{Cents, Db, Frames, Hz, Pan, SampleRate, Seconds};
use sonarithm_dsp::env::{MIN_RAMP, note_ramp, ramp_frames};
use sonarithm_dsp::smooth::SMOOTHING_TIME;
use sonarithm_dsp::{LinearSmoother, PanGains, TruePeakLimiter};

use crate::earcon::{EarconSound, splitmix};
use crate::meter::{MeterLevels, MeterWindow};
use crate::plan::{
    Bus, EventKind, GlideRef, Instrument, PlannedEvent, RenderPlan, Tone, TrackPlan,
};
use crate::voice::{CONTROL_PERIOD, GlideState, Start, VoicePool, frames_into};

#[cfg(test)]
mod speed_tests;
#[cfg(test)]
mod tests;

/// Seek and loop crossfade: sounding voices fade out within 10 ms (06 §5).
pub const SEEK_FADE: Seconds = Seconds(0.010);
/// Pause, stop and "stop all audio" fade out over 20 ms (sound-design §5 proposal).
pub const PAUSE_FADE: Seconds = Seconds(0.020);
/// The slowest and fastest playback speeds.
pub const SPEED_RANGE: (f64, f64) = (0.25, 4.0);
/// Events examined per track when looking for notes still sounding at a seek target; the
/// same bound caps a track's polyphony (#443).
const MAX_RESUME_SCAN: usize = crate::plan::MAX_TRACK_POLYPHONY;
/// Live cues that may sound at once (06 §3: "Live cue voices", routed to the data bus).
/// A fifth fades the oldest out over its ramp instead of cutting it (F-211).
pub const CUE_SOUNDING: usize = 4;
/// Preallocated cue voices: room for the cues fading out beside the ones sounding, so a new
/// cue starts at once without stealing (B03-T09, F-211).
pub const CUE_SLOTS: usize = 2 * CUE_SOUNDING;
/// Voices for live earcons, on the earcon bus (keyboard §11; B03-T06).
const EARCON_VOICES: usize = 4;

/// A transport or mixer command from the control thread (06 §4). Fixed size and `Copy`, so
/// it travels through a wait-free ring.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum Command {
    /// Start or resume playback at the current position.
    Play,
    /// Pause at the current position, fading out sounding voices.
    Pause,
    /// Pause and return to the start.
    Stop,
    /// Move the playhead to a score frame, crossfading.
    Seek(Frames),
    /// Change the playback speed, limited to [`SPEED_RANGE`]; pitch is unchanged, except for
    /// audified data, which is read faster or slower. Voices that sound follow it (F-287).
    SetSpeed(f64),
    /// Loop a score range, or stop looping with `None`.
    SetLoop(Option<LoopRange>),
    /// Set a bus or the master level, smoothed.
    SetGain(GainTarget, Db),
    /// Play a one-shot cue now (the point cue of sound-design §3.2).
    Cue(Cue),
    /// Play an earcon now, on the earcon bus: the interactive earcons (invalid action,
    /// mode and level changes, a missing value) and any other of the catalogue.
    Earcon(EarconSound),
    /// Fade out everything, including cues, and pause ("stop all audio", A11Y-15).
    StopAll,
}

/// A loop range in score frames, `start < end`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoopRange {
    /// The first frame of the loop.
    pub start: Frames,
    /// The frame at which playback wraps to `start`.
    pub end: Frames,
}

/// What a [`Command::SetGain`] changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GainTarget {
    /// One bus.
    Bus(Bus),
    /// The master: the sonification volume, independent of the system volume (A11Y-15).
    Master,
    /// The speech ducker before the master (06 §3): [`DUCK_LEVEL`] while speech plays over
    /// sonification, 0 dB otherwise (A11Y-20).
    Duck,
}

/// How far the ducker lowers sonification while self-voicing speaks over it: about 20 dB
/// below speech (A11Y-20, sound-design §6.2; 08 §4).
pub const DUCK_LEVEL: Db = Db(-20.0);

/// A one-shot cue.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cue {
    /// Pitch.
    pub frequency: Hz,
    /// Level relative to the data bus.
    pub gain: Db,
    /// Stereo position.
    pub pan: Pan,
    /// Timbre.
    pub instrument: Instrument,
    /// Length including ramps (sound-design §3.2 proposes 120 ms).
    pub duration: Seconds,
}

/// The default level of each bus relative to the data bus (sound-design §6.2, proposals):
/// data 0 dB, context −10 dB, earcons −6 dB, monitoring −12 dB.
#[must_use]
pub fn default_bus_level(bus: Bus) -> Db {
    Db(match bus {
        Bus::Data => 0.0,
        Bus::Context => -10.0,
        Bus::Earcon => -6.0,
        Bus::Monitor => -12.0,
    })
}

/// Counters and levels published after each block.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct GraphStats {
    /// The score frame of the next frame to play.
    pub position: Frames,
    /// Whether the transport is playing.
    pub playing: bool,
    /// The playback speed.
    pub speed: f64,
    /// Events started since the graph was built.
    pub dispatched: u64,
    /// Voices stolen because a pool was full.
    pub stolen: u64,
    /// Cues faded out early because [`CUE_SOUNDING`] were already sounding (B03-T09).
    pub cue_fades: u64,
    /// Notes and glides of external instruments not started because every slot of their
    /// track was busy (C04-T04). The compiler's polyphony check keeps this at zero for
    /// compiled Scores.
    pub skipped: u64,
    /// Voices sounding at the end of the block, external notes held included.
    pub active_voices: u32,
    /// Peak absolute sample of the last block, left and right.
    pub peak: [f32; 2],
    /// The master's level over the last complete meter window, for the UI's meters
    /// (B01-T04): unlike [`peak`](Self::peak), it misses no block between two reads.
    pub meter: MeterLevels,
    /// Frames rendered since the graph was built.
    pub rendered: u64,
}

/// The start-up ramp of the master: it starts 20 dB down (06 §10; NFR-10).
pub const STARTUP_LEVEL: Db = Db(-20.0);
/// The start-up ramp's length: 500 ms (06 §10).
pub const STARTUP_TIME: Seconds = Seconds(0.5);

/// Graph settings fixed at construction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct GraphConfig {
    /// The largest block, in frames, processed at once; larger blocks are split.
    pub max_block: usize,
    /// Whether the master starts at [`STARTUP_LEVEL`] and rises to its level over
    /// [`STARTUP_TIME`], so a stream never opens at full scale (06 §10, NFR-10).
    pub startup_ramp: bool,
    /// The one bus whose part of the master the graph outputs instead of the master, for
    /// stem export (C04-T07, 06 §7). The master is still mixed and limited as usual, and
    /// the stem takes the same bus gain, master gain, duck and limiter gain per frame
    /// ([`TruePeakLimiter::process_tapped`]), so the stems of every bus sum to the master's
    /// output. `None` (the default) outputs the master.
    pub stem: Option<Bus>,
}

impl GraphConfig {
    /// Playback through a device: blocks of at most `max_block` frames (at least 1), with
    /// the start-up ramp.
    #[must_use]
    pub fn new(max_block: usize) -> Self {
        Self {
            max_block: max_block.max(1),
            startup_ramp: true,
            stem: None,
        }
    }

    /// The same settings, outputting `bus`'s part of the master (see [`GraphConfig::stem`]).
    #[must_use]
    pub fn with_stem(mut self, bus: Bus) -> Self {
        self.stem = Some(bus);
        self
    }

    /// An offline render: as [`GraphConfig::new`] but without the start-up ramp, so a file
    /// starts exactly as the Score does.
    #[must_use]
    pub fn offline(max_block: usize) -> Self {
        Self {
            startup_ramp: false,
            ..Self::new(max_block)
        }
    }
}

/// A rise in level by a constant factor per frame, from [`STARTUP_LEVEL`] to unity over
/// [`STARTUP_TIME`]: linear in dB. Multiplication only, so it is deterministic.
#[derive(Clone, Copy, Debug)]
struct StartupRamp {
    gain: f32,
    factor: f32,
    remaining: u64,
}

impl StartupRamp {
    fn new(rate: SampleRate) -> Self {
        let frames = STARTUP_TIME.to_frames(rate).map_or(1, |f| f.0.max(1));
        #[expect(clippy::cast_possible_truncation, reason = "gains are f32")]
        let (gain, factor) = (
            STARTUP_LEVEL.to_gain() as f32,
            Db(-STARTUP_LEVEL.0 / frames as f64).to_gain() as f32,
        );
        Self {
            gain,
            factor,
            remaining: frames,
        }
    }

    #[inline]
    fn next_gain(&mut self) -> f32 {
        if self.remaining == 0 {
            return 1.0;
        }
        self.remaining -= 1;
        self.gain = if self.remaining == 0 {
            1.0
        } else {
            (self.gain * self.factor).min(1.0)
        };
        self.gain
    }
}

struct TrackState {
    /// Index of the next event to dispatch.
    next: usize,
    pool: VoicePool,
    /// The fading output of voices stolen from `pool` (#443).
    residual: Residual,
    /// The track's external instrument, if it has one (C04-T04).
    external: Option<ExternalVoices>,
}

/// A track's external voices and their slot table (C04-T04). Built off the audio thread;
/// on it, only the table's entries change.
struct ExternalVoices {
    voices: Box<dyn InstrumentVoices>,
    /// What each slot plays, or `None` for a free slot. Its length is the instrument's
    /// polyphony.
    slots: Box<[Option<Held>]>,
}

/// An external note or glide that sounds.
#[derive(Clone, Copy, Debug)]
struct Held {
    /// The score frame at which it is released.
    end: u64,
    /// A glide's place on its curve (C04-T11), `None` for a note.
    glide: Option<Moving>,
}

/// An external glide between two updates.
#[derive(Clone, Copy, Debug)]
struct Moving {
    curve: GlideState,
    /// Device frames until the next update.
    countdown: usize,
}

/// The transport at the first frame of a render piece: enough to compute the score
/// position of each later frame exactly as [`Graph::position`] will.
#[derive(Clone, Copy)]
struct Clock {
    anchor: f64,
    since: u64,
    speed: f64,
    playing: bool,
}

impl Clock {
    /// The score position `frames` device frames after the piece's first frame.
    fn at(self, frames: usize) -> f64 {
        let since = if self.playing {
            self.since + frames as u64
        } else {
            self.since
        };
        #[expect(clippy::cast_precision_loss, reason = "frame counts below 2^53")]
        let since = since as f64;
        self.anchor + since * self.speed
    }

    /// Device frames from `position` until score frame `end` (at least 1), as
    /// [`Graph::frames_to_boundary`] counts them; `usize::MAX` when stopped.
    fn frames_until(self, end: u64, position: f64) -> usize {
        if !self.playing {
            return usize::MAX;
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss,
            reason = "a non-negative, finite frame distance, saturating"
        )]
        let frames = ((end as f64 - position) / self.speed).ceil().max(1.0) as usize;
        frames
    }
}

/// The score frame at or before a score `position`.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a position is a non-negative frame count below 2^53"
)]
fn frame_at(position: f64) -> u64 {
    position.floor() as u64
}

impl ExternalVoices {
    /// Starts `held` in the lowest free slot. `false`, and nothing starts, when every slot is
    /// busy.
    fn start(&mut self, held: Held, frequency: Hz, gain: f32, pan: Pan) -> bool {
        let Some((slot, entry)) = self
            .slots
            .iter_mut()
            .enumerate()
            .find(|(_, entry)| entry.is_none())
        else {
            return false;
        };
        *entry = Some(held);
        self.voices.note_on(slot, frequency.0, gain, to_f32(pan.0));
        true
    }

    /// Starts a note that ends at score frame `end`, as [`ExternalVoices::start`] does.
    fn note_on(&mut self, tone: &Tone, track_gain: f32, end: u64) -> bool {
        let held = Held { end, glide: None };
        self.start(held, tone.frequency, tone.gain * track_gain, tone.position)
    }

    /// Starts `glide` of `track`, which ends at score frame `end`, where its curve is at the
    /// score `position` (C04-T11), as [`ExternalVoices::start`] does.
    fn glide_on(&mut self, glide: GlideRef, track: &TrackPlan, end: u64, position: f64) -> bool {
        let mut curve = GlideState::new(glide);
        let frame = frame_at(position);
        curve.place(track, frame);
        let Some(point) = curve.at(track, frame) else {
            return false;
        };
        let moving = Moving {
            curve,
            countdown: 0,
        };
        let held = Held {
            end,
            glide: Some(moving),
        };
        self.start(
            held,
            Cents(point.cents).to_hz(),
            to_f32(Db(point.gain_db).to_gain()) * track.gain,
            Pan(point.pan),
        )
    }

    /// Moves every glide whose update is due to where its curve is one [`CONTROL_PERIOD`]
    /// after the frame `done` of the piece that starts at `clock`.
    fn move_glides(&mut self, track: &TrackPlan, clock: Clock, done: usize) {
        for (slot, entry) in self.slots.iter_mut().enumerate() {
            let Some(Held {
                glide: Some(moving),
                ..
            }) = entry
            else {
                continue;
            };
            if moving.countdown > 0 {
                continue;
            }
            moving.countdown = CONTROL_PERIOD as usize;
            let frame = frame_at(clock.at(done + CONTROL_PERIOD as usize));
            if let Some(point) = moving.curve.at(track, frame) {
                self.voices
                    .set_frequency(slot, Cents(point.cents).to_hz().0);
                self.voices.set_level(
                    slot,
                    to_f32(Db(point.gain_db).to_gain()) * track.gain,
                    to_f32(point.pan),
                );
            }
        }
    }

    /// Lets every glide of `track` go on from the score `position` after a change of speed
    /// (F-287): the point it was heading for was set for the old speed, and a slower glide may
    /// not reach it yet.
    fn follow_speed(&mut self, track: &TrackPlan, position: f64) {
        let held = self.slots.iter_mut().flatten();
        for moving in held.filter_map(|held| held.glide.as_mut()) {
            moving.countdown = 0;
            moving.curve.place(track, frame_at(position));
        }
    }

    /// Releases every note whose end is at or before the score `position`.
    fn release_due(&mut self, position: f64) {
        for (slot, entry) in self.slots.iter_mut().enumerate() {
            #[expect(clippy::cast_precision_loss, reason = "frame counts below 2^53")]
            if entry.is_some_and(|held| held.end as f64 <= position) {
                *entry = None;
                self.voices.note_off(slot);
            }
        }
    }

    /// Releases every note now (Pause): their release tails still sound.
    fn release_all(&mut self) {
        for (slot, entry) in self.slots.iter_mut().enumerate() {
            if entry.take().is_some() {
                self.voices.note_off(slot);
            }
        }
    }

    /// Notes held.
    fn held(&self) -> usize {
        self.slots.iter().filter(|entry| entry.is_some()).count()
    }

    /// Adds the voices' output for the frames of `left` and `right`, whose first frame is
    /// at `clock`, releasing each note at the first frame whose position reaches its end and
    /// moving each glide of `track` when its update is due. Bounded: each piece is at least
    /// one frame.
    fn render(&mut self, left: &mut [f32], right: &mut [f32], track: &TrackPlan, clock: Clock) {
        let frames = left.len().min(right.len());
        let mut done = 0;
        while done < frames {
            let position = clock.at(done);
            self.release_due(position);
            self.move_glides(track, clock, done);
            let next = self
                .slots
                .iter()
                .flatten()
                .map(|held| {
                    let until = clock.frames_until(held.end, position);
                    held.glide
                        .map_or(until, |moving| until.min(moving.countdown))
                })
                .min()
                .unwrap_or(usize::MAX);
            let stop = done.saturating_add(next).min(frames);
            if let (Some(l), Some(r)) = (left.get_mut(done..stop), right.get_mut(done..stop)) {
                self.voices.render(l, r);
            }
            let moving = self.slots.iter_mut().flatten();
            for moving in moving.filter_map(|held| held.glide.as_mut()) {
                moving.countdown = moving.countdown.saturating_sub(stop - done);
            }
            done = stop;
        }
    }
}

/// What is left of stolen voices' output, fading linearly to zero over [`MIN_RAMP`]
/// (#443). Replacing a sounding voice would drop its output to zero in one frame, a click;
/// adding its last output back and fading it keeps the track's output continuous. Two
/// levels and two counters: no allocation, and rendering is bounded by the fade length.
#[derive(Clone, Copy, Debug, Default)]
struct Residual {
    level: [f32; 2],
    remaining: u32,
    total: u32,
}

impl Residual {
    /// Adds a stolen voice's last output and restarts the fade over `frames`.
    fn add(&mut self, last: [f32; 2], frames: u32) {
        let now = self.current();
        self.level = [now[0] + last[0], now[1] + last[1]];
        self.total = frames.max(1);
        self.remaining = self.total;
    }

    /// The level the next frame adds.
    fn current(&self) -> [f32; 2] {
        if self.remaining == 0 {
            return [0.0; 2];
        }
        #[expect(
            clippy::cast_precision_loss,
            reason = "fade lengths are a few hundred frames"
        )]
        let k = self.remaining as f32 / self.total as f32;
        [self.level[0] * k, self.level[1] * k]
    }

    /// Adds the fading residual to `left` and `right`. RT-safe: at most `remaining` frames.
    fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            if self.remaining == 0 {
                break;
            }
            let [dl, dr] = self.current();
            *l += dl;
            *r += dr;
            self.remaining -= 1;
        }
    }
}

type Stereo = [Vec<f32>; 2];

/// The render graph for one plan.
pub struct Graph {
    plan: RenderPlan,
    rate: SampleRate,
    max_block: usize,
    tracks: Vec<TrackState>,
    cue_track: TrackPlan,
    cues: VoicePool,
    earcon_track: TrackPlan,
    earcons: VoicePool,
    buses: [Stereo; 4],
    master: Stereo,
    /// Per-voice work buffer, `max_block` long.
    scratch: Vec<f32>,
    /// The fade length of a stolen voice's residual, [`MIN_RAMP`] in frames (#443).
    declick: u32,
    bus_gains: [LinearSmoother; 4],
    master_gain: LinearSmoother,
    duck_gain: LinearSmoother,
    startup: Option<StartupRamp>,
    /// The bus whose part of the master is output instead of the master (stem export).
    stem: Option<Bus>,
    /// That bus's part of the master, `max_block` long; empty without a stem.
    tap: Stereo,
    limiter: TruePeakLimiter,
    meter: MeterWindow,
    playing: bool,
    /// The plan ran out while it played, and nobody has paused or stopped it since: the next
    /// plan goes on (F-269).
    ran_out: bool,
    /// Score frame at the anchor.
    anchor: f64,
    /// Device frames since the anchor.
    since_anchor: u64,
    speed: f64,
    /// The speed changed, and voices that sound have yet to follow (F-287).
    speed_changed: bool,
    looping: Option<LoopRange>,
    /// Where the last seek went, when that is past the end of the plan: the next plan may be
    /// long enough (F-269).
    beyond: Option<u64>,
    age: u64,
    stats: GraphStats,
}

impl Graph {
    /// A stopped graph at the start of `plan`. Allocates every voice and buffer: call it
    /// off the audio thread.
    #[must_use]
    pub fn new(plan: RenderPlan, config: GraphConfig) -> Self {
        let rate = plan.sample_rate;
        let max_block = config.max_block;
        let stereo = || [vec![0.0; max_block], vec![0.0; max_block]];
        let tracks = plan
            .tracks
            .iter()
            .map(|track| TrackState {
                next: 0,
                pool: VoicePool::new(track.voices),
                residual: Residual::default(),
                external: track.external.as_ref().map(|external| ExternalVoices {
                    voices: external.instrument.voices(rate.get()),
                    slots: vec![None; external.instrument.polyphony()].into_boxed_slice(),
                }),
            })
            .collect();
        let level = |bus: Bus| {
            LinearSmoother::new(
                to_f32(default_bus_level(bus).to_gain()),
                SMOOTHING_TIME,
                rate,
            )
        };
        Self {
            cue_track: TrackPlan {
                id: sonarithm_core::TrackId::new("cue"),
                bus: Bus::Data,
                gain: 1.0,
                instrument: Instrument::default(),
                polyphony: CUE_SOUNDING,
                voices: CUE_SLOTS,
                longest: 0,
                noise_seed: 0,
                events: Vec::new(),
                breakpoints: Vec::new(),
                buffers: Vec::new(),
                external: None,
            },
            cues: VoicePool::new(CUE_SLOTS),
            earcon_track: TrackPlan {
                id: sonarithm_core::TrackId::new("earcon"),
                bus: Bus::Earcon,
                gain: 1.0,
                instrument: Instrument::default(),
                polyphony: EARCON_VOICES,
                voices: EARCON_VOICES,
                longest: 0,
                noise_seed: 0,
                events: Vec::new(),
                breakpoints: Vec::new(),
                buffers: Vec::new(),
                external: None,
            },
            earcons: VoicePool::new(EARCON_VOICES),
            buses: [stereo(), stereo(), stereo(), stereo()],
            master: stereo(),
            scratch: vec![0.0; max_block],
            declick: ramp_frames(MIN_RAMP, rate),
            bus_gains: Bus::ALL.map(level),
            master_gain: LinearSmoother::new(1.0, SMOOTHING_TIME, rate),
            duck_gain: LinearSmoother::new(1.0, SMOOTHING_TIME, rate),
            startup: config.startup_ramp.then(|| StartupRamp::new(rate)),
            stem: config.stem,
            tap: if config.stem.is_some() {
                stereo()
            } else {
                [Vec::new(), Vec::new()]
            },
            limiter: TruePeakLimiter::new(rate),
            meter: MeterWindow::new(rate),
            plan,
            rate,
            max_block,
            tracks,
            playing: false,
            anchor: 0.0,
            since_anchor: 0,
            speed: 1.0,
            speed_changed: false,
            looping: None,
            ran_out: false,
            beyond: None,
            age: 0,
            stats: GraphStats {
                speed: 1.0,
                ..GraphStats::default()
            },
        }
    }

    /// Sets a level at once, without the glide of [`Command::SetGain`]: the level a new graph
    /// starts at, so its first frame already has the volume that is set (A11Y-15, F-310).
    ///
    /// Only before the graph makes sound. While it plays, the jump would click (HS-01): send
    /// [`Command::SetGain`] then. A level that is not finite is ignored, as there.
    pub fn set_initial_level(&mut self, target: GainTarget, level: Db) {
        let gain = to_f32(level.to_gain());
        let rate = self.rate;
        if gain.is_finite()
            && let Some(smoother) = self.gain_mut(target)
        {
            *smoother = LinearSmoother::new(gain, SMOOTHING_TIME, rate);
        }
    }

    fn gain_mut(&mut self, target: GainTarget) -> Option<&mut LinearSmoother> {
        match target {
            GainTarget::Bus(bus) => self.bus_gains.get_mut(bus.index()),
            GainTarget::Master => Some(&mut self.master_gain),
            GainTarget::Duck => Some(&mut self.duck_gain),
        }
    }

    /// The plan being played.
    #[must_use]
    pub fn plan(&self) -> &RenderPlan {
        &self.plan
    }

    /// The delay the master limiter adds, in frames: an event at score frame `f` is heard
    /// at output frame `f + latency`.
    #[must_use]
    pub fn latency(&self) -> usize {
        self.limiter.latency()
    }

    /// Frames processed with the master limiter engaged, since construction. Sustained
    /// limiting breaks loudness constancy (SDR-23), so the lint warns about it.
    #[must_use]
    pub fn limited_frames(&self) -> u64 {
        self.limiter.engaged_frames()
    }

    /// The largest block processed in one piece, in frames.
    #[must_use]
    pub fn max_block(&self) -> usize {
        self.max_block
    }

    /// Counters and levels after the last block.
    #[must_use]
    pub fn stats(&self) -> GraphStats {
        self.stats
    }

    /// Whether the graph may still make sound: it is playing, or a voice or an external
    /// instrument's tail may still ring. RT-safe.
    pub(crate) fn sounding(&self) -> bool {
        self.playing
            || self.cues.active() + self.earcons.active() > 0
            || self
                .tracks
                .iter()
                .any(|track| track.external.is_some() || track.pool.active() > 0)
    }

    /// The score position in frames (fractional when the speed is not 1).
    fn position(&self) -> f64 {
        #[expect(clippy::cast_precision_loss, reason = "frame counts below 2^53")]
        let since = self.since_anchor as f64;
        self.anchor + since * self.speed
    }

    fn reanchor(&mut self, score_frame: f64) {
        self.anchor = score_frame;
        self.since_anchor = 0;
    }

    /// Takes over the transport and mixer state of `previous`, the graph this one replaces
    /// in a plan swap: position, speed, loop, play state, levels and what is left of the
    /// start-up ramp, which belongs to an opening stream (NFR-10, F-263). Live cues and
    /// earcons go on. If `previous` was playing, so do the events sounding at the position
    /// that it was playing too, from the same phase and envelope; the others start
    /// part-way through with a fade-in. A seek past the end of `previous` goes where it was
    /// meant to, as far as this plan has it. One that ran out while it played goes on.
    /// `previous` itself plays on unchanged, to be faded
    /// out by the caller.
    ///
    /// Only for the next window of a live stream, which is one sound that goes on: a plan that
    /// ran out would start again by itself after an ordinary edit (A11Y-15). For those, load
    /// the new Score instead.
    ///
    /// RT-safe: no allocation, and bounded by both plans' tracks and voice pools.
    pub fn adopt(&mut self, previous: &mut Self) {
        #[expect(clippy::cast_precision_loss, reason = "frame counts below 2^53")]
        let wanted = previous.beyond.map(|frame| frame as f64);
        let position = wanted
            .unwrap_or_else(|| previous.position())
            .min(self.length());
        self.beyond = previous.beyond.filter(|frame| *frame > self.plan.length.0);
        self.speed = previous.speed;
        self.looping = previous.looping;
        self.bus_gains = previous.bus_gains;
        self.master_gain = previous.master_gain;
        self.duck_gain = previous.duck_gain;
        self.startup = previous.startup;
        self.age = previous.age;
        self.cues.copy_from(&previous.cues);
        self.earcons.copy_from(&previous.earcons);
        self.reanchor(position);
        self.playing = previous.playing || previous.ran_out;
        if self.playing {
            self.resume(Some(previous));
        }
    }

    /// Applies a command at the next frame. RT-safe.
    pub fn apply(&mut self, command: Command) {
        match command {
            Command::Play => {
                if !self.playing {
                    self.playing = true;
                    self.ran_out = false;
                    self.resume(None);
                }
            }
            Command::Pause => self.halt(),
            Command::Stop => {
                self.halt();
                self.beyond = None;
                self.reanchor(0.0);
            }
            Command::StopAll => {
                self.halt();
                let frames = ramp_frames(PAUSE_FADE, self.rate);
                self.cues
                    .iter_mut()
                    .chain(self.earcons.iter_mut())
                    .for_each(|voice| voice.fade_out(frames));
            }
            Command::Seek(frame) => self.seek(frame.0),
            Command::SetSpeed(speed) => {
                let limited = speed.clamp(SPEED_RANGE.0, SPEED_RANGE.1);
                // The speed that is already set changes nothing, not even the rounding of the
                // position.
                if speed.is_finite() && limited.to_bits() != self.speed.to_bits() {
                    let position = self.position();
                    self.speed = limited;
                    self.reanchor(position);
                    self.speed_changed = true;
                }
            }
            Command::SetLoop(range) => {
                self.looping = range.filter(|r| r.start < r.end);
            }
            Command::SetGain(target, level) => {
                if let Some(smoother) = self.gain_mut(target) {
                    smoother.set_target(to_f32(level.to_gain()));
                }
            }
            Command::Cue(cue) => self.cue(&cue),
            Command::Earcon(sound) => self.earcon(sound),
        }
    }

    /// Lets the voices of the tracks that sound at another speed than the transport's go on at
    /// that speed, from the position they are at (F-287). Live cues and earcons have no place
    /// in the score and run on. While the transport stands still, so does this: what still
    /// sounds is fading out or ringing on past the end, and finishes as it is.
    ///
    /// RT-safe: once per block at most, and bounded by the voice pools.
    fn voices_follow_speed(&mut self) {
        if !core::mem::take(&mut self.speed_changed) || !self.playing {
            return;
        }
        let position = self.position();
        for (state, track) in self.tracks.iter_mut().zip(&self.plan.tracks) {
            for voice in state.pool.iter_mut() {
                voice.change_speed(self.speed, position, track, self.declick);
            }
            if let Some(external) = &mut state.external {
                external.follow_speed(track, position);
            }
        }
    }

    fn halt(&mut self) {
        let frames = ramp_frames(PAUSE_FADE, self.rate);
        self.fade_all(frames);
        for external in self.tracks.iter_mut().filter_map(|t| t.external.as_mut()) {
            external.release_all();
        }
        self.playing = false;
        self.ran_out = false;
    }

    /// Releases every external note (C04-T04) on a seek or loop wrap, so release tails
    /// ring out as the instrument's envelopes shape them instead of stopping at once, which
    /// would click (SDR-22). A note that began before the target is not resumed; a glide is, by
    /// [`Graph::resume`].
    fn release_external(&mut self) {
        for external in self.tracks.iter_mut().filter_map(|t| t.external.as_mut()) {
            external.release_all();
        }
    }

    fn fade_all(&mut self, frames: u32) {
        for track in &mut self.tracks {
            track
                .pool
                .iter_mut()
                .for_each(|voice| voice.fade_out(frames));
        }
    }

    fn seek(&mut self, frame: u64) {
        self.beyond = (frame > self.plan.length.0).then_some(frame);
        let frame = frame.min(self.plan.length.0);
        self.fade_all(ramp_frames(SEEK_FADE, self.rate));
        self.release_external();
        #[expect(clippy::cast_precision_loss, reason = "frame counts below 2^53")]
        self.reanchor(frame as f64);
        if self.playing {
            self.resume(None);
        }
    }

    /// Positions every track's cursor at the playhead and restarts the events still
    /// sounding there, part-way through, with a short fade-in. In a plan swap, those that
    /// `previous` is playing go on from its voices instead.
    fn resume(&mut self, mut previous: Option<&mut Self>) {
        let position = self.position();
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "the position is a non-negative frame count below 2^53"
        )]
        let target = position.ceil() as u64;
        let speed = self.speed;
        for (state, track) in self.tracks.iter_mut().zip(&self.plan.tracks) {
            state.next = track.events.partition_point(|event| event.start < target);
            let earliest = target.saturating_sub(track.longest);
            let candidates = track.events.get(..state.next).unwrap_or_default();
            let mut before = previous.as_deref_mut().and_then(|graph| {
                let index = graph.plan.tracks.iter().position(|t| t.id == track.id)?;
                graph.tracks.get_mut(index).map(|state| &mut state.pool)
            });
            for (index, event) in candidates.iter().enumerate().rev().take(MAX_RESUME_SCAN) {
                if event.start < earliest {
                    break;
                }
                // External notes are not resumed part-way (C04-T04); glides are (C04-T11).
                let external = match (&mut state.external, event.kind) {
                    (Some(_), EventKind::Tone(tone)) => tone.external,
                    (Some(external), EventKind::Glide(glide)) if glide.external => {
                        if event.end() > target {
                            if external.glide_on(glide, track, event.end(), position) {
                                self.stats.dispatched += 1;
                            } else {
                                self.stats.skipped += 1;
                            }
                        }
                        true
                    }
                    _ => false,
                };
                if event.end() > target && !external {
                    let offset = frames_into(event.start, position, speed);
                    let (voice, stolen) = state.pool.allocate();
                    if stolen {
                        state.residual.add(voice.last_output(), self.declick);
                    }
                    voice.start(
                        event,
                        track,
                        self.rate,
                        Start {
                            offset,
                            speed,
                            age: self.age,
                            noise_seed: track.noise_seed ^ splitmix(index as u64),
                        },
                    );
                    if let Some(before) = &mut before {
                        before.hand_over(voice, self.declick);
                    }
                    self.age += 1;
                    self.stats.dispatched += 1;
                    self.stats.stolen += u64::from(stolen);
                }
            }
        }
    }

    fn cue(&mut self, cue: &Cue) {
        let ramp = ramp_frames(note_ramp(cue.duration), self.rate);
        let length = cue
            .duration
            .to_frames(self.rate)
            .map_or(0, |f| f.0)
            .max(2 * u64::from(ramp));
        let event = PlannedEvent {
            start: 0,
            length,
            source: 0,
            kind: EventKind::Tone(Tone {
                frequency: cue.frequency,
                gain: to_f32(cue.gain.to_gain()),
                pan: PanGains::constant_power(cue.pan),
                brightness: 0.5,
                instrument: cue.instrument,
                ramp,
                position: cue.pan,
                external: false,
            }),
        };
        // At most CUE_SOUNDING cues sound: the oldest one still sounding fades out over the
        // ramp, so the newest position is always heard and nothing clicks (F-211). Bounded
        // by the pool size.
        let sounding = self
            .cues
            .iter_mut()
            .filter(|voice| voice.is_active() && !voice.is_fading())
            .count();
        if sounding >= CUE_SOUNDING
            && let Some(oldest) = self
                .cues
                .iter_mut()
                .filter(|voice| voice.is_active() && !voice.is_fading())
                .min_by_key(|voice| voice.age())
        {
            oldest.fade_out(ramp);
            self.stats.cue_fades += 1;
        }
        // A free slot, or, with every slot busy (cues faster than one ramp), the oldest:
        // one already fading.
        let (voice, stolen) = self.cues.allocate();
        self.stats.stolen += u64::from(stolen);
        voice.start(
            &event,
            &self.cue_track,
            self.rate,
            Start {
                offset: 0,
                speed: 1.0,
                age: self.age,
                noise_seed: 0,
            },
        );
        self.age += 1;
    }

    /// Starts a live earcon on the earcon bus. RT-safe: the voice comes from a fixed pool.
    fn earcon(&mut self, sound: EarconSound) {
        let length = sound
            .duration()
            .to_frames(self.rate)
            .map_or(1, |f| f.0.max(1));
        let event = PlannedEvent {
            start: 0,
            length,
            source: 0,
            kind: EventKind::Earcon {
                kind: sound,
                gain: 1.0,
            },
        };
        let (voice, _) = self.earcons.allocate();
        voice.start(
            &event,
            &self.earcon_track,
            self.rate,
            Start {
                offset: 0,
                speed: 1.0,
                age: self.age,
                noise_seed: self.age,
            },
        );
        self.age += 1;
    }

    /// Renders the next `out.len() / 2` frames into interleaved stereo `out`. Every event
    /// whose start falls in the block starts at its exact sample.
    ///
    /// # Real-time safety
    ///
    /// RT-safe: no allocation, locks, I/O or panics. Blocks longer than the configured
    /// maximum are processed in pieces.
    pub fn process(&mut self, out: &mut [f32]) {
        let (frames, rest) = out.as_chunks_mut::<2>();
        rest.fill(0.0);
        self.voices_follow_speed();
        let mut peak = [0.0_f32; 2];
        for chunk in frames.chunks_mut(self.max_block) {
            self.process_block(chunk, &mut peak);
        }
        let held: usize = self
            .tracks
            .iter()
            .filter_map(|t| t.external.as_ref())
            .map(ExternalVoices::held)
            .sum();
        let active: usize = self.tracks.iter().map(|t| t.pool.active()).sum::<usize>()
            + held
            + self.cues.active()
            + self.earcons.active();
        self.stats.peak = peak;
        self.stats.meter = self.meter.push(
            u64::try_from(frames.len()).unwrap_or(u64::MAX),
            peak,
            self.limiter.engaged_frames(),
        );
        self.stats.active_voices = u32::try_from(active).unwrap_or(u32::MAX);
        self.stats.playing = self.playing;
        self.stats.speed = self.speed;
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "the position is a non-negative frame count below 2^53"
        )]
        let position = self.position().floor() as u64;
        self.stats.position = Frames(position);
    }

    fn process_block(&mut self, out: &mut [[f32; 2]], peak: &mut [f32; 2]) {
        let frames = out.len();
        for [left, right] in &mut self.buses {
            left.iter_mut().take(frames).for_each(|s| *s = 0.0);
            right.iter_mut().take(frames).for_each(|s| *s = 0.0);
        }
        let mut seg = 0;
        while seg < frames {
            if self.playing {
                self.wrap_loop();
                self.dispatch();
            }
            let end = seg
                .saturating_add(self.frames_to_boundary())
                .min(frames)
                .max(seg + 1);
            self.render_voices(seg, end);
            if self.playing {
                self.since_anchor += (end - seg) as u64;
                if self.looping.is_none() && self.position() >= self.length() {
                    self.playing = false;
                    self.ran_out = true;
                }
            }
            seg = end;
        }
        self.mix(out, peak);
        self.stats.rendered += frames as u64;
    }

    #[expect(clippy::cast_precision_loss, reason = "frame counts below 2^53")]
    fn length(&self) -> f64 {
        self.plan.length.0 as f64
    }

    fn wrap_loop(&mut self) {
        if let Some(range) = self.looping {
            #[expect(clippy::cast_precision_loss, reason = "frame counts below 2^53")]
            if self.position() >= range.end.0 as f64 {
                self.seek(range.start.0);
            }
        }
    }

    /// Starts every event due at the current position. Bounded: each event is started once.
    fn dispatch(&mut self) {
        let position = self.position();
        for (state, track) in self.tracks.iter_mut().zip(&self.plan.tracks) {
            while let Some(event) = track.events.get(state.next) {
                #[expect(clippy::cast_precision_loss, reason = "frame counts below 2^53")]
                if event.start as f64 > position {
                    break;
                }
                let external = state.external.as_mut().filter(|_| event.kind.is_external());
                if let Some(external) = external {
                    // C04-T04: notes due to end here free their slots first.
                    external.release_due(position);
                    let started = match event.kind {
                        EventKind::Tone(tone) => external.note_on(&tone, track.gain, event.end()),
                        EventKind::Glide(glide) => {
                            external.glide_on(glide, track, event.end(), position)
                        }
                        _ => false,
                    };
                    if started {
                        self.stats.dispatched += 1;
                    } else {
                        self.stats.skipped += 1;
                    }
                    state.next += 1;
                    continue;
                }
                let (voice, stolen) = state.pool.allocate();
                if stolen {
                    state.residual.add(voice.last_output(), self.declick);
                }
                voice.start(
                    event,
                    track,
                    self.rate,
                    Start {
                        offset: 0,
                        speed: self.speed,
                        age: self.age,
                        noise_seed: track.noise_seed ^ splitmix(state.next as u64),
                    },
                );
                self.age += 1;
                self.stats.dispatched += 1;
                self.stats.stolen += u64::from(stolen);
                state.next += 1;
            }
        }
    }

    /// Device frames until the next event onset or loop end (at least 1), when playing.
    fn frames_to_boundary(&self) -> usize {
        if !self.playing {
            return usize::MAX;
        }
        let position = self.position();
        let until = |frame: f64| -> usize {
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a non-negative, finite frame distance, saturating"
            )]
            let frames = ((frame - position) / self.speed).ceil().max(1.0) as usize;
            frames
        };
        let mut nearest = usize::MAX;
        for (state, track) in self.tracks.iter().zip(&self.plan.tracks) {
            if let Some(event) = track.events.get(state.next) {
                #[expect(clippy::cast_precision_loss, reason = "frame counts below 2^53")]
                let start = event.start as f64;
                nearest = nearest.min(until(start));
            }
        }
        if let Some(range) = self.looping {
            #[expect(clippy::cast_precision_loss, reason = "frame counts below 2^53")]
            let end = range.end.0 as f64;
            nearest = nearest.min(until(end));
        }
        nearest
    }

    fn render_voices(&mut self, from: usize, to: usize) {
        let clock = Clock {
            anchor: self.anchor,
            since: self.since_anchor,
            speed: self.speed,
            playing: self.playing,
        };
        for (state, track) in self.tracks.iter_mut().zip(&self.plan.tracks) {
            let Some([left, right]) = self.buses.get_mut(track.bus.index()) else {
                continue;
            };
            let (Some(left), Some(right)) = (left.get_mut(from..to), right.get_mut(from..to))
            else {
                continue;
            };
            for voice in state.pool.iter_mut().filter(|voice| voice.is_active()) {
                voice.render(left, right, track, self.rate, &mut self.scratch);
            }
            state.residual.render(left, right);
            // External voices add into the same bus, before its gain, so stems take them too.
            if let Some(external) = &mut state.external {
                external.render(left, right, track, clock);
            }
        }
        // Live cues play on the data bus (06 §3), live earcons on the earcon bus.
        let [[left, right], _, [earcon_left, earcon_right], _] = &mut self.buses;
        if let (Some(left), Some(right)) = (left.get_mut(from..to), right.get_mut(from..to)) {
            for voice in self.cues.iter_mut().filter(|voice| voice.is_active()) {
                voice.render(left, right, &self.cue_track, self.rate, &mut self.scratch);
            }
        }
        if let (Some(left), Some(right)) = (
            earcon_left.get_mut(from..to),
            earcon_right.get_mut(from..to),
        ) {
            for voice in self.earcons.iter_mut().filter(|voice| voice.is_active()) {
                voice.render(
                    left,
                    right,
                    &self.earcon_track,
                    self.rate,
                    &mut self.scratch,
                );
            }
        }
    }

    fn mix(&mut self, out: &mut [[f32; 2]], peak: &mut [f32; 2]) {
        let [master_left, master_right] = &mut self.master;
        let [tap_left, tap_right] = &mut self.tap;
        for (left, right) in master_left.iter_mut().zip(master_right.iter_mut()) {
            *left = 0.0;
            *right = 0.0;
        }
        for ((bus_id, [left, right]), gain) in Bus::ALL
            .into_iter()
            .zip(self.buses.iter())
            .zip(&mut self.bus_gains)
        {
            let bus = left.iter().zip(right.iter()).take(out.len());
            if self.stem == Some(bus_id) {
                // Stem export (C04-T07): this bus's part of the master, scaled by the same
                // smoothed gain as the master's sum.
                let tap = tap_left.iter_mut().zip(tap_right.iter_mut());
                for (((ml, mr), (tl, tr)), (l, r)) in master_left
                    .iter_mut()
                    .zip(master_right.iter_mut())
                    .zip(tap)
                    .zip(bus)
                {
                    let g = gain.next_value();
                    *ml += l * g;
                    *mr += r * g;
                    *tl = l * g;
                    *tr = r * g;
                }
            } else {
                for ((ml, mr), (l, r)) in
                    master_left.iter_mut().zip(master_right.iter_mut()).zip(bus)
                {
                    let g = gain.next_value();
                    *ml += l * g;
                    *mr += r * g;
                }
            }
        }
        let frames = out.len();
        let (Some(left), Some(right)) = (
            master_left.get_mut(..frames),
            master_right.get_mut(..frames),
        ) else {
            return;
        };
        let stem = match (
            self.stem.is_some(),
            tap_left.get_mut(..frames),
            tap_right.get_mut(..frames),
        ) {
            (true, Some(tl), Some(tr)) => Some((tl, tr)),
            _ => None,
        };
        if let Some((tap_left, tap_right)) = stem {
            for (((l, r), tl), tr) in left
                .iter_mut()
                .zip(right.iter_mut())
                .zip(tap_left.iter_mut())
                .zip(tap_right.iter_mut())
            {
                let mut g = self.master_gain.next_value() * self.duck_gain.next_value();
                if let Some(ramp) = &mut self.startup {
                    g *= ramp.next_gain();
                }
                *l *= g;
                *r *= g;
                *tl *= g;
                *tr *= g;
            }
            // The master's limiter gain, applied to the stem too.
            self.limiter
                .process_tapped(left, right, tap_left, tap_right);
            for (frame, (l, r)) in out.iter_mut().zip(tap_left.iter().zip(tap_right.iter())) {
                *frame = [*l, *r];
                peak[0] = peak[0].max(l.abs());
                peak[1] = peak[1].max(r.abs());
            }
        } else {
            for (l, r) in left.iter_mut().zip(right.iter_mut()) {
                let mut g = self.master_gain.next_value() * self.duck_gain.next_value();
                if let Some(ramp) = &mut self.startup {
                    g *= ramp.next_gain();
                }
                *l *= g;
                *r *= g;
            }
            // Hearing safety: a true-peak limiter at −1 dBTP on the master (06 §10).
            self.limiter.process(left, right);
            for (frame, (l, r)) in out.iter_mut().zip(left.iter().zip(right.iter())) {
                *frame = [*l, *r];
                peak[0] = peak[0].max(l.abs());
                peak[1] = peak[1].max(r.abs());
            }
        }
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "gains are f32 (coding-standards §10)"
)]
fn to_f32(x: f64) -> f32 {
    x as f32
}
