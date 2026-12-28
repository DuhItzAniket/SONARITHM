// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Client } from "@sonarithm/ipc";
import {
  Button,
  DialogActions,
  ModalDialog,
  Option,
  ProgressBar,
  Select,
  Switch,
} from "@sonarithm/ui";
import { useEffect, useId, useRef } from "react";
import type { Key } from "react-aria-components";
import { flushSync } from "react-dom";

import type { RoutedAnnouncer } from "../announcer/announcer.ts";
import { useLocalizer } from "../i18n.ts";
import styles from "./export.module.css";
import { doneSpeech, resultSpeech } from "./speech.ts";
import { suggestedStem, useExport } from "./useExport.ts";

/** The sample rates offered besides the spec's, in hertz. */
const RATES = [44_100, 48_000, 96_000] as const;
const FROM_SPEC = "spec";

/**
 * The export dialog (B05-T05; 06 §7, FR-100, FR-101), opened by `file.export` (Ctrl+E,
 * Cmd+E). It writes WAV or FLAC with the render manifest beside it, and the WebVTT cue
 * sidecar unless turned off (A11Y-24). The file comes from the OS save dialog (ADR-0033);
 * only its name is shown.
 *
 * The `export` machine mirrors the job: the dialog says the start once, shows progress as a
 * bar with its percentage in text (read on demand, never spoken step by step: A11Y-17),
 * and says the result once with its length, sample rate and loudness (T-11). What the render
 * warned about is listed under the result, and the first of it is said with it. A failure is
 * said assertively, with its cause. Closing the dialog leaves a running export to finish;
 * its result is still said.
 *
 * Focus is never lost (#505 review): the progress bar shows once a file is chosen, and
 * Export and Cancel export move the focus to it as they act, so neither keeps the focus
 * while disabled and a held Enter cannot cancel what it started. After an export, Export
 * runs again with the same file. If the app core refuses to replace an existing file the
 * save dialog did not ask about (a typed name without its extension, ADR-0033), an alert
 * dialog asks, with Cancel as the default.
 */
