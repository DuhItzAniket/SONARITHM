// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Localizer } from "@sonarithm/i18n";
import type { InstrumentInfo } from "@sonarithm/ipc";
import { IpcFailure } from "@sonarithm/ipc";
import { Button, Option, Select } from "@sonarithm/ui";
import type { ReactNode } from "react";
import { useEffect, useRef, useState } from "react";

import { useLocalizer } from "../i18n.ts";
import { INSTRUMENTS, instrumentName } from "../profiles/model.ts";
import type { SpecStore } from "../spec/store.ts";
import styles from "./inspector.module.css";
import type { Scales } from "./cost-text.ts";
import { costText } from "./cost-text.ts";
import type { InspectorModel, Setting, TrackModel } from "./model.ts";
import type { MusicScale, ScaleMode, Tonic } from "./scales.ts";
import { SCALE_MODES, TONICS } from "./scales.ts";

/** The options beside the modes: no scale, and one that only the spec can state. */
const NONE = "none";
const CUSTOM = "custom";

/** What an instrument sounds like, and what backs it. */
function aboutInstrument(
  t: Localizer,
  name: string,
  instruments: readonly InstrumentInfo[],
): string {
  const info = instruments.find((each) => each.name === name);
  if (info === undefined) return t.format("ui-instrument-unknown");
  if (info.kind !== "library") return t.format("ui-instrument-from-spec");
  const about = (INSTRUMENTS as readonly string[]).includes(name)
    ? [t.format(`ui-instrument-about-${name}`)]
    : [];
  return [
    ...about,
    ...(info.proposal ? [t.format("ui-instrument-proposal")] : []),
  ].join(" ");
}

/**
 * The costs of the scales on `tonic` for `track`, asked for again whenever `model`
 * changes: the pitch range, a tuning and a profile all count. While a new answer is on its
 * way the last one for the same track stays, so the options do not flicker.
 */
function useScales(
  store: SpecStore | null,
  track: string | undefined,
  tonic: Tonic,
  model: InspectorModel,
  wanted: boolean,
): Scales | null {
  const [answer, setAnswer] = useState<{
    readonly track: string;
    readonly scales: Scales;
  } | null>(null);
  useEffect(() => {
    if (store === null || track === undefined || !wanted) return;
    let current = true;
    store.scales(track, tonic).then(
      (scales) => {
        if (current) setAnswer({ track, scales });
      },
      () => {
        // A spec that does not compile has its own message; no cost is told for it.
        if (current) setAnswer(null);
      },
    );
    return () => {
      current = false;
    };
  }, [store, track, tonic, model, wanted]);
  return wanted && answer !== null && answer.track === track
    ? answer.scales
    : null;
}

/**
 * The section "Music, AXONOTE" (C04-T09; keyboard-and-navigation §5.8): the instrument of the
 * track that is chosen in Mapping, and the scale. The instrument changes no value, so it is
 * there in every mode. The scale does, so it is there in Presentation mode only (SDR-10), with
 * what it costs in words; elsewhere a sentence says so, and a button leads there.
 */
