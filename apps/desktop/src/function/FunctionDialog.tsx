// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Client, DatasetSummary, FunctionInfo } from "@sonarithm/ipc";
import {
  Button,
  DialogActions,
  ModalDialog,
  NumberField,
  TextField,
} from "@sonarithm/ui";
import { useEffect, useRef, useState } from "react";

import type { Announcer } from "../announcer/announcer.ts";
import { useLocalizer } from "../i18n.ts";
import styles from "./function.module.css";
import { expressionReason } from "./readout.ts";
import type { Reason } from "./readout.ts";

/** A function the app core opened as a dataset (`function_open`). */
export interface OpenedFunction {
  readonly dataset: DatasetSummary;
  readonly info: FunctionInfo;
}

/** How the expression reads, from `function_check`. */
type Check =
  | { readonly ok: true; readonly canonical: string }
  | { readonly ok: false; readonly reason: Reason };

/** Asks the app core how `expr` reads. */
async function checkOf(client: Client, expr: string): Promise<Check> {
  const reply = await client.call({
    command: "function_check",
    args: { expr, variables: {} },
  });
  return reply.ok && reply.canonical !== null
    ? { ok: true, canonical: reply.canonical }
    : {
        ok: false,
        reason: expressionReason(reply.diagnostics[0]?.message, reply.span),
      };
}

/** The number fields, which must hold a finite number before Open samples anything. */
type NumberKey = "from" | "to" | "samples";

/** The pause after typing before the expression is checked, so a reader is not interrupted. */
export const CHECK_DELAY_MS = 250;

/**
 * How long Open may take before the wait is said and shown. INFER, ours: long enough that an
 * ordinary function opens without a word about it.
 */
export const COMPUTING_DELAY_MS = 1000;

/** The sample count limits of a function source (ADR-0028). */
const SAMPLES = { min: 2, max: 100_000, default: 1000 } as const;

/**
 * "New function" (C03-T08b; ADR-0017 "Functions"): an expression in x, the x range and the
 * sample count. The expression is checked by the app core (`function_check`) after a
 * pause in typing: a reading expression shows its canonical form, one that does not is
 * marked invalid with the reason and the character where reading stopped. The reason is
 * text beside the field and is not announced while typing; it is announced when Open is
 * pressed with it (keyboard §9). A screen reader reads the focused field's description and
 * its invalid mark again when they change, so with speech off the check stays beside the
 * field, unlinked, until Open refuses the expression (keyboard §5.5, F-238). Open samples the function (`function_open`), closes the
 * dialog and announces what was found and the function; the focus returns to where the
 * dialog was opened from. A function that takes longer than {@link COMPUTING_DELAY_MS} is
 * said to be computed, once, and the dialog shows it until it closes.
 */
