// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Client, PatchOp as IpcPatchOp, ReplyFor } from "@sonarithm/ipc";
import { IpcFailure } from "@sonarithm/ipc";
import { Button, NumberField, Option, Select } from "@sonarithm/ui";
import { useEffect, useMemo, useRef, useState } from "react";

import type { Announcer } from "../announcer/announcer.ts";
import { useLocalizer } from "../i18n.ts";
import type { Json } from "../inspector/model.ts";
import { useSpecContext, useSpecSnapshot } from "../spec/context.ts";
import { audifyTracks, kPatch } from "./apply.ts";
import styles from "./function.module.css";
import {
  audifySummary,
  bandState,
  rowsDoNotFit,
  significant,
  VERY_SHORT,
} from "./readout.ts";

type Readout = ReplyFor<"audify_calculate">;

/** Dombois's seismic speed-up (SDR-31): CURVASONA's `SEISMIC_K`. */
export const SEISMIC_K = 2200;

/** The speed-up range the `audify` encoder accepts (`SNR-ENG-463` outside it). */
const K_RANGE = { min: 0.001, max: 10_000_000_000 } as const;

/**
 * The audification calculator (C03-T08b; SDR-31): for the dataset's series at speed-up k,
 * how long it plays and the band it sounds in, from the app core's `audify_calculate`, which
 * uses the `audify` encoder's own grid, so the readout and a compile agree. Leaving k empty
 * uses the app core's default (SDR-44). When the whole band is outside hearing
 * (`SNR-ENG-462`), the readout is an error, "will not compile", with its reason, and is
 * announced: a compile of such a track refuses it. When k is empty and the data's rows are
 * too far apart to be audified, or too close together, a note says that instead of a readout
 * (F-258); it is announced only when the listener emptied the field. A sound so short that it
 * may be heard as a click has a note beside its duration, which the summary of a committed k
 * says too (RFC-0007 amendment 4).
 *
 * Apply (C03-T08c) writes the readout's k to an audification track of the session spec
 * that reads this dataset, as one undoable `spec_apply` edit through the spec store, so the
 * spec editor, undo and the readout agree. With several such tracks a Track select picks
 * one. When it cannot apply (no such track, or a k that will not compile) it says why in
 * visible text, never by colour or a tooltip alone.
 */
