// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! What sounds together (C05-T08): the experimental rules SDR-26, too many series at once,
//! SDR-28, tones closer than about one critical band, and SDR-39, long sessions. All are
//! `INFER`: they extend results on earcons and on pairs of pure tones to data, or rest on no
//! measured threshold, and no study with listeners has tested them there (F-015, F-016;
//! H-04, H-11, H-12).
//!
//! They read the data tracks of the Score only. The reference tone meets the data tone near
//! an extreme on purpose (sound-design §7.2), so context tracks do not count.

use sonarithm_core::engine::{CompileContext, CompileError};
use sonarithm_core::ids::TrackId;
use sonarithm_core::math;
use sonarithm_core::score::{Score, ScoreEvent, ScoreTrack, TrackRole};
use sonarithm_core::units::Cents;

/// SDR-26 (INFER): "at most 3-4 simultaneous streams", so more than 4 are linted.
pub const MAX_STREAMS: usize = 4;

/// SDR-28 (INFER): simultaneous tones are kept more than about 1 ERB apart.
pub const MIN_SPACING_ERB: f64 = 1.0;

/// SDR-39 (INFER): a Score longer than 45 minutes counts as a long session. The project's own
/// proposal (sound-design §11), not a measured limit: no study gives one (F-016).
pub const SESSION_S: f64 = 45.0 * 60.0;

/// The brightness above which a tone counts as bright (SDR-39, INFER): the value SONOTRACE's
/// comfort report uses for the monitoring bed (`SNR-ENG-241`). Medium brightness is 0.5.
pub const BRIGHT: f64 = 0.5;

/// Shorter times count as none: rounding, not sound.
const EPSILON_S: f64 = 1e-9;

/// The most data tracks that play at once, and from when.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crowd {
    /// How many.
    pub tracks: usize,
    /// When there are first this many, in seconds.
    pub from: f64,
}

fn data_tracks(score: &Score) -> impl Iterator<Item = &ScoreTrack> {
    score.tracks.iter().filter(|t| t.role == TrackRole::Data)
}

/// When an event that plays data starts and ends, in seconds.
fn span(event: &ScoreEvent) -> Option<(f64, f64)> {
    let start = event.start().0;
    match event {
        ScoreEvent::Note(note) => Some((start, start + note.dur.0)),
        ScoreEvent::Glide(glide) => Some((start, glide.t1.0)),
        ScoreEvent::Audify(audify) => Some((start, start + audify.duration().0)),
        _ => None,
    }
}

/// The largest number of data tracks playing at the same time. A track plays from its first
/// onset to its last end: a listener follows a series through its gaps.
#[must_use]
pub fn crowd(score: &Score) -> Crowd {
    // Each track's start (+1) and end (-1); at the same time an end comes first, so tracks
    // that play one after the other never count together.
    let mut changes: Vec<(f64, i8)> = Vec::new();
    for track in data_tracks(score) {
        let span = track
            .events
            .iter()
            .filter_map(span)
            .filter(|(start, end)| end - start > EPSILON_S)
            .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)));
        if let Some((start, end)) = span {
            changes.push((start, 1));
            changes.push((end, -1));
        }
    }
    changes.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut most = Crowd {
        tracks: 0,
        from: 0.0,
    };
    let mut now = 0_usize;
    for (t, change) in changes {
        if change > 0 {
            now += 1;
            if now > most.tracks {
                most = Crowd {
                    tracks: now,
                    from: t,
                };
            }
        } else {
            now = now.saturating_sub(1);
        }
    }
    most
}

/// The ERB-number of `pitch`: 21.4 · log10(1 + 0.00437 · f) (Glasberg & Moore 1990).
#[must_use]
pub fn erb_number(pitch: Cents) -> f64 {
    21.4 * math::log10(1.0 + 0.004_37 * pitch.to_hz().0)
}

/// A stretch of a tone: from `start` to `end` seconds, its ERB-number going in a straight
/// line from `from` to `to`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Stretch {
    start: f64,
    end: f64,
    from: f64,
    to: f64,
}

impl Stretch {
    fn at(&self, t: f64) -> f64 {
        self.from + (self.to - self.from) * (t - self.start) / (self.end - self.start)
    }
}

/// The tones of one track in onset order, with the latest end so far beside each, so the
/// stretches that can still sound at a time are found by bisection.
struct Tones {
    stretches: Vec<Stretch>,
    latest_end: Vec<f64>,
}