export function FunctionDialog({
  client,
  announcer,
  speech,
  isOpen,
  onClose,
  onOpened,
}: {
  readonly client: Client | null;
  readonly announcer: Announcer;
  /** Whether speech is on (T, keyboard §5.5). */
  readonly speech: boolean;
  readonly isOpen: boolean;
  readonly onClose: () => void;
  readonly onOpened: (opened: OpenedFunction) => void;
}) {
  const t = useLocalizer();
  const [expr, setExpr] = useState("");
  const [from, setFrom] = useState(-10);
  const [to, setTo] = useState(10);
  const [samples, setSamples] = useState<number>(SAMPLES.default);
  // The last check and the text it was made for: a check of older text is not shown, so
  // a mark never outlives the text it describes.
  const [checked, setChecked] = useState<{
    readonly expr: string;
    readonly result: Check;
  } | null>(null);
  const check = checked?.expr === expr ? checked.result : null;
  const [failure, setFailure] = useState<string | null>(null);
  // NumberField commits a typed number during the Enter keydown that also submits the
  // form, before React renders it (as in "Go to row…").
  const latest = useRef({ from, to, samples });

  useEffect(() => {
    if (!isOpen || client === null || expr.trim() === "") {
      return;
    }
    let live = true;
    const timer = window.setTimeout(() => {
      checkOf(client, expr).then(
        (result) => {
          if (live) setChecked({ expr, result });
        },
        () => undefined,
      );
    }, CHECK_DELAY_MS);
    return () => {
      live = false;
      window.clearTimeout(timer);
    };
  }, [client, expr, isOpen]);

  const invalid = check !== null && !check.ok;
  const reasonOf = (result: Check | null) =>
    result !== null && !result.ok
      ? "text" in result.reason
        ? result.reason.text
        : t.format(result.reason.id, result.reason.args)
      : undefined;
  const reason = reasonOf(check);
  // The expression Open last refused: a failure, so it is linked with speech off too.
  const [refused, setRefused] = useState<string | null>(null);
  // The field that had the focus when Open refused what it holds. The announcer says why,
  // and some screen readers also read a focused field's description again when it changes,
  // so until the focus leaves it the reason is beside the field and only then marks and
  // describes it (08 §4, F-294).
  const focused = useRef<"expr" | NumberKey | null>(null);
  const [spoken, setSpoken] = useState<"expr" | NumberKey | null>(null);
  const follow = (key: "expr" | NumberKey) => ({
    onFocus: () => {
      focused.current = key;
    },
    onBlur: () => {
      focused.current = null;
      setSpoken(null);
    },
  });
  const linked = (speech || refused === expr) && spoken !== "expr";
  const readsAs =
    check?.ok === true
      ? t.format("ui-function-reads-as", { text: check.canonical })
      : undefined;
  // The number fields Open found empty: each says so in words until it is edited.
  const [missing, setMissing] = useState<ReadonlySet<NumberKey>>(new Set());
  const names: Record<NumberKey, string> = {
    from: t.format("ui-function-from"),
    to: t.format("ui-function-to"),
    samples: t.format("ui-function-samples"),
  };
  const neededText = (key: NumberKey) =>
    t.format("ui-function-number-needed", { name: names[key] });
  const needed = (key: NumberKey) =>
    missing.has(key) && spoken !== key
      ? { isInvalid: true, errorMessage: neededText(key) }
      : {};
  const edited = (key: NumberKey) => {
    if (missing.has(key)) {
      const rest = new Set(missing);
      rest.delete(key);
      setMissing(rest);
    }
  };

  // The Open under way, for as long as its dialog is there: a press meanwhile does nothing,
  // and nothing is opened for someone who has closed the dialog or typed on.
  const opening = useRef<symbol | null>(null);
  const typed = useRef(expr);
  // The Open that is taking long, for the dialog to show it.
  const [computing, setComputing] = useState<symbol | null>(null);
  const open = async (close: () => void) => {
    if (client === null || opening.current !== null) return;
    const mine = Symbol("open");
    opening.current = mine;
    try {
      await openNow(client, close, mine);
    } finally {
      if (opening.current === mine) opening.current = null;
    }
  };
  const openNow = async (client: Client, close: () => void, mine: symbol) => {
    /** Whether the dialog has been closed since. */
    const gone = () => opening.current !== mine;
    // A new try: the last one's failure is over, and the same one again is said again.
    setFailure(null);
    // From the press on, for the check waits too while the app core computes something else.
    const wait = { opens: false, said: false };
    const slow = window.setTimeout(() => {
      // Once it opens, it does so whether or not the dialog is still there. Before that,
      // closing the dialog or typing on stops it.
      if (!wait.opens && (gone() || typed.current !== expr)) return;
      wait.said = true;
      if (!gone()) setComputing(mine);
      announcer.announce({
        text: t.format("ui-function-computing"),
        assertive: false,
      });
    }, COMPUTING_DELAY_MS);
    const over = () => {
      window.clearTimeout(slow);
      setComputing((shown) => (shown === mine ? null : shown));
    };
    // Enter can come before the check of what was typed last. The check is asked for now, so
    // that its reason comes by the same route, not in an alert and then in the description.
    let result = check;
    if (result === null && expr.trim() !== "") {
      result = await checkOf(client, expr).catch(() => null);
      if (gone() || typed.current !== expr) {
        over();
        return;
      }
      if (result !== null) setChecked({ expr, result });
    }
    const why = reasonOf(result);
    if (why !== undefined) {
      over();
      setRefused(expr);
      // With speech on, a check that came first is the field's description already.
      setSpoken(
        focused.current === "expr" && (check === null || !speech)
          ? "expr"
          : null,
      );
      announcer.announce({ text: why, assertive: false, error: true });
      return;
    }
    const { from: min, to: max, samples: count } = latest.current;
    // A cleared number field holds NaN, which would reach the app core as `null`.
    const empty = (["from", "to", "samples"] as const).filter(
      (key) => !Number.isFinite({ from: min, to: max, samples: count }[key]),
    );
    if (empty.length > 0) {
      over();
      setMissing(new Set(empty));
      // Only this one's reason is said; another empty field gets its own as before.
      const first = empty[0] ?? "from";
      setSpoken(focused.current === first ? first : null);
      announcer.announce({
        text: neededText(first),
        assertive: false,
        error: true,
      });
      return;
    }
    wait.opens = true;
    try {
      const reply = await client.call({
        command: "function_open",
        args: {
          expr,
          domain: [min, max],
          samples: count,
          step: null,
          variables: {},
          name: null,
        },
      });
      // The app core cannot take an Open back, so one that was closed meanwhile is still
      // shown and said, without closing a dialog that was opened since.
      if (!gone()) {
        setFailure(null);
        close();
      }
      announcer.announce({ text: reply.function.spoken, assertive: false });
      onOpened({ dataset: reply.dataset, info: reply.function });
    } catch (error: unknown) {
      const text = error instanceof Error ? error.message : String(error);
      if (!gone()) setFailure(text);
      // The dialog that would show it is closed, but its function was said to be computed.
      else if (wait.said)
        announcer.announce({ text, assertive: false, error: true });
    } finally {
      over();
    }
  };

  return (
    <ModalDialog
      title={t.format("ui-function-new")}
      isOpen={isOpen}
      onOpenChange={(next) => {
        if (!next) {
          setFailure(null);
          // A field that goes away with the dialog is not told that it loses the focus.
          focused.current = null;
          setSpoken(null);
          opening.current = null;
          setComputing(null);
          onClose();
        }
      }}
    >
      {(close) => (
        <form
          className={styles.form}
          onSubmit={(event) => {
            event.preventDefault();
            void open(close);
          }}
        >
          <TextField
            label={t.format("ui-function-expression")}
            description={
              (linked ? readsAs : undefined) ??
              t.format("ui-function-expression-hint")
            }
            value={expr}
            onChange={(next) => {
              // An earlier Open's failure no longer describes what is typed (#498 review).
              setFailure(null);
              setSpoken(null);
              typed.current = next;
              setExpr(next);
            }}
            {...follow("expr")}
            isInvalid={linked && invalid}
            // The app core judges the expression; the browser's own validation would
            // stop Enter from reaching the form, so the reason could not be announced.
            validationBehavior="aria"
            {...(linked && reason !== undefined
              ? { errorMessage: reason }
              : {})}
            // The dialog exists to type an expression; focus starts in its field (APG
            // Dialog: focus moves to the first field the user acts on).
            // eslint-disable-next-line jsx-a11y/no-autofocus -- see above
            autoFocus
            spellCheck="false"
            autoComplete="off"
          />
          {!linked && reason !== undefined && (
            <p className={styles.failure}>{reason}</p>
          )}
          {!linked && readsAs !== undefined && (
            <p className={styles.note}>{readsAs}</p>
          )}
          <div className={styles.row}>
            <NumberField
              label={t.format("ui-function-from")}
              description={t.format("ui-function-domain-hint")}
              value={from}
              validationBehavior="aria"
              {...needed("from")}
              {...follow("from")}
              onChange={(next) => {
                setFailure(null);
                latest.current = { ...latest.current, from: next };
                setFrom(next);
                edited("from");
              }}
            />
            <NumberField
              label={t.format("ui-function-to")}
              value={to}
              validationBehavior="aria"
              {...needed("to")}
              {...follow("to")}
              onChange={(next) => {
                setFailure(null);
                latest.current = { ...latest.current, to: next };
                setTo(next);
                edited("to");
              }}
            />
          </div>
          <NumberField
            label={t.format("ui-function-samples")}
            value={samples}
            minValue={SAMPLES.min}
            maxValue={SAMPLES.max}
            step={1}
            validationBehavior="aria"
            {...needed("samples")}
            {...follow("samples")}
            onChange={(next) => {
              setFailure(null);
              latest.current = { ...latest.current, samples: next };
              setSamples(next);
              edited("samples");
            }}
          />
          {spoken !== null && spoken !== "expr" && missing.has(spoken) && (
            <p className={styles.failure}>{neededText(spoken)}</p>
          )}
          {failure !== null && (
            <p role="alert" className={styles.failure}>
              {failure}
            </p>
          )}
          {/* The announcer says it, so it is no live region of its own (F-294). */}
          {computing !== null && (
            <p className={styles.note}>{t.format("ui-function-computing")}</p>
          )}
          <DialogActions>
            <Button onPress={close}>{t.format("ui-cancel")}</Button>
            <Button type="submit">{t.format("ui-function-open")}</Button>
          </DialogActions>
        </form>
      )}
    </ModalDialog>
  );
}
