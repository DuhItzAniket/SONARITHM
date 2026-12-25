// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Fuzzes `SoundFont` loading (C04-T04): arbitrary bytes into the provider's `prepare`,
//! which runs the structure check, the budgets and rustysynth's parser. Every error must
//! be an AXONOTE `SoundFont` code, and nothing may panic or abort. A file that loads is
//! then played briefly on every slot, so a crafted file that parses but breaks the
//! synthesizer's real-time path is found too.

#![no_main]

use libfuzzer_sys::fuzz_target;
use sonarithm_axonote::SoundFontProvider;
use sonarithm_core::engine::{InstrumentInfo, VoiceProvider};

fuzz_target!(|data: &[u8]| {
    let info = InstrumentInfo::new("fuzz", "soundfont", "fuzz.sf2");
    match SoundFontProvider::new().prepare(&info, data) {
        Ok(instrument) => {
            let mut voices = instrument.voices(48_000);
            let (mut left, mut right) = (vec![0.0_f32; 256], vec![0.0_f32; 256]);
            for slot in 0..instrument.polyphony() {
                let frequency = 27.5 * f64::from(u32::try_from(slot + 1).unwrap_or(1)) * 7.0;
                voices.note_on(slot, frequency, 1.0, 0.0);
            }
            voices.render(&mut left, &mut right);
            voices.set_frequency(0, 1_000.0);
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