impl Tones {
    /// A note is one level stretch; a glide has one between each pair of breakpoints and
    /// holds its last pitch to its end.
    fn of(track: &ScoreTrack) -> Self {
        let mut stretches = Vec::new();
        let mut add = |start: f64, end: f64, from: f64, to: f64| {
            if end - start > EPSILON_S && from.is_finite() && to.is_finite() {
                stretches.push(Stretch {
                    start,
                    end,
                    from,
                    to,
                });
            }
        };
        for event in &track.events {
            match event {
                ScoreEvent::Note(note) => {
                    let erb = erb_number(note.pitch);
                    add(note.t.0, note.t.0 + note.dur.0, erb, erb);
                }
                ScoreEvent::Glide(glide) => {
                    for pair in glide.curve.windows(2) {
                        add(
                            pair[0].t.0,
                            pair[1].t.0,
                            erb_number(pair[0].pitch),
                            erb_number(pair[1].pitch),
                        );
                    }
                    if let Some(last) = glide.curve.last() {
                        let erb = erb_number(last.pitch);
                        add(last.t.0, glide.t1.0, erb, erb);
                    }
                }
                _ => {}
            }
        }
        stretches.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.end.total_cmp(&b.end)));
        let mut latest = f64::NEG_INFINITY;
        let latest_end = stretches
            .iter()
            .map(|s| {
                latest = latest.max(s.end);
                latest
            })
            .collect();
        Self {
            stretches,
            latest_end,
        }
    }

    /// The stretches that sound at some time in `[start, end]`.
    fn during(&self, start: f64, end: f64) -> impl Iterator<Item = &Stretch> {
        let first = self.latest_end.partition_point(|&latest| latest <= start);
        self.stretches
            .iter()
            .skip(first)
            .take_while(move |s| s.start < end)
            .filter(move |s| s.end > start)
    }
}

/// Two data tracks whose tones come within [`MIN_SPACING_ERB`] of each other.
#[derive(Clone, Debug, PartialEq)]
pub struct Clash {
    /// The earlier track of the two in the Score.
    pub first: TrackId,
    /// The later one.
    pub second: TrackId,
    /// The share of the time both sound in which they are that close, in (0, 1].
    pub share: f64,
    /// When they first are, in seconds.
    pub from: f64,
}

/// The times at which a tone of `a` and one of `b` are too close, in the order of `a`'s
/// tones, and for how long both sound.
fn close_spans(a: &Tones, b: &Tones) -> (Vec<(f64, f64)>, f64) {
    let mut both = 0.0;
    let mut close = Vec::new();
    for one in &a.stretches {
        for other in b.during(one.start, one.end) {
            let start = one.start.max(other.start);
            let end = one.end.min(other.end);
            both += end - start;
            let gap = |t: f64| one.at(t) - other.at(t);
            close.extend(within(start, end, gap(start), gap(end)));
        }
    }
    (close, both)
}

/// Every pair of data tracks that comes too close (SDR-28), in Score order.
///
/// Between two breakpoints of a glide the distance is taken as a straight line in ERB, which
/// is a little off where one breakpoint is far from the next in pitch.
///
/// # Errors
///
/// When the compile is cancelled.
pub fn clashes(score: &Score, cx: &CompileContext) -> Result<Vec<Clash>, CompileError> {
    let tones: Vec<(&TrackId, Tones)> = data_tracks(score)
        .map(|track| (&track.id, Tones::of(track)))
        .collect();
    let mut found = Vec::new();
    for (j, (second, b)) in tones.iter().enumerate() {
        for (first, a) in &tones[..j] {
            cx.check_cancelled()?;
            let (spans, both) = close_spans(a, b);
            let close: f64 = spans.iter().map(|(start, end)| end - start).sum();
            let from = spans.iter().map(|&(start, _)| start).reduce(f64::min);
            if let Some(from) = from
                && close > EPSILON_S
            {
                found.push(Clash {
                    first: (*first).clone(),
                    second: (*second).clone(),
                    share: close / both,
                    from,
                });
            }
        }
    }
    Ok(found)
}

/// Two figures about a long Score (SDR-39, INFER), read from the Score and not measured in
/// the sound: they stand in for roughness and sharpness, whose published models (Fastl &
/// Zwicker 2007) need the audio.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Session {
    /// How long the Score plays, in seconds.
    pub seconds: f64,
    /// The share of that time in which the tones of two data tracks are within
    /// [`MIN_SPACING_ERB`] of each other.
    pub close: f64,
    /// The share in which a data tone is brighter than [`BRIGHT`].
    pub bright: f64,
}

