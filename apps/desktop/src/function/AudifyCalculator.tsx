// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type {
  Client,
  DatasetSummary,
  PatchOp as IpcPatchOp,
  ReplyFor,
} from "@sonarithm/ipc";
import { IpcFailure } from "@sonarithm/ipc";
import type { NumberArg } from "@sonarithm/i18n";
import { Button, NumberField, Option, Select } from "@sonarithm/ui";
import type { RefObject } from "react";
import { useEffect, useId, useMemo, useRef, useState } from "react";

import type { Announcer } from "../announcer/announcer.ts";
import { useLocalizer } from "../i18n.ts";
import type { Json } from "../inspector/model.ts";
import { shownNumber } from "../number-text.ts";
import { focusIfLost } from "../project/focus.ts";
import { lengthText } from "../quick/speech.ts";
import { useSpecContext, useSpecSnapshot } from "../spec/context.ts";
import { modeOf } from "../spec/mode.tsx";
import { audifySpec, audifyTracks, kPatch } from "./apply.ts";
import styles from "./function.module.css";
import {
  audifySummary,
  bandState,
  rowsDoNotFit,
  significant,
  VERY_SHORT,
} from "./readout.ts";

type Readout = ReplyFor<"audify_calculate">;

/** What the app core answered for the dataset `of`: one of the three. */
interface Answer {
  readonly of: string;
  readonly readout?: Readout;
  /** The rows of the data do not fit an audification at any k of the app's own (F-258). */
  readonly unfit?: string;
  readonly failure?: string;
}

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
 * "Make an audification" (F-324) is there while the session spec has no audification track
 * that reads this dataset: it sets the spec of one at the readout's k, as one undoable edit,
 * and compiles it, like "Make the sound". It is described by what it will do: that it replaces
 * the project's spec, changes the mode, or ends the listening. When no sound can be made, the
 * edit is taken back and the reason is shown and said.
 *
 * Apply (C03-T08c) takes its place once there is such a track. It writes the readout's k to
 * the track as one undoable `spec_apply` edit through the spec store, so the spec editor, undo
 * and the readout agree, and compiles the spec, so that the track plays at the k that is said.
 * While a live stream is heard it does not compile, which would end that. With several such
 * tracks a Track select picks one. A k that will not compile has neither button, and visible
 * text says why, never colour or a tooltip alone.
 */
