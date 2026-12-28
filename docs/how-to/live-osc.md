# Send live OSC to SuperCollider, Pure Data and VCV Rack

> **Status:** draft, 2026-12-26 (C04-T08). **Type:** how-to guide ([Diátaxis](../README.md#documentation-conventions)).
> **Not yet followed.** The steps come from SONARITHM's source and each program's own documentation, linked in each recipe. Nobody has run them from start to end: `TODO(verify)`. The [record](#record-of-runs) at the end is empty until someone does.

`sonarithm play --osc` sends every note to another program while it plays. That program can then make the sound, or move something else, from your data.

The desktop app sends the same messages: choose "Send to other programs…" in the command palette, type the address under OSC and answer the question. The app says so in the Status region until you choose "Stop sending". The rest of this guide uses the command line.

You need the command-line tool ([quickstart, step 1b](../tutorials/quickstart.md#1b-install-the-command-line-tool)) and a clone of the repository for the example spec. The recipes use `examples/specs/ds-001-temperature.spec.json`, whose only track is called `temperature`.

## Before you start

- **Turn the volume down.** The other program makes its own sound, and SONARITHM's loudness limits do not apply to it.
- **You choose the destination.** `--osc` takes an IP address and a port, or `localhost:` and a port. Typing it is your consent to send. SONARITHM says where it sends, and whether that is this computer or another one. Nothing is sent without the option.
- **SONARITHM keeps playing too.** To hear only the other program, add `--backend null`, which replaces the audio device with a silent one.
- **Start the receiver first.** OSC goes over UDP, which does not report a message that nobody received.

## What is sent

Addresses start with `/sonarithm/v1/`, then the track's ID. In the ID, any character other than an ASCII letter, a digit, `-`, `_` or `.` is written as `%` and two hex digits for each of its bytes.

| Address | Arguments, in order | When |
|---|---|---|
| `/sonarithm/v1/<track>/note` | slot (integer), frequency in Hz, gain, pan, duration in seconds | A note starts |
| `/sonarithm/v1/<track>/glide` | slot (integer), frequency in Hz, gain, pan, brightness | A continuous line starts, and each time it moves |
| `/sonarithm/v1/<track>/off` | slot (integer) | A note or line ends |
| `/sonarithm/v1/<track>/earcon` | kind (string) | A cue sound |
| `/sonarithm/v1/transport` | `play`, `pause`, `seek` or `stop` (string), position in seconds | Playback changes |

Every argument without a type is a 32-bit float. Three things matter when you build a receiver:

- **The first argument is the slot, not the pitch.** A slot tells apart notes that overlap on one track. The `off` message names the slot to end.
- **Gain is linear** (1 is full level, not decibels), and pan runs from -1 (left) to 1 (right).
- **After `pause`, `seek` or `stop`, silence every slot yourself.** Playback has stopped or moved, so the `off` for a sounding note may come late or never.

Messages are sent about every 10 milliseconds, as playback reaches them. They carry no timestamps, so expect a little timing jitter. Do not use live OSC to measure timing.

## Check that messages arrive

SuperCollider can print every OSC message it receives ([its OSC guide](https://doc.sccode.org/Guides/OSC_communication.html)).

1. In SuperCollider, run this line. It prints the port SuperCollider listens on, normally 57120.

   ```supercollider
   NetAddr.langPort;
   ```

2. Run this line to print incoming messages.

   ```supercollider
   OSCFunc.trace(true);
   ```

3. In a terminal, in the repository's folder, play the example. Change 57120 if step 1 printed another port.

   ```bash
   sonarithm play examples/specs/ds-001-temperature.spec.json --osc 127.0.0.1:57120
   ```

   SONARITHM says `Sending OSC to 127.0.0.1:57120 on this computer.`

4. Read SuperCollider's post window. The first message should be `/sonarithm/v1/transport` with `play`, then `/sonarithm/v1/temperature/note` messages follow.
5. Turn printing off again.

   ```supercollider
   OSCFunc.trace(false);
   ```

## Play your data in SuperCollider

1. Run this block. It starts the audio server, defines a simple sound and listens for the track. For another spec, change `temperature` to your track's ID.

   ```supercollider
   (
   s.waitForBoot {
       SynthDef(\sonarithm, { |out = 0, freq = 440, gain = 0.5, pan = 0, gate = 1|
           var env = EnvGen.kr(Env.asr(0.005, 1, 0.03), gate, doneAction: 2);
           Out.ar(out, Pan2.ar(SinOsc.ar(freq) * env * gain * 0.2, pan));
       }).add;
       s.sync;

       ~voices = Dictionary.new;
       ~release = { |slot| ~voices.removeAt(slot) !? { |synth| synth.set(\gate, 0) } };

       OSCdef(\snrNote, { |msg|
           ~release.(msg[1]);
           ~voices[msg[1]] = Synth(\sonarithm, [\freq, msg[2], \gain, msg[3], \pan, msg[4]]);
       }, '/sonarithm/v1/temperature/note');

       OSCdef(\snrOff, { |msg| ~release.(msg[1]) }, '/sonarithm/v1/temperature/off');

       OSCdef(\snrTransport, { |msg|
           ~voices.keys.copy.do { |slot| ~release.(slot) };
       }, '/sonarithm/v1/transport');
   };
   )
   ```

2. Play the example without SONARITHM's own sound.

   ```bash
   sonarithm play examples/specs/ds-001-temperature.spec.json --osc 127.0.0.1:57120 --backend null
   ```

3. When you finish, remove the listeners.

   ```supercollider
   OSCdef.freeAll;
   ```

A track with the mark `glide` sends `glide` messages instead of `note`. For those, start a voice when the slot is free, and set `freq`, `gain` and `pan` on the running voice when it is not.

## Play your data in Pure Data

Pure Data receives OSC with `netreceive -u -b` and `oscparse` ([its reference patch](https://github.com/pure-data/pure-data/blob/master/doc/5.reference/osc-format-parse-help.pd)). A patch is a text file, so you can make this one in any editor.

1. Save this as `sonarithm.pd`. It listens on port 9000 and plays one note at a time on the left and right channels. It ignores slots, so overlapping notes replace each other. For another spec, change `temperature` to your track's ID.

   ```text
   #N canvas 50 50 520 460 12;
   #X obj 20 20 netreceive -u -b 9000;
   #X obj 20 50 oscparse;
   #X obj 20 80 list trim;
   #X obj 20 110 route sonarithm;
   #X obj 20 140 route v1;
   #X obj 20 170 route temperature transport;
   #X obj 20 200 route note off;
   #X obj 20 230 unpack f f f f f;
   #X obj 20 320 osc~;
   #X msg 120 260 \$1 5;
   #X obj 120 320 line~;
   #X obj 20 350 *~;
   #X obj 20 380 *~ 0.2;
   #X obj 20 410 dac~;
   #X obj 240 230 t b;
   #X msg 240 260 0 20;
   #X connect 0 0 1 0;
   #X connect 1 0 2 0;
   #X connect 2 0 3 0;
   #X connect 3 0 4 0;
   #X connect 4 0 5 0;
   #X connect 5 0 6 0;
   #X connect 5 1 14 0;
   #X connect 6 0 7 0;
   #X connect 6 1 14 0;
   #X connect 7 1 8 0;
   #X connect 7 2 9 0;
   #X connect 8 0 11 0;
   #X connect 9 0 10 0;
   #X connect 10 0 11 1;
   #X connect 11 0 12 0;
   #X connect 12 0 13 0;
   #X connect 12 0 13 1;
   #X connect 14 0 15 0;
   #X connect 15 0 10 0;
   ```

2. Open the file in Pure Data and turn audio on: **Media**, then **DSP On**.
3. Play the example.

   ```bash
   sonarithm play examples/specs/ds-001-temperature.spec.json --osc 127.0.0.1:9000 --backend null
   ```

## Play your data in VCV Rack

Rack has no OSC input of its own that we know of: `TODO(verify)`. This recipe uses **cvOSCcv**, from the free [trowaSoft plugin](https://github.com/j4s0n-c/trowaSoft-VCV/tree/v2), which the [VCV Library](https://library.vcvrack.com/) lists for Rack 2.

Rack modules expect pitch in volts, one volt for each octave, and SONARITHM sends Hz. So SuperCollider sits between them and converts. It sends to cvOSCcv's own default addresses, `/ch/1` to `/ch/3`, so you do not have to type any address in Rack.

1. In Rack, add **cvOSCcv**. Press its **CONFIG** button, set **In Port** to 7001, leave **Namespace** empty, and connect. A light on the button shows that it is connected.
2. Add a **VCO**, an **ADSR**, a **VCA** and an audio output module. Connect them:

   | From cvOSCcv's outputs | To | Carries |
   |---|---|---|
   | Channel 1 **VAL** | VCO, V/oct input | Pitch; 0 V is middle C (C4) |
   | Channel 1 **TRG** | ADSR, retrigger input | A pulse for every note, so repeated notes restart |
   | Channel 2 **VAL** | ADSR, gate input | 10 V while a note sounds, otherwise 0 V |

   Then connect the VCO to the VCA, the ADSR's output to the VCA's level input, and the VCA to the audio module. Channel 3 **VAL** carries the note's gain, 0 to 10 V, for a second VCA if you want it.

3. In SuperCollider, run this block. Rack makes the sound, so the audio server is not needed.

   ```supercollider
   (
   ~rack = NetAddr("127.0.0.1", 7001);

   OSCdef(\snrNote, { |msg|
       ~rack.sendMsg("/ch/3", (msg[3] * 10.0).clip(0.0, 10.0));
       ~rack.sendMsg("/ch/2", 10.0);
       ~rack.sendMsg("/ch/1", (msg[2] / 261.6256).log2);
   }, '/sonarithm/v1/temperature/note');

   OSCdef(\snrOff, { ~rack.sendMsg("/ch/2", 0.0) }, '/sonarithm/v1/temperature/off');
   OSCdef(\snrTransport, { ~rack.sendMsg("/ch/2", 0.0) }, '/sonarithm/v1/transport');
   )
   ```

4. Play the example.

   ```bash
   sonarithm play examples/specs/ds-001-temperature.spec.json --osc 127.0.0.1:57120 --backend null
   ```

This recipe plays one note at a time.

**Without the bridge,** cvOSCcv can listen to `/sonarithm/v1/temperature/note` directly. It puts each argument on its own channel of a polyphonic cable: slot, Hz, gain, pan, duration. The voltages are limited to ±10 V, so set a conversion under **ADV** (for example OSC 0 to 10000 to 0 to 10 V, which makes 440 Hz 0.44 V). You still need a module that turns Hz into volts per octave.

**OSC'elot does not fit.** It maps parameters, and accepts only addresses that end in `/fader`, `/encoder` or `/button`, with an ID and one value ([its manual](https://github.com/The-Modular-Mind/oscelot/blob/HEAD/docs/Oscelot.md)).

## DAWs

We have no OSC recipe for a DAW. In REAPER, OSC messages can trigger actions and move effect parameters ([its OSC page](https://www.reaper.fm/sdk/osc/osc.php)). That page does not describe playing notes from OSC. We have not checked other DAWs: `TODO(verify)`.

To send notes to a DAW, use live MIDI instead. `sonarithm devices --midi` lists the ports, and `--midi-out` with a port's name or number sends to it. Each sounding note gets its own MIDI channel, so pitch bend keeps pitches between the keys.

## Screen readers

We have not tested any of these programs with a screen reader, so this section makes no claim about them: `TODO(verify)`. What follows from the recipes themselves:

- The SuperCollider recipe is text only: code to run, and text output to read.
- The Pure Data patch can be written and changed as a text file. Opening it and turning audio on use Pure Data's own window.
- The VCV Rack recipe needs modules placed and cables connected in Rack's window. The bridge keeps the setup there short, but does not remove it.

## Record of runs

A recipe is done when someone has followed it once, from the first step to the last, and written the result here (C04-T08's acceptance criterion).

| Recipe | Date | System and versions | Screen reader | Result |
|---|---|---|---|---|
| Check that messages arrive | Not yet run | | | |
| SuperCollider | Not yet run | | | |
| Pure Data | Not yet run | | | |
| VCV Rack | Not yet run | | | |
