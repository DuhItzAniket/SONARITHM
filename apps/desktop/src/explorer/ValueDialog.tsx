// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import {
  Button,
  DialogActions,
  ModalDialog,
  NumberField,
  TextField,
} from "@sonarithm/ui";
import { useRef, useState } from "react";

import { useLocalizer } from "../i18n.ts";
import type { XKind } from "../plot/calendar.ts";
import { parseX } from "../plot/calendar.ts";
import styles from "./explorer.module.css";

/**
 * What the dialog asks for: an x value to go to (G), a value to find (Primary+F), or an x
 * whose value the query menu reports.
 */
export type ValueKind = "goTo" | "find" | "valueAt";

const TEXT: Readonly<
  Record<ValueKind, { title: string; field: string; action: string }>
> = {
  goTo: {
    title: "ui-explorer-go-to",
    field: "ui-explorer-go-to-value",
    action: "ui-explorer-go-to-action",
  },
  find: {
    title: "ui-explorer-find",
    field: "ui-explorer-find-value",
    action: "ui-explorer-find-action",
  },
  valueAt: {
    title: "ui-explorer-value-at",
    field: "ui-explorer-go-to-value",
    action: "ui-explorer-value-at-action",
  },
};

/** The explorer's value field, once the dialog is open: it starts afresh each time. */
function ValueForm({
  kind,
  x,
  searches,
  last,
  close,
  onGo,
}: {
  readonly kind: ValueKind;
  readonly x: XKind;
  readonly searches: string | null;
  /** The value found last, for finding it again. */
  readonly last: number;
  readonly close: () => void;
  readonly onGo: (value: number) => void;
}) {
  const t = useLocalizer();
  const [value, setValue] = useState(last);
  // NumberField commits a typed number during the Enter keydown that also submits the
  // form, before React renders it (as in "Go to row…").
  const latest = useRef(last);
  const calendar =
    kind !== "find" && (x.kind === "date" || x.kind === "instant")
      ? x.kind
      : null;
  const [text, setText] = useState("");
  const [invalid, setInvalid] = useState(false);
  // How often a press found no number, so that each one is said.
  const [missed, setMissed] = useState(0);
  const go = (typed: number) => {
    close();
    onGo(typed);
  };
  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        if (calendar !== null) {
          const typed = parseX(x, text);
          setInvalid(typed === null);
          if (typed !== null) go(typed);
        } else if (Number.isFinite(latest.current)) {
          go(latest.current);
        } else {
          setMissed((count) => count + 1);
        }
      }}
    >
      {calendar === null ? (
        <NumberField
          label={t.format(TEXT[kind].field)}
          // The dialog exists to be typed into; focus starts in its field (APG Dialog).
          // eslint-disable-next-line jsx-a11y/no-autofocus -- see above
          autoFocus
          // Typing replaces the value found last; Enter alone finds it again.
          onFocus={(event) => {
            if (event.target instanceof HTMLInputElement) event.target.select();
          }}
          value={value}
          onChange={(next) => {
            latest.current = next;
            setValue(next);
          }}
          {...(searches === null
            ? {}
            : {
                description: t.format("ui-explorer-find-in", {
                  name: searches,
                }),
              })}
        />
      ) : (
        <TextField
          label={t.format(
            calendar === "date" ? "ui-explorer-date" : "ui-explorer-instant",
          )}
          description={t.format("ui-explorer-date-hint", { kind: calendar })}
          // eslint-disable-next-line jsx-a11y/no-autofocus -- as the number field
          autoFocus
          value={text}
          onChange={(next) => {
            setText(next);
            setInvalid(false);
          }}
          validationBehavior="aria"
          {...(invalid
            ? {
                isInvalid: true,
                errorMessage: t.format("ui-explorer-date-invalid", {
                  kind: calendar,
                }),
              }
            : {})}
        />
      )}
      {missed > 0 && (
        <p key={missed} role="alert" className={styles.failure}>
          {t.format("ui-explorer-number-needed")}
        </p>
      )}
      <DialogActions>
        <Button onPress={close}>{t.format("ui-cancel")}</Button>
        <Button type="submit">{t.format(TEXT[kind].action)}</Button>
      </DialogActions>
    </form>
  );
}

/**
 * The explorer's value field (B03-T09; keyboard-and-navigation §4.2): "Go to x" for G and
 * "Find a value" for Primary+F. The dialog puts the focus in the field when it opens, and
 * `onClose` returns it to the explorer. Numbers, dates and instants: a category x is a
 * later addition. On an x axis of dates an x is typed as a date, not as the number of days
 * the app core keeps.
 *
 * An empty field is refused in words, once for each press. "Find a value" starts with the
 * value found last, selected, so that Enter goes on to its next point; `searches` names the
 * data it searches when that is not the data shown (§5.18).
 */
export function ValueDialog({
  kind,
  x,
  searches = null,
  onClose,
  onGo,
}: {
  readonly kind: ValueKind | null;
  /** What the chart's x values are. */
  readonly x: XKind;
  /** The name of the data searched, when another one is shown. */
  readonly searches?: string | null;
  readonly onClose: () => void;
  readonly onGo: (kind: ValueKind, value: number) => void;
}) {
  const t = useLocalizer();
  const [found, setFound] = useState(Number.NaN);
  const shown = kind ?? "goTo";
  return (
    <ModalDialog
      title={t.format(TEXT[shown].title)}
      isOpen={kind !== null}
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
    >
      {(close) => (
        <ValueForm
          kind={shown}
          x={x}
          searches={shown === "find" ? searches : null}
          last={shown === "find" ? found : Number.NaN}
          close={close}
          onGo={(value) => {
            if (shown === "find") setFound(value);
            onGo(shown, value);
          }}
        />
      )}
    </ModalDialog>
  );
}