export function AudifyCalculator({
  client,
  dataset: { id: dataset, name },
  announcer,
  listening,
  heading,
  onMade,
}: {
  readonly client: Client;
  readonly dataset: Pick<DatasetSummary, "id" | "name">;
  readonly announcer: Announcer;
  /** Whether a live stream is heard now. */
  readonly listening: boolean;
  /** The heading of the calculator: it has the focus when a button that had it is gone. */
  readonly heading: RefObject<HTMLElement | null>;
  /** An audification was made: its button goes away. */
  readonly onMade: () => void;
}) {
  const t = useLocalizer();
  // The k that was typed or chosen for each dataset. It belongs to that series: another one
  // has its own k, and this one is there again with its data (F-326).
  const [typed, setTyped] = useState<Readonly<Record<string, number>>>({});
  const k = typed[dataset] ?? Number.NaN;
  // What the app core said, and of which dataset: of another one it says nothing.
  const [answer, setAnswer] = useState<Answer | null>(null);
  const said = answer?.of === dataset ? answer : null;
  const readout = said?.readout ?? null;
  const failure = said?.failure ?? null;
  const unfit = said?.unfit ?? null;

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
          setAnswer({ of: dataset, readout: reply });
        },
        (error: unknown) => {
          if (!live) return;
          const text = error instanceof Error ? error.message : String(error);
          setAnswer({
            of: dataset,
            ...(rowsDoNotFit(error, k) ? { unfit: text } : { failure: text }),
          });
        },
      );
    return () => {
      live = false;
    };
  }, [client, dataset, k]);

  // Set when the listener commits a k (the field commits on Enter or leaving it, not per
  // keystroke, and the seismic button commits at once), so the readout that k produces is
  // summarised once, politely; the first readout, for the default k, is not (#498 review).
  const summarise = useRef<string | null>(null);
  const commit = (next: number) => {
    summarise.current = dataset;
    setTyped((all) => ({ ...all, [dataset]: next }));
  };
  // The field says that its k was typed. Not while the focus is in it: some screen readers
  // read a focused field's description again when it changes, over the summary of the k.
  const isTyped = Number.isFinite(k);
  const [entered, setEntered] = useState<{ readonly typed: boolean } | null>(
    null,
  );
  useEffect(() => {
    if (readout === null || summarise.current !== dataset) return;
    summarise.current = null;
    const summary = audifySummary(readout);
    announcer.announce({
      text: t.format(summary.id, summary.args),
      assertive: false,
    });
  }, [readout, dataset, announcer, t]);

  useEffect(() => {
    if (unfit === null || summarise.current !== dataset) return;
    summarise.current = null;
    announcer.announce({ text: unfit, assertive: false });
  }, [unfit, dataset, announcer]);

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
  // One press at a time; no button is disabled under the focus.
  const busy = useRef(false);

  // Why no audification could be made: about the data and k it was tried with.
  const [refusal, setRefusal] = useState<{
    readonly of: Readout;
    readonly text: string;
  } | null>(null);
  const makeSummary = useId();
  const root = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  // Whether the focus was here last, but for dialogs: one that opens another file gives the
  // focus back to where it was.
  const here = useRef(false);
  useEffect(() => {
    const follow = ({ target }: FocusEvent) => {
      if (
        target instanceof Element &&
        target.closest('[role="dialog"], [role="alertdialog"]') === null
      ) {
        here.current = root.current?.contains(target) === true;
      }
    };
    document.addEventListener("focusin", follow);
    return () => {
      document.removeEventListener("focusin", follow);
    };
  }, []);
  // While the audification is tried, its spec is the session's already. The button stays with
  // what it said until that is settled, so it keeps the focus when the edit is taken back.
  const [trying, setTrying] = useState<{ readonly over: string | null } | null>(
    null,
  );
  const replaced = trying === null ? snapshot.text : trying.over;
  const mode = modeOf(replaced);
  // One button at most: it makes an audification, or applies k to one that is there.
  const does =
    readout === null || state === "blocked"
      ? "nothing"
      : track === null || trying !== null
        ? "make"
        : "apply";
  // With other data, or after an undo, the button that has the focus can go away. The focus
  // goes on to the one in its place, or to the heading, never to the page (F-329). After an
  // audification was made it goes to Play instead, which is `onMade`'s business.
  const offered = useRef({ dataset, does });
  const made = useRef<string | null>(null);
  useEffect(() => {
    const before = offered.current;
    offered.current = { dataset, does };
    if (before.dataset === dataset && before.does === does) return;
    const toPlay = made.current === dataset && does === "apply";
    made.current = null;
    if (here.current && !toPlay) {
      focusIfLost(() => button.current ?? heading.current);
    }
  }, [dataset, does, heading]);
  const make = async () => {
    if (spec === null || readout === null || busy.current) return;
    busy.current = true;
    setRefusal(null);
    setTrying({ over: replaced });
    const outcome = await spec.store.make(
      audifySpec({ id: dataset, name }, readout.k),
    );
    let ended = false;
    if (outcome.kind === "failed" && listening) {
      // The app core stops listening for the compile of any other spec, whether that makes a
      // sound or not.
      ended = await client.call({ command: "transport_state" }).then(
        ({ live }) => !live,
        () => false,
      );
    }
    busy.current = false;
    setTrying(null);
    if (outcome.kind === "failed") {
      const text = t.format(
        ended ? "ui-quick-failed-ended" : "ui-quick-failed",
        { cause: outcome.cause, restored: outcome.restored ? "yes" : "no" },
      );
      setRefusal({ of: readout, text });
      announcer.announce({ text, assertive: false, error: true });
      return;
    }
    made.current = dataset;
    onMade();
    const ready = t.format("ui-audify-made", {
      field: readout.series,
      duration: lengthText(t, outcome.report.score?.durationS ?? 0),
      replaces: replaced === null ? "no" : "yes",
    });
    announcer.announce({
      text: readout.codes.includes(VERY_SHORT)
        ? `${ready} ${t.format("ui-audify-short")}`
        : ready,
      assertive: false,
    });
  };

  /** Compiles the spec with its new k and says what came of it. */
  const hear = async (track: string, k: NumberArg) => {
    const before = await client
      .call({ command: "transport_state" })
      .catch(() => null);
    if (before?.live === true) {
      announcer.announce({
        text: t.format("ui-audify-set", { track, k }),
        assertive: false,
      });
      return;
    }
    const again = await spec?.store.compileAgain();
    if (again === null || again === undefined) return;
    if (again.kind === "compiled" && again.report.ok) {
      const applied = t.format("ui-audify-applied", { track, k });
      announcer.announce({
        text:
          before?.status === "playing"
            ? `${applied} ${t.format("ui-recompile-paused-change")}`
            : applied,
        assertive: false,
      });
      return;
    }
    const cause =
      again.kind === "failed"
        ? again.error.message
        : (again.report.diagnostics.find((d) => d.severity === "error")
            ?.message ?? "");
    announcer.announce({
      text: t.format("ui-audify-set-not-compiled", { track, k, cause }),
      assertive: false,
      error: true,
    });
  };
  const apply = () => {
    if (spec === null || track === null || readout === null || busy.current) {
      return;
    }
    busy.current = true;
    const patch = kPatch(session, track.index, readout.k).map(
      (op) => ({ ...op }) as IpcPatchOp,
    );
    spec.store
      .patch(patch, t.format("ui-audify-apply-edit", { track: track.id }))
      .then(
        () => hear(track.id, shownNumber(readout.k)),
        (error: unknown) => {
          announcer.announce({
            text: t.format("ui-audify-apply-refused", {
              detail:
                error instanceof IpcFailure ? error.message : String(error),
            }),
            assertive: true,
          });
        },
      )
      .finally(() => {
        busy.current = false;
      });
  };

  const hertz = ([low, high]: readonly [number, number]) =>
    t.format("ui-audify-hertz-range", {
      low: significant(low),
      high: significant(high),
    });

  return (
    <div ref={root} className={styles.calculator}>
      <div className={styles.row}>
        <NumberField
          label={t.format("ui-audify-k")}
          description={t.format(
            (entered?.typed ?? isTyped)
              ? "ui-audify-k-hint-typed"
              : "ui-audify-k-hint",
          )}
          value={isTyped ? k : (readout?.k ?? Number.NaN)}
          minValue={K_RANGE.min}
          maxValue={K_RANGE.max}
          onChange={commit}
          onFocus={() => {
            setEntered({ typed: isTyped });
          }}
          onBlur={() => {
            setEntered(null);
          }}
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
          {does === "nothing" ? (
            <p className={styles.note}>{t.format("ui-audify-apply-blocked")}</p>
          ) : does === "make" || track === null ? (
            <>
              <p id={makeSummary} className={styles.note}>
                {t.format("ui-audify-make-summary", {
                  field: readout.series,
                  k: shownNumber(readout.k),
                  replaces: replaced === null ? "no" : "yes",
                })}
                {listening && ` ${t.format("ui-quick-ends-listening")}`}
                {mode !== null &&
                  mode !== "analysis" &&
                  ` ${t.format("ui-quick-mode", { mode })}`}
              </p>
              {refusal?.of === readout && (
                <p className={styles.failure} data-audify-refused="">
                  {refusal.text}
                </p>
              )}
              <div className={styles.row}>
                <Button
                  ref={button}
                  aria-describedby={makeSummary}
                  onPress={() => {
                    void make();
                  }}
                >
                  {t.format("ui-audify-make")}
                </Button>
              </div>
            </>
          ) : (
            <div className={styles.row}>
              {tracks.length > 1 && (
                <Select
                  label={t.format("ui-audify-apply-track")}
                  value={track.id}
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
              <Button ref={button} onPress={apply}>
                {tracks.length > 1
                  ? t.format("ui-audify-apply")
                  : t.format("ui-audify-apply-to", { track: track.id })}
              </Button>
            </div>
          )}
        </>
      )}
    </div>
  );
}
