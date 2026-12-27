// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Client, DatasetSummary, FunctionInfo } from "@sonarithm/ipc";
import {
  Button,
  DialogActions,
  ModalDialog,
  NumberField,
  Option,
  Select,
  TextField,
} from "@sonarithm/ui";
import { useEffect, useMemo, useRef, useState } from "react";
import { flushSync } from "react-dom";

import type { Announcer } from "../announcer/announcer.ts";
import { useLocalizer } from "../i18n.ts";
import styles from "./function.module.css";
import { expressionReason } from "./readout.ts";
import type { Reason } from "./readout.ts";
import { MAX_VARIABLES, firstStep, namesIn, unknownName } from "./variables.ts";
import type { Unknown } from "./variables.ts";

/** A function the app core opened as a dataset (`function_open`). */
export interface OpenedFunction {
  readonly dataset: DatasetSummary;
  readonly info: FunctionInfo;
}

/** How the expression reads, from `function_check`. */
type Check =
  | { readonly ok: true; readonly canonical: string }
  | {
      readonly ok: false;
      readonly reason: Reason;
      /** The name that it stopped at, when a value for it would help. */
      readonly unknown: Unknown | null;
    };

/** Asks the app core how `expr` reads when each of `names` stands for a number. */
async function checkOf(
  client: Client,
  expr: string,
  names: readonly string[],
): Promise<Check> {
  const reply = await client.call({
    command: "function_check",
    // How an expression reads does not depend on the values, and one may be empty now.
    args: { expr, variables: Object.fromEntries(names.map((n) => [n, 1])) },
  });
  if (reply.ok && reply.canonical !== null) {
    return { ok: true, canonical: reply.canonical };
  }
  const [first] = reply.diagnostics;
  const unknown = unknownName(expr, first, reply.span);
  const place = { name: unknown?.name ?? "", at: { number: unknown?.at ?? 0 } };
  return {
    ok: false,
    unknown: names.length < MAX_VARIABLES ? unknown : null,
    reason:
      unknown === null
        ? expressionReason(first?.message, reply.span)
        : names.length < MAX_VARIABLES
          ? { id: "ui-function-unknown", args: place }
          : {
              id: "ui-function-unknown-too-many",
              args: { ...place, count: { number: MAX_VARIABLES } },
            },
  };
}

/** The number fields, which must hold a finite number before Open samples anything. */
type NumberKey = "from" | "to" | "samples" | "step" | `value ${string}`;
const valueKey = (name: string): NumberKey => `value ${name}`;

/** What the check of an expression depends on: its text and the names that have a value. */
const readingOf = (expr: string, names: readonly string[]) =>
  [expr, ...names].join("\n");

/**
 * Every digit that a number has: a number field keeps three decimals otherwise, so that
 * 0.0001 would become 0 and 3.14159 another range than the one that was typed.
 */
