# 06 · Audio Engine: Render Graph, Backends and Export

> **Status:** Baseline v1 (2026-10-18). Built in A05, after the A02 graph decision.
> **Decision:** [ADR-0004 Audio backend and render graph](../decisions/0004-audio-backend-and-render-graph.md). **Rules:** [coding-standards §Real-time audio](../engineering/coding-standards.md).
> **Evidence:** [notes/04-rust-core-stack.md](../research/notes/04-rust-core-stack.md) §§1–4, 13–14.

## 1. Goals

1. **One render path** for real-time playback and offline export ([P4](01-overview.md#2-architectural-principles)).
2. **Glitch-free.** Zero xruns at 128-frame buffers on reference hardware (A05 exit).
3. **Interactive.** A key press reaches the onset of its cue in ≤ 50 ms p95.
4. **Deterministic export.** The same Score gives the same audio within tolerance across platforms (H-08).
5. **Replaceable edges.** cpal and any third-party graph sit behind our traits.

## 2. Threading model

```mermaid
flowchart LR
  subgraph NonRT["Non-real-time threads"]
    UI[Tauri / IPC handlers<br/>tokio]
    CTRL[Control thread<br/>transport, cues, live events]
    PB[Plan builder<br/>worker pool]
    GC[basedrop collector<br/>deferred frees]
    TEL[Telemetry pump<br/>30–60 Hz]
  end
  subgraph RT["Audio thread (device callback)"]
    G[RenderGraph.process(block)]
  end
  UI --> CTRL
  CTRL -- rtrb SPSC: Command --> G
  PB -- basedrop Shared: RenderPlan --> CTRL
  CTRL -- rtrb SPSC: PlanSwap / LiveEvent --> G
  G -- triple_buffer: EngineState --> TEL
  G -- drop old plan --> GC
  TEL -- Tauri Channel: clock anchors, meters --> UI
```

| Thread | May allocate or lock | Responsibilities |
|---|---|---|
| Audio (RT) | **No** | Process blocks, dispatch scheduled events, apply commands, publish state |
| Control | Yes | Owns the transport state machine (authoritative), translates UI intents to `Command`s, feeds live events (cues, lens, streams) |
| Plan builder | Yes | Score → RenderPlan ([05 §5](05-compiler-and-score-ir.md#5-from-score-to-renderplan)) |
| Collector | Yes | Frees retired plans and buffers off the RT thread (basedrop) |
| Telemetry pump | Yes | Reads the triple buffer, sends clock anchors **only on change** and every 2 s, and sends binary meter frames at most every 1/30 s while playing, plus one last frame on stop (B01-T04: the peak of the graph's last complete 50 ms window, `GraphStats::meter`; ADR-0017 §4) |

## 3. Render graph

```mermaid
flowchart LR
  subgraph Voices
    VD[Data voices<br/>tone, glide, grain, audify]
    VC[Context voices<br/>ticks, reference tone]
    VE[Earcon voices]
    VM[Monitor soundscape]
    VL[Live cue voices<br/>navigation, lens]
  end
  VD --> BD[Data bus<br/>ISO 226 comp.]
  VC --> BC[Context bus]
  VE --> BE[Earcon bus]
  VM --> BM[Monitor bus]
  VL --> BD
  BD & BC & BE & BM --> SP[Spatializer<br/>stereo / binaural D03]
  SP --> DUCK[Speech ducker<br/>−20 dB while self-voicing]
  DUCK --> MASTER[Master: sonification volume<br/>A11Y-15]
  MASTER --> LIM[True-peak limiter<br/>−1 dBTP]
  LIM --> METER[Meters: peak, RMS,<br/>LUFS momentary]
  METER --> OUT[Device or file]
```

| Component | Implementation | Notes |
|---|---|---|
| Voices | `trait Voice { fn note_on(..); fn note_off(..); fn set_param(..); fn process(&mut self, out: &mut [f32]) }`, built from fundsp graphs or custom nodes | Preallocated. Polyphony is fixed per plan. When a pool is full, a voice already fading out is stolen first, then the oldest; the steal is counted (`GraphStats::stolen`), and the stolen voice's last output fades to zero over 5 ms on the track's bus, so a steal does not click (#443, F-221) |
| Live cue voices | `CUE_SLOTS` = 8 preallocated voices on the data bus, with at most `CUE_SOUNDING` = 4 sounding at once. A cue past four fades the oldest sounding one out over the ramp, so the newest position is heard and nothing clicks; only with all 8 busy is a voice stolen, and then one already fading | **2026-11-01, B03-T09 (F-211):** was 4 voices with an oldest-first steal that replaced the voice at once, a click. Approved by the coordinator. Playback voices' steal is issue #443. **2026-11-28 (#513 review):** speech waits for the cue as heard, the output latency plus the cue's length. The latency is the device's calibrated one (ADR-0016), else the backend's report but never under 123.1 ms, F-031's measured p95, because cpal under-reports it (F-033; INFER until calibration exists). The first cue opens the output device, so the first move onto a point after a load or a device change waits for the open; later cues start within a block. If that first delay proves noticeable, the device can be opened when the explorer takes the focus (a later batch) |
| Envelopes | ADSR with **mandatory ramps ≥ 5 ms** (default about 40 ms onset per SDR-22) | Never zero |
| Oscillators | fundsp PolyBLEP saw/square, sine, triangle; wavetable (custom); FM | The square preset serves BLV chart reading (SDR-29). A05 builds them in `sonarithm-dsp`. A voice renders in runs: a filtered oscillator generates and filters in one loop, the envelope works a stage at a time, and phases are computed a chunk ahead so the waveform arithmetic vectorizes. Each path computes the same operations as the per-sample one (#185, F-134) |
| Granular | Custom node: grain pool, density-driven scheduler, Hann windows | SDR-32; D01 |
| Audifier | Playback of an `Arc<[f32]>` resampled at plan time by a windowed-sinc resampler on `libm` (`sonarithm_render::resample`; not rubato, whose FFT path is not bit-identical across CPUs, F-195, ADR-0030), read with linear interpolation at the transport speed, SDR-22 ramps at both ends | SDR-31; C03-T05 |
| Modal | Custom resonator bank (excitation → damped sinusoids) | SDR-33; D02 |
| Loudness compensation | Per-voice gain from an ISO 226:2023-derived table indexed by pitch | SDR-24; precomputed in the plan. A05: ISO 226:2023 Formula (1) with Table 1 at 60 phon (provisional), normalized so the least sensitive pitch of the track's range plays at 0 dB and nothing is boosted; skipped if the Score's header lists a loudness shaper |
| Spatializer | Constant-power pan; ITD/ILD; SOFA HRTF convolution via sofar (D03) | SDR-30 |
| Limiter | Look-ahead true-peak limiter on master | Hearing safety |

### 3.1 Own graph or Firewheel

A02 built both behind the same contract and measured them ([A02 gate report](../sdlc/reviews/A02-prototype-gate.md#spike-2-render-graph-owned-versus-firewheel-a02-t02-t03)). **Decision: the owned graph** ([ADR-0004](../decisions/0004-audio-backend-and-render-graph.md), confirmed at the A02 gate).

Firewheel 0.14 produced bit-identical output at the same CPU cost. It brings no synthesis voices, adds 43 crates, and allocates on the audio thread by default when an event buffer fills (F-035).

The contract has two halves (F-036):

- a control half on a non-real-time thread: `prepare` builds the voice pools and schedule, `update` is the control tick, `seek`. It is not `Send`: it stays on the thread that built it.
- a `GraphProcessor` moved to the audio thread: `process(out)` renders one block, with every event at its exact sample offset, and publishes counters through atomics.

## 4. Real-time communication

| Channel | Direction | Mechanism | Payload |
|---|---|---|---|
| Commands | Control → RT | `rtrb` SPSC ring, fixed capacity (1024) | `Play`, `Pause`, `Seek(frames)`, `SetSpeed(f32)`, `SetLoop`, `SetGain(bus, Db)`, `TriggerCue(CueId, params)`, `StopAll`; `Earcon(EarconSound)` plays an earcon live on the earcon bus (B03-T06) |
| Plan swap | Control → RT | `rtrb` carrying a `basedrop::Shared<RenderPlan>` | A new plan, applied at the next block boundary with crossfade |
| Live events | Control → RT | `rtrb` SPSC, timestamped with a target frame | Stream-derived notes, lens events, excitations |
| Engine state | RT → telemetry | `triple_buffer` | Sample position, host timestamp of the block, playing flag, speed, xrun count, peak/RMS per bus |
| Retired resources | RT → collector | basedrop handles | Old plans, buffers |

**Capacity overflow policy.** If the command ring is full, the control thread coalesces commands (latest seek wins). It never blocks the RT thread. Overflows are counted and logged off-thread.

**Implemented in A05** (`sonarithm_render::rt`, A05-T05). `realtime(graph)` returns the two halves: a `Controller` (control thread) and a `Processor` (audio thread). The audio thread applies at most 64 commands per block. A plan swap travels as a `basedrop::Owned<Graph>`, not a `Shared<RenderPlan>`: the new graph arrives with its voice pools already allocated, adopts the transport and levels of the old one, and the two crossfade over 20 ms before the audio thread hands the old one to the collector (*Swap crossfade*, below). Live events and the retired-resource ring are not needed yet; they arrive with the first live sources (B03, B06). **B06-T07:** `Player::swap(score)` plans a new Score on the control thread and hands the graph over this path while playing, so live monitoring replaces its Score about once a second without a seek; with two swaps already waiting it returns `PlayerError::SwapBusy` and the Score in use stays. Live streams still need no live-event ring: each new window arrives as a whole Score.

**Swap crossfade (F-263, 2026-12-26).** A swap must hold the level, because live monitoring swaps about once a second.

- **Start-up ramp.** The new graph takes over what is left of the old one's ramp. Before, each swap started a new ramp, so the mix fell 20 dB and took 500 ms to come back.
- **Gains that add to 1.** The new graph's output fades in linearly over 20 ms while the old graph plays on and fades out by the same amount. Each graph is limited to −1 dBTP on its own, and a weighted mean of two signals within the ceiling stays within it (HS-02).
- **Alignment.** Both graphs are planned at the stream's rate, so both limiters delay by the same 101 frames at 48 kHz, and an event that starts during the crossfade lines up in both. A new graph is silent for those 101 frames, so the crossfade starts after them and a swap takes 22 ms in all.
- **One at a time.** A swap that arrives during a crossfade waits for its end.
- **Seeks and the end of a plan (F-269).** A seek past the end of the current plan is kept, and the next plan that is long enough starts there: commands are applied before the swap, so a seek sent with a longer plan reaches the shorter one first. A plan that ran out while it played goes on in the next one, unless Pause, Stop or Stop all audio came in between (A11Y-15).
- **Silent transport.** A graph that makes no sound at the swap is not faded over, so playback that starts right after it keeps its full onset.
- **Voice handover.** An event that both plans hold and that is sounding goes on in the new graph from the same phase, filter state and envelope, with the new plan's pitch, length and breakpoints. The old voice plays on under the crossfade in step with it, so the sound holds its level. Without this, a glide would restart, a mallet note would be struck again and an earcon would play again.
  - **Which event is the same:** on the track with the same ID, a note with the same instrument or an earcon of the same kind that starts at the same score frame (give or take one frame of rounding), and the glide or audification that is sounding, whose start moves with a live window.
  - **Not handed over:** voices already fading out, an event that was ending and that the new plan makes longer, and external (SoundFont) notes and glides. The first two start part-way through under the crossfade; external notes stop and external glides start again part-way through, as after a seek. The app's live streams load no SoundFont, so this does not reach monitoring.
  - **After a change of speed (F-287):** a release that has begun is finished as it was going, although the new plan at the new speed might not be there yet. A glide or audification whose release the change had brought forward, and that goes on in the next window, rises again from its level.
  - **Live cues and earcons** go on as they are.
  - **Real time:** voices are `Copy` and pools are preallocated, so nothing allocates. The search is bounded by the plans' tracks and voice pools.

## 5. Scheduler and transport

- **Score time vs device time.** The transport maps score seconds to device frames: `frame = start_frame + (t_score − t0) × sr / speed`. Changing speed changes only the mapping, never the pitch.
- **Sample-accurate dispatch.** Each block dispatches every event whose frame falls in `[block_start, block_end)`, at its sample offset inside the block.
- **Seek and scrub.** On seek, the scheduler binary-searches the next event index per voice group, and voices crossfade out in ≤ 10 ms. Scrub (drag or keyboard) is a stream of seeks plus short **scrub grains** that preview the local value.
- **Loop.** Loop points are wrapped seamlessly with a short crossfade.
- **Transport state machine.** The control thread holds the authoritative state: `Stopped → Playing ⇄ Paused`, `Seeking`, `Exporting`. The UI mirrors it with an XState machine and never assumes a transition succeeded until the authoritative state arrives.

**Implemented in A05** (`sonarithm_render::Graph`, A05-T04). The score position is an anchor plus a count of device frames times the speed, so it never accumulates rounding. A seek, loop wrap or resume restarts the events still sounding at the target part-way through, with a 5 ms fade-in, while the outgoing voices fade out over 10 ms. The search for such events is bounded by the track's longest event and by a cap of 256 events per track. Pause and "stop all audio" fade out over 20 ms (sound-design §5). Glides update pitch, gain, pan and brightness every 32 frames of the voice's own clock, so the output is bit-identical for any block size.

**External glides (C04-T11, 2026-12-28).** A glide on an external instrument (a SoundFont) is one held note in a slot of its track. Every 32 frames from its onset the graph moves its pitch, gain and pan to where the curve is 32 frames later, as the built-in voices do. A seek, a loop wrap and Play after Pause resume a glide part-way through, with the instrument's own onset; an external note is not resumed. A line chart is often one glide, and would otherwise be silent after Pause.

**A change of speed while voices sound (F-287, 2026-12-27).** The sounding voices of every track follow it at the start of the next block, so of several changes in one block only the last counts.

- **What follows.** From the transport's position on, a glide goes along its curve and an audification reads its series at the new speed. Every voice ends at the score frame where one started at that speed would; the least length of two ramps still holds.
- **What stays.** Phase, filter, envelope and level go on from where they are. Notes and glides keep their pitch.
- **Too little time for the release.** The release starts at once and lasts as long as what is left, but never under 5 ms (SDR-22), so such a voice can end up to 5 ms late.
- **What finishes as it is.** Voices in their release or fading out, live cues and live earcons.
- **External voices.** The graph releases their notes on the transport's score position, and a glide goes on along its curve from there (C04-T11). Their own envelopes run in device time, as before.
- **During a plan swap** the change also reaches the graph that fades out, so both stay in step.

## 6. Backends

```rust
// sonarithm-audio (sketch)
pub trait AudioBackend {
    fn devices(&self) -> Result<Vec<DeviceInfo>, AudioError>;
    fn open(&mut self, cfg: &StreamConfig, graph: RenderGraphHandle) -> Result<StreamHandle, AudioError>;
    fn latency(&self) -> Option<LatencyInfo>;     // reported output latency, used for clock compensation
}
```

| Backend | Phase | Notes |
|---|---|---|
| `SystemBackend` | A05-T13 (2026-12-27) | What the app and the CLI's `play` open. On Windows `WasapiBackend`'s RAW mode, then its normal mode, then cpal; elsewhere cpal. See below |
| `CpalBackend` | A05 | cpal 0.18: WASAPI (shared) / ASIO (feature), CoreAudio, PipeWire/PulseAudio/ALSA/JACK (feature). Stream rebuilds after device loss happen on the control thread |
| `OfflineBackend` | A05 | A plain loop at a fixed block size into a sink (file writer, null, analyzer) |
| `WebAudioBackend` | D05 | cpal's WebAudio/AudioWorklet host for `sonarithm-wasm` |
| `WasapiBackend` | A05 (accepted, [ADR-0016](../decisions/0016-windows-low-latency-backend.md)) | Windows: shared mode with the RAW stream option by default (no OEM enhancement APOs), exclusive mode as an opt-in low-latency setting. A02 measured cpal's shared mode at 123 ms p95 key-to-onset on the development laptop, against PB-01's 50 ms ([risk R-03](../planning/risk-register.md)) |
| CoreAudio exclusive (hog mode) | Later | Only if macOS measurements (pending, R-22) miss PB-01 |

**Implemented in A05** (A05-T06, `sonarithm_audio`). The trait differs from the sketch above in three ways. `open` takes the `Processor` half of `realtime(graph)`. `sample_rate(device)` lets the caller plan at the device's rate first. Latency is reported by the open `Stream`, not by the backend. Every backend wraps its callback in the same adapter: stereo is spread over the device's channels, late callbacks (more than 1.5 periods apart, from the device's own timestamps) are counted, and a panic is caught, after which the stream outputs silence and raises a fault flag. `Player` is the control-thread side of 06 §11. It rebuilds the stream after a loss or a fault, on the chosen device if that is still there, else on the default device. It keeps the position, speed, loop and levels (the position and the loop in time, because devices have different rates), and stays paused (sound-design §12 HS-05). A timer-driven `NullBackend` runs the same callback without hardware, for CI.

`WasapiBackend` (A05-T13, Windows only) opens shared mode with the RAW option by default and reports whether RAW is in effect. It falls back to default processing when the driver refuses RAW, at any step of opening. Exclusive mode is opt-in. The device thread runs event-driven at real-time priority and counts underruns from the device clock. A stream on the default device rebuilds when the default output for sound in general changes to another device; the default for calls does not matter. When Windows has not woken the thread for a second, it asks whether the device is still there. `sonarithm_audio::latency` (Windows) measures key-to-onset latency through `Command::Cue`, by loopback or by cable, and reports the calibration offset that `LatencyCalibration` stores per device (§9).

**`SystemBackend`** (2026-12-27, [ADR-0016](../decisions/0016-windows-low-latency-backend.md)) goes through the outputs of its table row, on the same device. On Windows it always shares the device with other applications and cannot open it exclusively. On Linux, ALSA also lists devices without its mixer (`hw:`, `plughw:`); one of those, if it is chosen, can shut other programs out, a screen reader too.

- **What leads to the next output.** Only a failure of the device API while opening. A device that is not there, or that has another sample rate, is the same for all of them. An output that fails to open gives the `Processor` back unplayed, with its levels.
- **An output that opens and dies.** When a stream is lost within 2 s (INFER), and its device is still there, has kept its rate and is not merely replaced as the default, the device gets the next output until the application ends. The rule holds with one output too, on macOS and Linux. A stream opened right after a later loss is not judged, because a user can change several settings in Windows one after the other. When the last output dies as well, a chosen device gives way to the default one, and the loss of the default one is reported once instead of being opened again and again.
- **Never louder while it sounds.** Normal mode and cpal can be about 12 dB louder than RAW (F-032). They take over only before anything was played, or in a stream that the `Player` has rebuilt, which is paused (HS-05).
- **Which one it is:** `Stream::output`, in the app `TransportState.output` ([ADR-0017](../decisions/0017-ipc-protocol-v1.md)). There is no log yet to write a step to (12 §2).

## 7. Export

| Artifact | Writer | Default | Notes |
|---|---|---|---|
| WAV | hound | 48 kHz, 24-bit PCM (or 32-bit float) | |
| FLAC | flacenc | 48 kHz, 24-bit | Pure Rust |
| MIDI (SMF) | midly via the AXONOTE Sink | Type 1, one track per Score track | Notes from `Note` events; glides as pitch-bend (±2 semitones per channel) or as quantized notes, user's choice |
| Render manifest | serde_json | `<name>.render.json` | Required. See below |
| Cue sidecar | WebVTT | `<name>.cues.vtt` | Speech and insight cues with timestamps. Gives Deaf/HoH users and players a text track (A11Y-24). An insight that a speech event already says is captioned once ([RFC-0009 §3](../rfcs/0009-echometric-insights-in-the-score.md)) |
| Stems | Per-bus WAV/FLAC | off | One file per bus that has tracks: data, context, earcons, monitor (Presentation workflows). As built in C04-T07, see below |
| MP3, Opus, Vorbis | Optional features | off | MP3 via LAME is **LGPL** and never on by default |

**Render manifest (`*.render.json`).** Required by [ADR-0013](../decisions/0013-determinism-and-provenance.md):

```json
{
  "sonarithm": { "version": "0.1.0", "git": "<commit>", "engines": { "numisona": "0.1.0" } },
  "spec": { "version": "0.1", "hash": "sha256:…", "embedded": { } },
  "data": { "fingerprint": "sha256:…", "source": { "kind": "file", "name": "temps.csv" }, "provenance": { "exact": 1.0 } },
  "render": { "sampleRate": 48000, "blockSize": 256, "seed": 1729, "mode": "analysis", "durationS": 42.0 },
  "output": { "file": "temps.flac", "sha256": "…", "integratedLufs": -16.1, "truePeakDbtp": -1.2 },
  "platform": { "os": "windows", "arch": "x86_64" }
}
```

Paths are written **relative or redacted**, never as absolute user paths (privacy).

**Cue timing as built (B03-T07).** A cue lasts 3 s, or as long as its text takes to speak at the default rate when that is longer, and ends when the next cue starts, so cues are sequenced like speech and never overlap (A11Y-20; `sonarithm_export::cues::cues_at`). The speech ducker of §3 is `GainTarget::Duck` before the master gain, smoothed like every gain and replayed after a device change; `DUCK_LEVEL` is −20 dB (A11Y-20).

**Manifest as built in A05** (A05-T08, `sonarithm_export::manifest`). The fields above are written in camelCase, with these additions: `manifestVersion` (2 since C02-T09b, 3 since RFC-0008, 4 with stems since C04-T07; earlier versions still read); `score` (IR version and canonical Score hash); `render.loudnessCompensationPhon`; and `output.format`, `bitsPerSample`, `channels`, `frames`, `gainDb` (the static normalization gain) and `limitedFrames`. The `cues` object names the sidecar. **Version 2** ([RFC-0006](../rfcs/0006-spec-experimental-block.md) §4, [ADR-0027](../decisions/0027-spec-experimental-block.md)) adds `spec.experimental`, the experimental switches that were on, left out when none was. The schema is generated into `schemas/sonarithm-render-manifest-2.schema.json`; the version 1 schema stays as written. Names keep only their last path component. The git commit, the embedded spec and the data source come from the caller, because the Score does not carry them. Cues last 3 s or until the Score ends (provisional, B03).

**Stems as built (C04-T07, FR-102).** `ExportOptions::with_stems` writes `<name>.<bus>.<ext>` (for example `temps.data.flac`) beside the master for each bus that has at least one track; speech has no bus. Each stem is `OfflineRender::stem(plan, block, bus)`: the graph still mixes and limits the whole master, and outputs the bus's part of it, scaled frame by frame by the same bus gain, master gain, duck and limiter gain (`GraphConfig::stem`, `TruePeakLimiter::process_tapped`). Stems also get the master's normalization gain, not their own. The stems therefore sum to the master up to f32 rounding, also where the limiter engaged; in 24-bit files each file's quantization adds at most half an LSB. A stem played alone carries the master's limiting, which is the cost of an exact sum (F-282). Separate limiters per stem would not sum: the limiter's release takes about a second to return to unity after each engagement, and `limitedFrames` does not count those frames. Render manifest **version 4** lists the stems in `stems` (bus, file, format, bits per sample, channels, frames, SHA-256, integrated loudness, true peak). A manifest records the lowest version that can read it, so an export without stems still writes version 3 with the same bytes (ADR-0013 amendment 2026-12-06). Versions 3 (`data.fingerprintScheme`, RFC-0008) and the schemas `sonarithm-render-manifest-1` to `-3` stay as written; `-4` is generated.

**Implemented in A05** (A05-T07). `sonarithm_render::OfflineRender` is the `OfflineBackend`: it plays the plan from its start in fixed blocks (256 frames by default). `sonarithm_export::write_audio` encodes the render block by block, so an export never holds the whole render as PCM. FLAC frames stay in memory, compressed, until the stream is written. Integer samples are scaled by 2^23 − 1, rounded half to even and clamped, without dither.

## 8. Determinism

| Source of variance | Control |
|---|---|
| Random numbers | Seeded per track (SDR-02); no OS entropy in render paths |
| Wall clock | Never read in compile or offline render |
| Sample rate and block size | Fixed per export and recorded in the manifest |
| Floating point and SIMD | Same code path everywhere. Loops the compiler vectorizes run the same IEEE operations in every lane, so vectorization never changes a sample (F-134). Denormals flushed (FTZ/DAZ). Golden comparisons use tolerances: peak null residual ≤ −90 dBFS, ΔLUFS ≤ 0.1 |
| Platform maths libraries | Compile-time and plan-time values (pitch conversion, scales, loudness tables) use pure-Rust `libm`, not the platform's `std` float functions, so the Score is byte-identical ([ADR-0013](../decisions/0013-determinism-and-provenance.md)) |
| Iteration order | No `HashMap` iteration in outputs |
| Threading | The offline renderer is single-threaded per Score (parallel only across independent exports) |

The **Score IR is the strict artifact** (byte-identical). Audio is compared within tolerance ([testing-strategy](../engineering/testing-strategy.md)).

## 9. Latency and clock synchronization

1. Each block records `(sample_position, host_time_at_output)`. The output time is estimated from the backend's timestamp plus a **per-device latency offset from calibration** ([ADR-0016](../decisions/0016-windows-low-latency-backend.md)). The reported device latency is only a fallback: A02 found cpal's prediction about 80 ms early on Windows (F-033).
2. The telemetry pump sends an **anchor** `(sample_position, host_time, speed, playing)` to the UI **only when state changes** (play, pause, seek, speed) and every 2 s as drift correction.
3. The UI extrapolates the playhead each animation frame from the anchor. Rendering cost is constant and IPC jitter is irrelevant.
4. **Interactive cue latency** = input handling + IPC + control enqueue + up to one block + device latency. The budget is ≤ 50 ms p95 at a 256-frame buffer and 48 kHz, measured by the loopback harness in A02 and B03.

**As built (B04-T04, UI side).**

- `@sonarithm/viz`'s `PlayheadClock` extrapolates the heard position from anchors received on the UI's own clock. While the status and speed stay the same, every anchor describes the same line, so it keeps the line that predicts furthest: the least-delayed anchor's (a minimum-delay filter against IPC jitter). An anchor more than 50 ms of position behind the line is a jump (a seek) and starts a new one.
- The heard position is the engine's position minus the output latency times the speed. With a loop it goes round with it, so the end is still shown while the engine is already back at the start.
- **In a plot** the x axis is data, not time, so the line stands at the x value that `playhead_map` gives for the heard time ([ADR-0017 §6](../decisions/0017-ipc-protocol-v1.md)). Without an answer there is no line. Frames are asked for only while playback moves.
- `Playhead` moves a 2 px line with a CSS transform every animation frame, through refs: no React render and no redraw of the data.
- **Tests:** a drift test with seeded 0–8 ms delays (within one frame over a minute, at speeds 1 and 2), the latency correction, and a story whose React Profiler counts no commit while the playhead moves for 30 frames.
- **Latency source.** Each anchor carries `outputLatencyS` (ADR-0017 "Clock anchors", approved 2026-10-30). In order of precedence it is the device's calibrated latency (ADR-0016; `audio.calibratedLatencyS` in the settings, by device ID, set in Preferences), then the backend's reported latency, then `null`, which means no correction. The calibrated latency is that of the device that plays now, also after a change of device. It is stored for a device, not for an output: one measured in normal mode is about 38 ms too long in RAW mode, and after a fallback one measured in RAW mode is as much too short (F-052). The desktop app's `usePlayheadClock` feeds the clock from the `clock` channel.

## 10. Hearing safety and levels

- **Start-up.** Master gain starts at −20 dB and ramps over 500 ms. There are no full-scale onsets.
- **Levels at the start.** The volume, the ducker and the bus levels are in the graph before a stream opens (`Graph::set_initial_level`, `Player::open_with_levels`), also when it is rebuilt after a device loss. The first frame has them, without a glide, and with sonification off nothing sounds. The start-up ramp comes on top. A change while a graph plays still glides over 10 ms (HS-01, F-310).
- **Limiter.** A look-ahead true-peak limiter at −1 dBTP on the master. Limiter activity is metered and warned about in lint when it is sustained.
- **Independent sonification volume** (A11Y-15), separate from the system volume. A **Stop all audio** command is always available (global shortcut).
- **Session comfort.** An optional reminder after long sessions (SDR-39, experimental).

**Implemented in A05** (A05-T09). `sonarithm_dsp::TruePeakLimiter` is stereo-linked. It estimates inter-sample peaks with a 4× polyphase interpolator and aims 0.2 dB under the ceiling. The required gain is the minimum over a 2 ms window, smoothed by a moving average over the same window, and recovers with a 100 ms release. The look-ahead and release values are provisional. The limiter delays the output by 101 frames at 48 kHz; the offline driver compensates, so frame 0 of an export is score frame 0. The start-up ramp is a property of playback graphs (`GraphConfig::new`). Offline renders (`GraphConfig::offline`) start as the Score does.

## 11. Failure handling

| Failure | Behaviour |
|---|---|
| Device lost or changed | The stream stops. The control thread rebuilds it, paused, on the device that was chosen if that is still there, else on the default device, and keeps the transport position. The app core announces "Audio device changed to …" (or "Audio output stopped: …"), assertively, through the sequencer, so it is spoken and logged in words (B01-T08, HS-05) |
| Another output chosen while playing | Playback pauses at its position, and the app core announces "Audio output changed. Playback is paused.", politely (HS-05, F-304). The new output opens with the next sound |
| xrun | Counted in engine state. Repeated xruns trigger a diagnostic suggesting a larger buffer |
| Panic in RT code | Policy: RT code is panic-free by construction (no indexing without proof, no `unwrap`). The backend callback wrapper catches unwinds, outputs silence, sets a fatal flag, and the control thread tears the stream down and reports it |
| Plan build failure | The previous plan keeps playing; a diagnostic is shown |

## 12. Real-time rules (summary)

The audio thread must never allocate or free memory, take a lock, perform I/O or syscalls (including logging), panic or block on a channel, or run a loop not bounded by the block size and polyphony. Debug builds count the callback's allocations with `allocation-counter` (`assert_no_alloc`'s licence is not allowed, F-038), and CI runs a debug soak test that fails on any allocation. The full rules and review checklist are in [coding-standards.md](../engineering/coding-standards.md).
