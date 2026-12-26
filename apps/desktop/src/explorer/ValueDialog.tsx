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

/**
 * The explorer's value field (B03-T09; keyboard-and-navigation §4.2): "Go to x" for G and
 * "Find a value" for Primary+F. The dialog puts the focus in the field when it opens, and
 * `onClose` returns it to the explorer. Numbers, dates and instants: a category x is a
 * later addition. On an x axis of dates an x is typed as a date, not as the number of days
 * the app core keeps.
 */
export function ValueDialog({
  kind,
  x,
  onClose,
  onGo,
}: {
  readonly kind: ValueKind | null;
  /** What the chart's x values are. */
  readonly x: XKind;
  readonly onClose: () => void;
  readonly onGo: (kind: ValueKind, value: number) => void;
}) {
  const t = useLocalizer();
  const [value, setValue] = useState(Number.NaN);
  // NumberField commits a typed number during the Enter keydown that also submits the
  // form, before React renders it (as in "Go to row…").
  const latest = useRef(Number.NaN);
  const shown = kind ?? "goTo";
  const calendar =
    shown !== "find" && (x.kind === "date" || x.kind === "instant")
      ? x.kind
      : null;
  const [text, setText] = useState("");
  const [invalid, setInvalid] = useState(false);
  return (
    <ModalDialog
      title={t.format(TEXT[shown].title)}
      isOpen={kind !== null}
      onOpenChange={(open) => {
        if (!open) {
          setText("");
          setInvalid(false);
          onClose();
        }
      }}
    >
      {(close) => (
        <form
          onSubmit={(event) => {
            event.preventDefault();
            if (calendar !== null) {
              const typed = parseX(x, text);
              setInvalid(typed === null);
              if (typed !== null) {
                close();
                onGo(shown, typed);
              }
              return;
            }
            if (Number.isFinite(latest.current)) {
              close();
              onGo(shown, latest.current);
            }
          }}
        >
          {calendar === null ? (
            <NumberField
              label={t.format(TEXT[shown].field)}
              // The dialog exists to be typed into; focus starts in its field (APG Dialog).
              // eslint-disable-next-line jsx-a11y/no-autofocus -- see above
              autoFocus
              value={value}
              onChange={(next) => {
                latest.current = next;
                setValue(next);
              }}
            />
          ) : (
            <TextField
              label={t.format(
                calendar === "date"
                  ? "ui-explorer-date"
                  : "ui-explorer-instant",
              )}
              description={t.format("ui-explorer-date-hint", {
                kind: calendar,
              })}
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
          <DialogActions>
            <Button onPress={close}>{t.format("ui-cancel")}</Button>
            <Button type="submit">{t.format(TEXT[shown].action)}</Button>
          </DialogActions>
        </form>
      )}
    </ModalDialog>
  );
}