export function ExportDialog({
  client,
  announcer,
  isOpen,
  onOpenChange,
  suggestedName,
}: {
  readonly client: Client | null;
  readonly announcer: RoutedAnnouncer;
  readonly isOpen: boolean;
  readonly onOpenChange: (isOpen: boolean) => void;
  /** The file name the save dialog suggests, without its extension. */
  readonly suggestedName: string;
}) {
  const t = useLocalizer();
  const view = useExport(client);
  const progress = useRef<HTMLDivElement>(null);
  const chosen = useId();
  /**
   * Does what `act` does and moves the focus to the progress bar, both before the browser
   * acts on a button that is disabled under the focus. The bar shows the new state already:
   * with the focus moved first, NVDA read the old one, "Not started" or "100 %" (F-309).
   */
  const thenFocusProgress = (act: () => void) => {
    flushSync(act);
    progress.current?.focus();
  };
  const snapshot = view.snapshot;
  const state = snapshot === null ? "idle" : snapshot.value;
  const context = snapshot?.context;
  const file = context?.file ?? null;

  // Say each outcome once, as the machine reaches it.
  const said = useRef<string>("idle");
  useEffect(() => {
    if (said.current === state || context === undefined) return;
    said.current = state;
    const name = context.file?.name ?? "";
    if (state === "running") {
      announcer.announce({
        text: t.format("ui-export-started", { name }),
        assertive: false,
      });
    } else if (state === "finished" && context.result !== null) {
      announcer.announce({
        text: doneSpeech(t, context.result),
        assertive: false,
      });
    } else if (state === "failed" && context.error !== null) {
      const message =
        context.job === null ? "ui-export-refused" : "ui-export-failed";
      announcer.announce({
        text: t.format(message, { cause: context.error.message }),
        assertive: true,
      });
    } else if (state === "cancelled") {
      announcer.announce({
        text: t.format("ui-export-cancelled"),
        assertive: false,
      });
    }
  }, [state, context, announcer, t]);

  const busy =
    state === "starting" || state === "running" || state === "cancelling";
  const done =
    state === "finished" || state === "failed" || state === "cancelled";
  const percent = Math.round((context?.progress ?? 0) * 100);

  return (
    <ModalDialog
      title={t.format("ui-export-title")}
      isOpen={isOpen}
      onOpenChange={onOpenChange}
    >
      {(close) => (
        <div className={styles.form}>
          <Select
            label={t.format("ui-export-format")}
            // Focus starts on the first control (APG Dialog).
            // eslint-disable-next-line jsx-a11y/no-autofocus -- see above
            autoFocus
            value={context?.options.format ?? "wav"}
            isDisabled={busy}
            onChange={(key: Key | null) => {
              if (key === "wav" || key === "flac") {
                view.setOptions({ format: key });
              }
            }}
          >
            <Option id="wav">{t.format("ui-export-wav")}</Option>
            <Option id="flac">{t.format("ui-export-flac")}</Option>
          </Select>
          <div className={styles.row}>
            <Button
              isDisabled={busy}
              // Read again when a file is chosen: its name is the answer (F-309).
              aria-describedby={chosen}
              onPress={() => {
                view.choose(
                  t.format("ui-export-title"),
                  suggestedStem(suggestedName),
                );
              }}
            >
              {t.format("ui-export-choose")}
            </Button>
            <p id={chosen} className={styles.file}>
              {file === null
                ? t.format("ui-export-no-file")
                : t.format("ui-export-file", { name: file.name })}
            </p>
          </div>
          <Select
            label={t.format("ui-export-sample-rate")}
            value={
              context?.options.sampleRate === null ||
              context?.options.sampleRate === undefined
                ? FROM_SPEC
                : String(context.options.sampleRate)
            }
            isDisabled={busy}
            onChange={(key: Key | null) => {
              if (key === null) return;
              view.setOptions({
                sampleRate: key === FROM_SPEC ? null : Number(key),
              });
            }}
          >
            <Option id={FROM_SPEC}>{t.format("ui-export-rate-spec")}</Option>
            {RATES.map((rate) => (
              <Option key={rate} id={String(rate)}>
                {t.format("unit-kilohertz", {
                  style: "symbol",
                  value: { number: rate / 1000, maximumFractionDigits: 1 },
                })}
              </Option>
            ))}
          </Select>
          <Switch
            isSelected={context?.options.cues ?? true}
            isDisabled={busy}
            description={t.format("ui-export-cues-note")}
            onChange={(cues) => {
              view.setOptions({ cues });
            }}
          >
            {t.format("ui-export-cues")}
          </Switch>
          <Switch
            isSelected={context?.options.preserveLevel ?? false}
            isDisabled={busy}
            description={t.format("ui-export-level-note")}
            onChange={(preserveLevel) => {
              view.setOptions({ preserveLevel });
            }}
          >
            {t.format("ui-export-level")}
          </Switch>
          {file !== null && (
            <ProgressBar
              ref={progress}
              focusable
              label={t.format("ui-export-progress", { name: file.name })}
              value={busy || done ? percent : 0}
              valueText={
                busy || done
                  ? t.format("unit-percent", {
                      style: "symbol",
                      value: { number: percent },
                    })
                  : t.format("ui-export-not-started")
              }
            />
          )}
          {state === "finished" && context?.result != null && (
            <>
              <p className={styles.result}>{resultSpeech(t, context.result)}</p>
              {context.result.diagnostics.length > 0 && (
                <ul className={styles.warnings}>
                  {context.result.diagnostics.map((warning, index) => (
                    // The list never changes, and two warnings can have the same code.
                    <li key={index}>
                      {t.format("ui-export-warning", {
                        message: warning.message,
                      })}
                    </li>
                  ))}
                </ul>
              )}
            </>
          )}
          {state === "failed" && context?.error != null && (
            // Not an alert: the announcer already says it, once (assertive).
            <p className={styles.error}>
              {t.format(
                context.job === null ? "ui-export-refused" : "ui-export-failed",
                { cause: context.error.message },
              )}
            </p>
          )}
          {state === "cancelled" && (
            <p className={styles.result}>{t.format("ui-export-cancelled")}</p>
          )}
          <DialogActions>
            <Button
              isDisabled={state !== "running"}
              onPress={() => {
                thenFocusProgress(view.cancel);
              }}
            >
              {t.format("ui-export-cancel")}
            </Button>
            <Button
              isDisabled={file === null || busy || state === "confirming"}
              onPress={() => {
                thenFocusProgress(view.start);
              }}
            >
              {t.format("ui-export-start")}
            </Button>
            <Button onPress={close}>{t.format("ui-close")}</Button>
          </DialogActions>
          <ModalDialog
            role="alertdialog"
            title={t.format("ui-export-exists", { name: file?.name ?? "" })}
            isOpen={state === "confirming"}
            onOpenChange={(open) => {
              if (!open) view.keep();
            }}
          >
            {() => (
              <DialogActions>
                {/* The least destructive action takes the focus (APG Alert Dialog): Cancel
                    is the default, so Enter keeps the file. */}
                {/* eslint-disable-next-line jsx-a11y/no-autofocus -- see above */}
                <Button autoFocus onPress={view.keep}>
                  {t.format("ui-export-keep")}
                </Button>
                <Button onPress={view.replace}>
                  {t.format("ui-export-replace")}
                </Button>
              </DialogActions>
            )}
          </ModalDialog>
        </div>
      )}
    </ModalDialog>
  );
}
