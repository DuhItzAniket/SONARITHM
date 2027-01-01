# Play your data on a SoundFont

> **Status:** draft, 2026-12-28 (C04-T04, C04-T11). **Type:** how-to guide ([Diátaxis](../README.md#documentation-conventions)).
> **Nobody has listened to it yet.** The behaviour below is tested by measuring rendered audio of a made sine SoundFont. How real instruments sound with data on them is an open listening check ([HP-21](../planning/implementation-plan.md)).

A SoundFont is a file with recorded instruments (`.sf2`). A spec can name one, and a track can then play it in place of a built-in preset. SONARITHM brings no SoundFont: you need a file of your own.

## Name the file and the track

```json
{
  "specVersion": "0.2",
  "data": { "source": { "kind": "file", "path": "temps.csv" } },
  "substrate": { "time": { "field": "year" } },
  "instruments": {
    "strings": { "kind": "soundfont", "path": "sounds/my-bank.sf2", "bank": 0, "program": 48 }
  },
  "tracks": [
    { "id": "temperature", "mark": "glide", "instrument": "strings",
      "channels": { "pitch": { "field": "anomaly" } } }
  ]
}
```

- `path` is relative to the spec. In the desktop app it is relative to the saved project, so save the project first.
- `bank` and `program` choose the instrument in the file. Both are 0 if you leave them out. If the file has no such instrument, the message lists some that it has.
- Only `.sf2` files work. Compressed `.sf3` files do not.

## Choose between notes and glides

| `mark` | What you hear | Good to know |
|---|---|---|
| `tone` | One note for each value, at its exact pitch and not at the nearest key | At most 15 can sound at once on a track (`SNR-ENG-520`) |
| `glide` | One long note whose pitch, loudness and position move with the data | It counts as one of the 15 |

**For a glide, take an instrument that keeps sounding while a key is held,** such as strings, an organ or a flute. A piano or a drum fades out by itself. The glide goes on, but you no longer hear it, so a part of your data is silent. SONARITHM warns about such an instrument (`SNR-ENG-525`) when it plays or exports the sound. The warning looks at whether the sound holds at all. It does not say when a glide falls silent.

**An instrument sounds less like itself far from the first note of a glide.** The whole glide plays the recording of its first note, faster or slower. For a glide over several octaves, a simple sound such as an organ or a synthesizer may serve better than a recorded instrument. This follows from how it works; nobody has compared them by ear.

**Very wide glides can start again.** A glide bends up to 48 semitones, four octaves, away from its first note, and less if the recording has a very short loop. Past that the note starts again at a nearer key, and you hear a new beginning that is not in your data. Most data never comes near this. The 48 semitones are an engineering limit, not a research result.

After Pause or a jump, a glide goes on from the new place with the instrument's own beginning. A note that began before that place is not played again.

## How exact the pitch is

The pitch of a glide is updated every 64 frames of sound, 1.3 milliseconds at 48 kHz. So it is behind or ahead of the data by the distance the pitch moves in that time: at most about 1.6 cents, where a semitone has 100, when it rises by an octave in a second.

The recording decides whether the instrument itself is in tune.

## What to do when it does not play

| Message | What it means |
|---|---|
| `SNR-APP-099` | The project is not saved, so there is no folder to read the file from. The mallet plays until then |
| `SNR-ENG-521` | The file is not an SF2 file, or it is damaged |
| `SNR-ENG-522` | The file is larger than SONARITHM loads (64 MiB) |
| `SNR-ENG-524` | The file has no instrument at this bank and program |
| `SNR-RENDER-002` | A spec made from text has no folder. Give one, such as `base_dir` in Python |
