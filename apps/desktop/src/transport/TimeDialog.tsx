// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import { Button, DialogActions, ModalDialog, TextField } from "@sonarithm/ui";
import { useState } from "react";

import { useLocalizer } from "../i18n.ts";
import { decimalSeparator, parseTime } from "./seek.ts";

/**
 * "Go to time…" (B06-T06; A11Y-26): a typed time, in seconds or minutes and seconds, as the
 * non-drag alternative to scrubbing a long way. The range is the Score's, or the band
 * behind the newest data while live, shown rounded inwards so every time shown is
 * accepted; a time outside it, or text that is not a time, is refused in the field and
 * nothing moves. The locale's decimal separator is accepted as well as ".", and the app
 * core clamps the seek to the exact range (B06-T06 review).
 */
export function TimeDialog({
  range,
  isOpen,
  onOpenChange,
  onGo,
}: {
  readonly range: { readonly min: number; readonly max: number };
  readonly isOpen: boolean;
  readonly onOpenChange: (isOpen: boolean) => void;
  readonly onGo: (seconds: number) => void;
}) {
  const t = useLocalizer();
  const [text, setText] = useState("");
  const [error, setError] = useState<string | null>(null);
  const bounds = {
    from: { number: range.min, maximumFractionDigits: 1 },
    to: { number: range.max, maximumFractionDigits: 1 },
  };
  return (
    <ModalDialog
      title={t.format("ui-go-to-time-title")}
      isOpen={isOpen}
      onOpenChange={(open) => {
        if (!open) {
          setText("");
          setError(null);
        }
        onOpenChange(open);
      }}
    >
      {(close) => (
        <form
          onSubmit={(event) => {
            event.preventDefault();
            const seconds = parseTime(text, decimalSeparator(t.locale));
            if (seconds === null) {
              setError(t.format("ui-go-to-time-invalid"));
              return;
            }
            if (seconds < range.min || seconds > range.max) {
              setError(t.format("ui-go-to-time-outside", bounds));
              return;
            }
            close();
            onGo(seconds);
          }}
        >
          <TextField
            label={t.format("ui-go-to-time-field")}
            // The dialog exists to be typed into; focus starts in its field (as the
            // explorer's value dialog does).
            // eslint-disable-next-line jsx-a11y/no-autofocus -- see above
            autoFocus
            description={t.format("ui-go-to-time-note", bounds)}
            value={text}
            onChange={(next) => {
              setText(next);
              setError(null);
            }}
            validationBehavior="aria"
            {...(error === null
              ? {}
              : { isInvalid: true, errorMessage: error })}
          />
          <DialogActions>
            <Button onPress={close}>{t.format("ui-cancel")}</Button>
            <Button type="submit">{t.format("ui-go-to-time-action")}</Button>
          </DialogActions>
        </form>
      )}
    </ModalDialog>
  );
}