/// The figures of `score` when it plays longer than [`SESSION_S`], else `None`.
///
/// # Errors
///
/// When the compile is cancelled.
pub fn session(score: &Score, cx: &CompileContext) -> Result<Option<Session>, CompileError> {
    let seconds = score.header.duration.0;
    if seconds <= SESSION_S {
        return Ok(None);
    }
    let tones: Vec<Tones> = data_tracks(score).map(Tones::of).collect();
    let mut close = Vec::new();
    for (j, b) in tones.iter().enumerate() {
        for a in &tones[..j] {
            cx.check_cancelled()?;
            close.extend(close_spans(a, b).0);
        }
    }
    let bright = data_tracks(score)
        .flat_map(|track| &track.events)
        .flat_map(bright_spans)
        .collect();
    Ok(Some(Session {
        seconds,
        close: covered(close) / seconds,
        bright: covered(bright) / seconds,
    }))
}

/// When a data event is brighter than [`BRIGHT`].
fn bright_spans(event: &ScoreEvent) -> Vec<(f64, f64)> {
    match event {
        ScoreEvent::Note(note) if note.timbre.brightness > BRIGHT => {
            vec![(note.t.0, note.t.0 + note.dur.0)]
        }
        ScoreEvent::Glide(glide) => {
            let mut spans: Vec<(f64, f64)> = glide
                .curve
                .windows(2)
                .filter_map(|pair| {
                    let (start, end) = (pair[0].t.0, pair[1].t.0);
                    let (a, b) = (pair[0].brightness - BRIGHT, pair[1].brightness - BRIGHT);
                    // Where the straight line from `a` to `b` crosses 0.
                    let cross = || start + (end - start) * a / (a - b);
                    match (a > 0.0, b > 0.0) {
                        (true, true) => Some((start, end)),
                        (true, false) => Some((start, cross())),
                        (false, true) => Some((cross(), end)),
                        (false, false) => None,
                    }
                })
                .collect();
            if let Some(last) = glide.curve.last()
                && last.brightness > BRIGHT
            {
                spans.push((last.t.0, glide.t1.0));
            }
            spans
        }
        _ => Vec::new(),
    }
}

/// How much time `spans` cover, counting what overlaps once.
fn covered(mut spans: Vec<(f64, f64)>) -> f64 {
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut total = 0.0;
    let mut until = f64::NEG_INFINITY;
    for (start, end) in spans {
        if end > until {
            total += end - start.max(until);
            until = end;
        }
    }
    total
}

/// The part of `[start, end]` where a gap that goes in a straight line from `d0` to `d1` is
/// at most [`MIN_SPACING_ERB`] either way.
fn within(start: f64, end: f64, d0: f64, d1: f64) -> Option<(f64, f64)> {
    let slope = d1 - d0;
    let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
    if slope.abs() < 1e-12 {
        if d0.abs() > MIN_SPACING_ERB {
            return None;
        }
    } else {
        let (a, b) = (
            (-MIN_SPACING_ERB - d0) / slope,
            (MIN_SPACING_ERB - d0) / slope,
        );
        lo = lo.max(a.min(b));
        hi = hi.min(a.max(b));
    }
    let span = end - start;
    (hi > lo).then_some((start + lo * span, start + hi * span))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gap_is_within_the_spacing_for_part_of_a_line() {
        assert_eq!(within(0.0, 4.0, 0.5, 0.5), Some((0.0, 4.0)));
        assert_eq!(within(0.0, 4.0, 1.5, 1.5), None);
        // From 2 to -2 in 4 seconds: within 1 from 1 s to 3 s.
        assert_eq!(within(0.0, 4.0, 2.0, -2.0), Some((1.0, 3.0)));
        assert_eq!(within(0.0, 4.0, -2.0, 2.0), Some((1.0, 3.0)));
        assert_eq!(within(0.0, 4.0, 5.0, 2.0), None);
        assert_eq!(within(0.0, 4.0, 0.0, 4.0), Some((0.0, 1.0)));
    }

    #[test]
    fn overlapping_spans_are_covered_once() {
        assert!((covered(vec![(3.0, 5.0), (0.0, 2.0), (1.0, 4.0)]) - 5.0).abs() < 1e-12);
        assert!((covered(vec![(0.0, 9.0), (1.0, 2.0)]) - 9.0).abs() < 1e-12);
        assert!(covered(Vec::new()).abs() < 1e-12);
    }

    /// Glasberg & Moore 1990: the ERB-number at 1 kHz is about 15.62.
    #[test]
    fn sdr_28_the_erb_number_follows_the_published_formula() {
        let a4 = erb_number(Cents(0.0));
        assert!((a4 - 21.4 * math::log10(1.0 + 0.004_37 * 440.0)).abs() < 1e-9);
        let khz = erb_number(Cents(1200.0 * math::log2(1000.0 / 440.0)));
        assert!((khz - 15.62).abs() < 0.01, "{khz}");
    }
}