export function MusicControls({
  store,
  track,
  model,
  instruments,
  editable,
  note,
  writeInstrument,
  resetInstrument,
  writeScale,
  toPresentation,
  say,
}: {
  readonly store: SpecStore | null;
  readonly track: TrackModel | undefined;
  readonly model: InspectorModel;
  readonly instruments: readonly InstrumentInfo[];
  readonly editable: boolean;
  /** Where a setting's value comes from, in words. */
  readonly note: (setting: Setting<unknown>) => string | undefined;
  readonly writeInstrument: (name: string) => void;
  readonly resetInstrument: ReactNode;
  /** Writes the scale by its name, or takes it away with `null`. */
  readonly writeScale: (scale: string | null) => void;
  readonly toPresentation: () => void;
  readonly say: (text: string, assertive?: boolean) => void;
}) {
  const t = useLocalizer();
  const { scale } = model;
  const presentation = model.mode.value === "presentation";
  const tonic = scale?.kind === "named" ? scale.tonic : "C";
  const scales = useScales(store, track?.id, tonic, model, presentation);
  // The button that changes the mode goes away; the scale takes the focus (KB-05).
  const leading = useRef(false);
  const section = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!presentation || !leading.current) return;
    leading.current = false;
    if (document.activeElement !== document.body) return;
    section.current?.querySelector<HTMLElement>("[data-scale] button")?.focus();
  }, [presentation]);

  const hear = () => {
    if (store === null || track === undefined) return;
    store.hear(track.id).then(
      ({ reason, diagnostics }) => {
        const [first] = diagnostics;
        if (reason !== null) say(t.format("ui-instrument-silent", { reason }));
        else if (first !== undefined) say(first.message);
      },
      (error: unknown) => {
        const cause =
          error instanceof IpcFailure ? error.message : String(error);
        say(t.format("ui-instrument-failed", { cause }), true);
      },
    );
  };

  return (
    <div ref={section} className={styles.section}>
      {track !== undefined && (
        <>
          <div className={styles.row}>
            <Select
              label={
                model.tracks.length > 1
                  ? t.format("ui-instrument-of", { track: track.id })
                  : t.format("ui-instrument")
              }
              value={track.instrument.value}
              isDisabled={!editable}
              description={[
                aboutInstrument(t, track.instrument.value, instruments),
                note(track.instrument),
              ]
                .filter(Boolean)
                .join(" ")}
              onChange={(key) => {
                if (key !== null && key !== track.instrument.value) {
                  writeInstrument(String(key));
                }
              }}
            >
              {[
                ...new Set([
                  ...instruments.map((each) => each.name),
                  // One that does not exist stays to be seen, though the mallet plays for it.
                  track.instrument.value,
                ]),
              ].map((name) => (
                <Option key={name} id={name}>
                  {instrumentName(t, name)}
                </Option>
              ))}
            </Select>
            {resetInstrument}
          </div>
          <div>
            <Button onPress={hear}>{t.format("ui-instrument-hear")}</Button>
          </div>
        </>
      )}
      {presentation ? (
        <ScaleControls
          scale={scale}
          scales={scales}
          ownTuning={model.ownTuning}
          editable={editable}
          writeScale={writeScale}
        />
      ) : (
        <>
          <p className={styles.note}>
            {t.format("ui-music-only-presentation", { mode: model.mode.value })}
          </p>
          {editable && (
            <div>
              <Button
                onPress={() => {
                  leading.current = true;
                  toPresentation();
                }}
              >
                {t.format("ui-music-to-presentation")}
              </Button>
            </div>
          )}
        </>
      )}
    </div>
  );
}

/** The scale, and the note it starts on while there is one. */
function ScaleControls({
  scale,
  scales,
  ownTuning,
  editable,
  writeScale,
}: {
  readonly scale: MusicScale | null;
  readonly scales: Scales | null;
  readonly ownTuning: boolean;
  readonly editable: boolean;
  readonly writeScale: (scale: string | null) => void;
}) {
  const t = useLocalizer();
  const chosen =
    scale === null ? NONE : scale.kind === "custom" ? CUSTOM : scale.mode;
  const optionText = (mode: ScaleMode) => {
    const name = t.format(`ui-music-scale-${mode.replaceAll(" ", "-")}`);
    const cost = scales?.scales.find((each) => each.name === mode);
    return cost === undefined
      ? name
      : t.format("ui-music-scale-option", {
          name,
          pitches: { number: cost.pitches },
        });
  };
  const about =
    scale === null ? t.format("ui-music-scale-none-note") : costText(t, scales);
  return (
    <>
      <div data-scale>
        <Select
          label={t.format("ui-music-scale")}
          value={chosen}
          isDisabled={!editable}
          {...(about === undefined ? {} : { description: about })}
          onChange={(key) => {
            if (key === null || key === chosen || key === CUSTOM) return;
            const tonic = scale?.kind === "named" ? scale.tonic : "C";
            writeScale(key === NONE ? null : `${tonic} ${String(key)}`);
          }}
        >
          <Option id={NONE}>{t.format("ui-music-scale-none")}</Option>
          {SCALE_MODES.map((mode) => (
            <Option key={mode} id={mode}>
              {optionText(mode)}
            </Option>
          ))}
          {chosen === CUSTOM && (
            <Option id={CUSTOM}>{t.format("ui-music-scale-custom")}</Option>
          )}
        </Select>
      </div>
      {scale?.kind === "named" && (
        <>
          <Select
            label={t.format("ui-music-tonic")}
            value={scale.tonic}
            isDisabled={!editable}
            onChange={(key) => {
              if (key !== null && key !== scale.tonic) {
                writeScale(`${String(key)} ${scale.mode}`);
              }
            }}
          >
            {TONICS.map((tonic) => (
              <Option key={tonic} id={tonic}>
                {tonic.endsWith("#")
                  ? t.format("ui-music-tonic-black", {
                      sharp: tonic.charAt(0),
                      flat: above(tonic).charAt(0),
                    })
                  : tonic}
              </Option>
            ))}
          </Select>
          <p className={styles.note}>
            {t.format("ui-music-tuning", {
              kind: ownTuning ? "custom" : "equal",
            })}
          </p>
        </>
      )}
    </>
  );
}

/** The note after `tonic`. */
function above(tonic: Tonic): Tonic {
  return TONICS[(TONICS.indexOf(tonic) + 1) % 12] ?? tonic;
}