export function AudifyCalculator({
  client,
  dataset,
  announcer,
}: {
  readonly client: Client;
  readonly dataset: string;
  readonly announcer: Announcer;
}) {
  const t = useLocalizer();
  const [k, setK] = useState(Number.NaN);
  const [readout, setReadout] = useState<Readout | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const [unfit, setUnfit] = useState<string | null>(null);

  useEffect(() => {
    let live = true;
    client
      .call({
        command: "audify_calculate",
        args: {
          dataset,
          time: null,
          k: Number.isFinite(k) ? k : null,
          topHz: null,
        },
      })
      .then(
        (reply) => {
          if (!live) return;
          setReadout(reply);
          setFailure(null);
          setUnfit(null);
        },
        (error: unknown) => {
          if (!live) return;
          setReadout(null);
          const text = error instanceof Error ? error.message : String(error);
          const rows = rowsDoNotFit(error, k);
          setUnfit(rows ? text : null);
          setFailure(rows ? null : text);
        },
      );
    return () => {
      live = false;
    };
  }, [client, dataset, k]);

  // Set when the listener commits a k (the field commits on Enter or leaving it, not per
  // keystroke, and the seismic button commits at once), so the readout that k produces is
  // summarised once, politely; the first readout, for the default k, is not (#498 review).
  const summarise = useRef(false);
  const commit = (next: number) => {
    summarise.current = true;
    setK(next);
  };
  useEffect(() => {
    if (readout === null || !summarise.current) return;
    summarise.current = false;
    const summary = audifySummary(readout);
    announcer.announce({
      text: t.format(summary.id, summary.args),
      assertive: false,
    });
  }, [readout, announcer, t]);

  useEffect(() => {
    if (unfit === null || !summarise.current) return;
    summarise.current = false;
    announcer.announce({ text: unfit, assertive: false });
  }, [unfit, announcer]);

  const state = readout === null ? null : bandState(readout.codes);
  // Said once each time the readout becomes "will not compile", not on every change.
  const wasBlocked = useRef(false);
  useEffect(() => {
    const blocked = state === "blocked";
    if (blocked && !wasBlocked.current) {
      announcer.announce({
        text: t.format("ui-audify-will-not-compile"),
        assertive: false,
        error: true,
      });
    }
    wasBlocked.current = blocked;
  }, [state, announcer, t]);

  const spec = useSpecContext();
  const snapshot = useSpecSnapshot(spec?.store ?? null);
  const session = useMemo((): Json => {
    try {
      return snapshot.text === null
        ? null
        : (JSON.parse(snapshot.text) as Json);
    } catch {
      return null;
    }
  }, [snapshot.text]);
  const tracks = useMemo(
    () => audifyTracks(session, dataset),
    [session, dataset],
  );
  const [chosen, setChosen] = useState<string | null>(null);
  const track =
    tracks.find((candidate) => candidate.id === chosen) ?? tracks[0] ?? null;
  const applyNote =
    track === null
      ? t.format("ui-audify-apply-no-track")
      : state === "blocked"
        ? t.format("ui-audify-apply-blocked")
        : null;
  const apply = () => {
    if (spec === null || track === null || readout === null) return;
    const patch = kPatch(session, track.index, readout.k).map(
      (op) => ({ ...op }) as IpcPatchOp,
    );
    spec.store
      .patch(patch, t.format("ui-audify-apply-edit", { track: track.id }))
      .then(
        () => {
          announcer.announce({
            text: t.format("ui-audify-applied", {
              track: track.id,
              k: { number: readout.k, maximumFractionDigits: 3 },
            }),
            assertive: false,
          });
        },
        (error: unknown) => {
          announcer.announce({
            text: t.format("ui-audify-apply-refused", {
              detail:
                error instanceof IpcFailure ? error.message : String(error),
            }),
            assertive: true,
          });
        },
      );
  };

  const hertz = ([low, high]: readonly [number, number]) =>
    t.format("ui-audify-hertz-range", {
      low: significant(low),
      high: significant(high),
    });

  return (
    <div className={styles.calculator}>
      <div className={styles.row}>
        <NumberField
          label={t.format("ui-audify-k")}
          description={t.format("ui-audify-k-hint")}
          value={Number.isFinite(k) ? k : (readout?.k ?? Number.NaN)}
          minValue={K_RANGE.min}
          maxValue={K_RANGE.max}
          formatOptions={{ maximumFractionDigits: 3 }}
          onChange={commit}
        />
        <Button
          onPress={() => {
            commit(SEISMIC_K);
          }}
        >
          {t.format("ui-audify-seismic")}
        </Button>
      </div>
      {unfit !== null && (
        <p className={styles.note} data-audify-unfit="">
          {unfit}
        </p>
      )}
      {failure !== null && (
        <p className={styles.failure}>
          {t.format("ui-audify-unavailable", { detail: failure })}
        </p>
      )}
      {readout !== null && (
        <>
          <dl
            className={styles.readout}
            aria-label={t.format("ui-audify-readout")}
            data-state={state}
          >
            <dt>{t.format("ui-audify-duration")}</dt>
            <dd>
              {t.format("ui-audify-seconds", {
                value: { number: readout.durationS, maximumFractionDigits: 3 },
              })}
              {readout.codes.includes(VERY_SHORT) && (
                <>
                  {" "}
                  <span className={styles.note} data-audify-short="">
                    {t.format("ui-audify-short")}
                  </span>
                </>
              )}
            </dd>
            <dt>{t.format("ui-audify-band")}</dt>
            <dd>{hertz(readout.bandHz)}</dd>
            <dt>{t.format("ui-audify-audible")}</dt>
            <dd>
              {readout.audibleHz === null
                ? t.format("ui-audify-audible-none")
                : hertz(readout.audibleHz)}
            </dd>
          </dl>
          {state === "partly" && (
            <p className={styles.note}>{t.format("ui-audify-partly")}</p>
          )}
          {state === "blocked" && (
            <p className={styles.failure} data-audify-blocked="">
              {t.format("ui-audify-will-not-compile")}
            </p>
          )}
          <div className={styles.row}>
            {tracks.length > 1 && (
              <Select
                label={t.format("ui-audify-apply-track")}
                value={track?.id ?? null}
                onChange={(key) => {
                  if (key !== null) setChosen(String(key));
                }}
              >
                {tracks.map((candidate) => (
                  <Option key={candidate.id} id={candidate.id}>
                    {candidate.id}
                  </Option>
                ))}
              </Select>
            )}
            <Button isDisabled={applyNote !== null} onPress={apply}>
              {track === null || tracks.length > 1
                ? t.format("ui-audify-apply")
                : t.format("ui-audify-apply-to", { track: track.id })}
            </Button>
          </div>
          {applyNote !== null && <p className={styles.note}>{applyNote}</p>}
        </>
      )}
    </div>
  );
}
