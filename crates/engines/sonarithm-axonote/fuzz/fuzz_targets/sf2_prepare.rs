// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Fuzzes `SoundFont` loading (C04-T04): arbitrary bytes into the provider's `prepare`,
//! which runs the structure check, the budgets and rustysynth's parser. Every error must
//! be an AXONOTE `SoundFont` code, and nothing may panic or abort. A file that loads is
//! then played briefly on every slot, so a crafted file that parses but breaks the
//! synthesizer's real-time path is found too. Every slot also glides over ten octaves
//! (C04-T11): a loop that is safe for a note can be too short for a wide bend (F-284).

#![no_main]

use libfuzzer_sys::fuzz_target;
use sonarithm_axonote::SoundFontProvider;
use sonarithm_axonote::soundfont::MIN_OUTPUT_RATE;
use sonarithm_core::engine::{InstrumentInfo, VoiceProvider};

fuzz_target!(|data: &[u8]| {
    let info = InstrumentInfo::new("fuzz", "soundfont", "fuzz.sf2");
    match SoundFontProvider::new().prepare(&info, data) {
        Ok(instrument) => {
            // The lowest rate has the largest steps, which the region check is made for.
            let mut voices = instrument.voices(MIN_OUTPUT_RATE);
            let (mut left, mut right) = (vec![0.0_f32; 256], vec![0.0_f32; 256]);
            for slot in 0..instrument.polyphony() {
                let frequency = 27.5 * f64::from(u32::try_from(slot + 1).unwrap_or(1)) * 7.0;
                voices.note_on(slot, frequency, 1.0, 0.0);
            }
            voices.render(&mut left, &mut right);
            // Up and back down, over the whole keyboard and past both ends, with the level.
            for step in 0..=40_u8 {
                let x = 1.0 - (f64::from(step) - 20.0).abs() / 20.0;
                for slot in 0..instrument.polyphony() {
                    voices.set_frequency(slot, 8.0 * (11.0 * x).exp2());
                    voices.set_level(slot, f32::from(step) / 40.0, f32::from(step) / 20.0 - 1.0);
                }
                voices.render(&mut left[..64], &mut right[..64]);
            }
            voices.note_off(1);
            voices.render(&mut left, &mut right);
            voices.reset();
            voices.render(&mut left, &mut right);
        }
        Err(error) => {
            assert!(
                matches!(error.code, "SNR-ENG-521" | "SNR-ENG-522" | "SNR-ENG-524"),
                "unexpected code {}",
                error.code
            );
        }
    }
});
