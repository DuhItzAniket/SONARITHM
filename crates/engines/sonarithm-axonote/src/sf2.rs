// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! A minimal `SoundFont` 2 writer for tests and fixtures (C04-T04), not for users.
//!
//! No `SoundFont` is bundled with SONARITHM (OD-22), so the tests of this crate, the
//! renderer's and the golden case generate the file they play: one preset (bank 0,
//! program 0) holding one instrument with one looped mono sine sample. Nothing here is a
//! recorded or licensed asset. The sample is computed with [`sonarithm_core::math`], so the
//! bytes are identical on every platform.

use sonarithm_core::math;

/// The sample's peak, in 16-bit sample units (about −6 dBFS).
const PEAK: f64 = 16_000.0;

/// Zero samples after the sample data, as SF2 2.01 §6.1 requires (at least 46).
const TAIL: u32 = 46;

/// The frequency used when the requested one is not a finite positive number.
const FALLBACK_HZ: f64 = 440.0;

/// A minimal SF2 file: preset 0 in bank 0 plays one instrument whose only zone loops a
/// mono sine sample over the whole key range.
///
/// The sample holds exactly `periods` periods of a sine near `frequency_hz` at
/// `sample_rate`: its length is `periods × sample_rate / frequency_hz` rounded to whole
/// frames, so the loop is seamless and the true frequency is `periods × sample_rate /
/// length`. The sample's root key and pitch correction are set so that MIDI key 69 plays
/// 440 Hz to within half a cent: choose `frequency_hz` and `periods` so the length is
/// whole (such as 440 Hz, 11 periods at 48 kHz) for an exact tuning. `periods` below 1 is
/// taken as 1; a `frequency_hz` that is not finite and positive is taken as 440 Hz.
#[must_use]
pub fn sine_sf2(sample_rate: u32, frequency_hz: f64, periods: u32) -> Vec<u8> {
    sine_sf2_with(sample_rate, frequency_hz, periods, &[LOOPS])
}

/// The generator `sampleModes` = 1: the sample loops for as long as the note sounds.
pub const LOOPS: (u16, i16) = (54, 1);

/// As [`sine_sf2`], with `generators` (SF2 generator number and amount) in the instrument's
/// zone, so that tests can write presets that fade out: without [`LOOPS`] the sample plays
/// once, and `(36, …)` and `(37, …)` set the decay and sustain of the volume envelope.
#[must_use]
pub fn sine_sf2_with(
    sample_rate: u32,
    frequency_hz: f64,
    periods: u32,
    generators: &[(u16, i16)],
) -> Vec<u8> {
    let rate = sample_rate.max(1);
    let periods = periods.max(1);
    let frequency = if frequency_hz.is_finite() && frequency_hz > 0.0 {
        frequency_hz
    } else {
        FALLBACK_HZ
    };
    let length = frames(f64::from(periods) * f64::from(rate) / frequency).max(2);
    let actual = f64::from(periods) * f64::from(rate) / f64::from(length);
    // MIDI note of the sample's true pitch; rustysynth plays key k at
    // f · 2^((k − root + correction/100) / 12), so root − correction/100 must equal it.
    let note = 69.0 + 12.0 * math::log2(actual / 440.0);
    let root = note.round().clamp(0.0, 127.0);
    let correction = ((root - note) * 100.0).round().clamp(-99.0, 99.0);

    let mut smpl = Vec::with_capacity(2 * (length as usize + TAIL as usize));
    for i in 0..length {
        let phase = std::f64::consts::TAU * f64::from(periods) * f64::from(i) / f64::from(length);
        smpl.extend_from_slice(&sample16(PEAK * math::sin(phase)).to_le_bytes());
    }
    smpl.resize(smpl.len() + 2 * TAIL as usize, 0);

    let info = list(
        *b"INFO",
        &[
            chunk(*b"ifil", &u16s(&[2, 1])),
            chunk(*b"isng", b"EMU8000\0"),
            chunk(*b"INAM", b"SONARITHM sine fixture\0\0"),
        ],
    );
    let sdta = list(*b"sdta", &[chunk(*b"smpl", &smpl)]);

    let mut phdr = preset_header("sine", 0, 0);
    phdr.extend(preset_header("EOP", 0, 1));
    // One preset zone (generators 0..1), then the terminal bag.
    let pbag = u16s(&[0, 0, 1, 0]);
    let pmod = vec![0; 10];
    // instrument (41) = 0; terminal generator.
    let pgen = u16s(&[41, 0, 0, 0]);
    let mut inst = name20("sine").to_vec();
    inst.extend(u16s(&[0]));
    inst.extend(name20("EOI"));
    inst.extend(u16s(&[1]));
    // One instrument zone (the generators and sampleID), then the terminal bag.
    let count = u16::try_from(generators.len() + 1).unwrap_or(u16::MAX);
    let ibag = u16s(&[0, 0, count, 0]);
    let imod = vec![0; 10];
    let mut igen = Vec::new();
    for &(generator, amount) in generators {
        igen.extend(generator.to_le_bytes());
        igen.extend(amount.to_le_bytes());
    }
    // sampleID (53) = 0, last; terminal.
    igen.extend(u16s(&[53, 0, 0, 0]));
    let root = u8_of(root);
    let correction = i8_of(correction);
    let mut shdr = sample_header("sine", length, rate, root, correction, 1);
    shdr.extend(sample_header("EOS", 0, 0, 0, 0, 0));
    let pdta = list(
        *b"pdta",
        &[
            chunk(*b"phdr", &phdr),
            chunk(*b"pbag", &pbag),
            chunk(*b"pmod", &pmod),
            chunk(*b"pgen", &pgen),
            chunk(*b"inst", &inst),
            chunk(*b"ibag", &ibag),
            chunk(*b"imod", &imod),
            chunk(*b"igen", &igen),
            chunk(*b"shdr", &shdr),
        ],
    );

    let mut body = b"sfbk".to_vec();
    body.extend(info);
    body.extend(sdta);
    body.extend(pdta);
    chunk(*b"RIFF", &body)
}