const ALL_DIGITS = { maximumSignificantDigits: 15 } as const;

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
 * "New function" (C03-T08b; ADR-0017 "Functions"): an expression in x, the x range, and the
 * sample count or the step. A name in the expression that the app core does not know is
 * refused with its place, and a button sets a value for it, in a field of its own; the field
 * goes with the name and comes back with it (`variables.ts`). The expression is checked by the app core (`function_check`) after a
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
  const [sampling, setSampling] = useState<"samples" | "step">("samples");
  const [step, setStep] = useState(Number.NaN);
  // Every value that was set, also of a name that is not in the expression now.
  const [values, setValues] = useState<Readonly<Record<string, number>>>({});
  const names = useMemo(() => namesIn(expr, values), [expr, values]);
  const reading = readingOf(expr, names);
  // The last check and what it was made for: a check of older text is not shown, so
  // a mark never outlives the text it describes.
  const [checked, setChecked] = useState<{
    readonly reading: string;
    readonly result: Check;
  } | null>(null);
  const check = checked?.reading === reading ? checked.result : null;
  const [failure, setFailure] = useState<string | null>(null);
  // NumberField commits a typed number during the Enter keydown that also submits the
  // form, before React renders it (as in "Go to row…").
  const latest = useRef({ from, to, samples, step, values });

  useEffect(() => {
    if (!isOpen || client === null || expr.trim() === "") {
      return;
    }
    let live = true;
    const timer = window.setTimeout(() => {
      checkOf(client, expr, names).then(
        (result) => {
          if (live) setChecked({ reading, result });
        },
        () => undefined,
      );
    }, CHECK_DELAY_MS);
    return () => {
      live = false;
      window.clearTimeout(timer);
    };
  }, [client, expr, names, reading, isOpen]);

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
  const linked = (speech || refused === reading) && spoken !== "expr";
  const readsAs =
    check?.ok === true
      ? t.format("ui-function-reads-as", { text: check.canonical })
      : undefined;
  // The number fields Open found empty: each says so in words until it is edited.
  const [missing, setMissing] = useState<ReadonlySet<NumberKey>>(new Set());
  const labelOf = (key: NumberKey): string => {
    switch (key) {
      case "from":
        return t.format("ui-function-from");
      case "to":
        return t.format("ui-function-to");
      case "samples":
        return t.format("ui-function-samples");
      case "step":
        return t.format("ui-function-step");
      default:
        return t.format("ui-function-value-of", {
          name: key.slice(valueKey("").length),
        });
    }
  };
  const neededText = (key: NumberKey) =>
    t.format("ui-function-number-needed", { name: labelOf(key) });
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

  const form = useRef<HTMLFormElement>(null);
  const setValue = (name: string, value: number) => {
    const next = { ...latest.current.values, [name]: value };
    latest.current = { ...latest.current, values: next };
    setValues(next);
  };
  const giveValue = (name: string) => {
    setFailure(null);
    // The button goes away once the name has a value, so the focus goes on to its field.
    flushSync(() => {
      // The value that it had before, when the name has been away.
      setValue(name, latest.current.values[name] ?? 1);
    });
    const input = form.current?.querySelector<HTMLInputElement>(
      `[data-name="${name}"] input`,
    );
    input?.focus();
    input?.select();
  };
  const sampleBy = (key: string | number | null) => {
    if (key !== "samples" && key !== "step") return;
    setFailure(null);
    if (key === "step" && !Number.isFinite(latest.current.step)) {
      const { from: min, to: max } = latest.current;
      const first = firstStep(min, max);
      latest.current = { ...latest.current, step: first };
      setStep(first);
    }
    setSampling(key);
  };

  // The Open under way, for as long as its dialog is there: a press meanwhile does nothing,
  // and nothing is opened for someone who has closed the dialog or typed on.
  const opening = useRef<symbol | null>(null);
  const typed = useRef(reading);
  useEffect(() => {
    typed.current = reading;
  }, [reading]);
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
      if (!wait.opens && (gone() || typed.current !== reading)) return;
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
      result = await checkOf(client, expr, names).catch(() => null);
      if (gone() || typed.current !== reading) {
        over();
        return;
      }
      if (result !== null) setChecked({ reading, result });
    }
    const why = reasonOf(result);
    if (why !== undefined) {
      over();
      setRefused(reading);
      // With speech on, a check that came first is the field's description already.
      setSpoken(
        focused.current === "expr" && (check === null || !speech)
          ? "expr"
          : null,
      );
      announcer.announce({ text: why, assertive: false, error: true });
      return;
    }
    const now = latest.current;
    const { from: min, to: max } = now;
    // A cleared number field holds NaN, which would reach the app core as `null`. In the
    // order of the dialog, so that the first one that is empty is the one that is said.
    const numbers: readonly (readonly [NumberKey, number])[] = [
      ...names.map(
        (name) => [valueKey(name), now.values[name] ?? Number.NaN] as const,
      ),
      ["from", min],
      ["to", max],
      [sampling, now[sampling]],
    ];
    const empty = numbers
      .filter(([, value]) => !Number.isFinite(value))
      .map(([key]) => key);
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
          samples: sampling === "samples" ? now.samples : null,
          step: sampling === "step" ? now.step : null,
          variables: Object.fromEntries(
            names.map((name) => [name, now.values[name] ?? Number.NaN]),
          ),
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
          ref={form}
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
              typed.current = readingOf(next, namesIn(next, values));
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
          {names.length > 0 && (
            <div className={styles.row}>
              {names.map((name) => (
                <div key={name} data-name={name}>
                  <NumberField
                    label={labelOf(valueKey(name))}
                    value={values[name] ?? Number.NaN}
                    formatOptions={ALL_DIGITS}
                    validationBehavior="aria"
                    {...needed(valueKey(name))}
                    {...follow(valueKey(name))}
                    onChange={(next) => {
                      setFailure(null);
                      setValue(name, next);
                      edited(valueKey(name));
                    }}
                  />
                </div>
              ))}
            </div>
          )}
          {check?.ok === false && check.unknown !== null && (
            <div className={styles.row}>
              <Button
                onPress={() => {
                  if (check.unknown !== null) giveValue(check.unknown.name);
                }}
              >
                {t.format("ui-function-set-value", {
                  name: check.unknown.name,
                })}
              </Button>
            </div>
          )}
          <div className={styles.row}>
            <NumberField
              label={t.format("ui-function-from")}
              formatOptions={ALL_DIGITS}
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
              formatOptions={ALL_DIGITS}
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
          <div className={styles.row}>
            <Select
              label={t.format("ui-function-sampling")}
              value={sampling}
              onChange={sampleBy}
            >
              <Option id="samples">{t.format("ui-function-by-samples")}</Option>
              <Option id="step">{t.format("ui-function-by-step")}</Option>
            </Select>
            {sampling === "samples" ? (
              <NumberField
                // Two fields, not one that changes: React Aria links a hint only to a field
                // that had it from the start.
                key="samples"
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
            ) : (
              <NumberField
                key="step"
                label={t.format("ui-function-step")}
                description={t.format("ui-function-step-hint")}
                formatOptions={ALL_DIGITS}
                value={step}
                validationBehavior="aria"
                {...needed("step")}
                {...follow("step")}
                onChange={(next) => {
                  setFailure(null);
                  latest.current = { ...latest.current, step: next };
                  setStep(next);
                  edited("step");
                }}
              />
            )}
          </div>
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