/// A RIFF chunk: id, little-endian size, body, and a pad byte after an odd body.
fn chunk(id: [u8; 4], body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(body.len() + 9);
    out.extend_from_slice(&id);
    out.extend_from_slice(&u32::try_from(body.len()).unwrap_or(u32::MAX).to_le_bytes());
    out.extend_from_slice(body);
    if !body.len().is_multiple_of(2) {
        out.push(0);
    }
    out
}

/// A `LIST` chunk of `kind` holding `parts`.
fn list(kind: [u8; 4], parts: &[Vec<u8>]) -> Vec<u8> {
    let mut body = kind.to_vec();
    for part in parts {
        body.extend_from_slice(part);
    }
    chunk(*b"LIST", &body)
}

/// `name` in a 20-byte, zero-padded field (cut to 19 bytes).
fn name20(name: &str) -> [u8; 20] {
    let mut out = [0; 20];
    for (slot, byte) in out.iter_mut().zip(name.bytes().take(19)) {
        *slot = byte;
    }
    out
}

fn u16s(values: &[u16]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

/// A 38-byte `phdr` record: name, preset, bank, bag index, library, genre, morphology.
fn preset_header(name: &str, program: u16, bag: u16) -> Vec<u8> {
    let mut record = name20(name).to_vec();
    record.extend(u16s(&[program, 0, bag]));
    record.extend([0; 12]);
    record
}

/// A 46-byte `shdr` record looping the whole sample `0 .. length`.
fn sample_header(
    name: &str,
    length: u32,
    rate: u32,
    root: u8,
    correction: i8,
    kind: u16,
) -> Vec<u8> {
    let mut record = name20(name).to_vec();
    for value in [0, length, 0, length, rate] {
        record.extend(value.to_le_bytes());
    }
    record.push(root);
    record.extend(correction.to_le_bytes());
    record.extend(u16s(&[0, kind]));
    record
}

/// `x` rounded to whole frames, at least 0 and at most `u32::MAX`.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped to the u32 range first"
)]
fn frames(x: f64) -> u32 {
    if x.is_finite() {
        x.round().clamp(0.0, f64::from(u32::MAX)) as u32
    } else {
        0
    }
}

/// `x` rounded to a 16-bit sample, clamped.
#[expect(
    clippy::cast_possible_truncation,
    reason = "clamped to the i16 range first"
)]
fn sample16(x: f64) -> i16 {
    x.round().clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16
}

/// `x`, already in 0 ..= 127, as a byte.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped to 0 ..= 127 by the caller and here"
)]
fn u8_of(x: f64) -> u8 {
    x.clamp(0.0, 127.0) as u8
}

/// `x`, already in −99 ..= 99, as a signed byte.
#[expect(
    clippy::cast_possible_truncation,
    reason = "clamped to −99 ..= 99 by the caller and here"
)]
fn i8_of(x: f64) -> i8 {
    x.clamp(-99.0, 99.0) as i8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_is_a_riff_sfbk_with_an_even_size() {
        let bytes = sine_sf2(48_000, 440.0, 11);
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"sfbk");
        let size = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
        assert_eq!(size + 8, bytes.len());
        assert_eq!(bytes.len() % 2, 0);
    }

    #[test]
    fn the_writer_is_deterministic() {
        assert_eq!(sine_sf2(48_000, 440.0, 11), sine_sf2(48_000, 440.0, 11));
    }

    #[test]
    fn odd_inputs_still_give_a_file() {
        for bytes in [
            sine_sf2(0, f64::NAN, 0),
            sine_sf2(44_100, -3.0, 1),
            sine_sf2(8_000, 1e9, 3),
        ] {
            assert_eq!(&bytes[0..4], b"RIFF");
        }
    }
}
