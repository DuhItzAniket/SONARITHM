// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import {
  Button,
  DialogActions,
  ModalDialog,
  Option,
  Select,
  TextField,
} from "@sonarithm/ui";
import type { ReactNode } from "react";
import { useEffect, useRef, useState } from "react";

import { useLocalizer } from "../i18n.ts";
import type { FindWhat } from "./find.ts";
import { FIND_TEXT_MAX, isTooLong } from "./find.ts";
import styles from "./table.module.css";

/** How long a search runs before the dialog says that it does (INFER). */
const SAY_SEARCHING_MS = 1000;

/** What a search came to: a move to make once the dialog has closed, or why there is none. */
export type FindResult = { readonly go: () => void } | { readonly why: string };

/** A field to look in, with its heading in the table. */
export interface FindField {
  readonly name: string;
  readonly heading: string;
}

/** The dialog's form; it starts afresh each time the dialog opens. */
function FindForm({
  fields,
  last,
  close,
  onFind,
}: {
  readonly fields: readonly FindField[];
  readonly last: FindWhat | null;
  readonly close: () => void;
  readonly onFind: (what: FindWhat) => Promise<FindResult>;
}) {
  const t = useLocalizer();
  const [text, setText] = useState(last?.text ?? "");
  // A field that this data does not have is all of them.
  const [field, setField] = useState(
    fields.some(({ name }) => name === last?.field)
      ? (last?.field ?? null)
      : null,
  );
  // A new key each time, so that the same words are said again.
  const [failure, setFailure] = useState<{
    readonly text: string;
    readonly key: number;
  } | null>(null);
  const fail = (why: string) => {
    setFailure((before) => ({ text: why, key: (before?.key ?? 0) + 1 }));
  };
  const [slow, setSlow] = useState(false);
  // A press while a search runs does nothing, and a dialog that has closed takes no answer.
  const busy = useRef(false);
  const gone = useRef(false);
  useEffect(() => {
    gone.current = false;
    return () => {
      gone.current = true;
    };
  }, []);

  const find = async () => {
    if (busy.current) return;
    if (text.trim() === "") {
      fail(t.format("ui-find-empty"));
      return;
    }
    if (isTooLong(text.trim())) {
      fail(t.format("ui-find-too-long", { limit: { number: FIND_TEXT_MAX } }));
      return;
    }
    busy.current = true;
    setFailure(null);
    const timer = window.setTimeout(() => {
      setSlow(true);
    }, SAY_SEARCHING_MS);
    const result = await onFind({ text: text.trim(), field });
    window.clearTimeout(timer);
    busy.current = false;
    if (gone.current) return;
    setSlow(false);
    if ("go" in result) {
      close();
      result.go();
    } else {
      fail(result.why);
    }
  };

  return (
    <form
      className={styles.find}
      onSubmit={(event) => {
        event.preventDefault();
        void find();
      }}
    >
      <TextField
        label={t.format("ui-find-text")}
        description={t.format("ui-find-hint")}
        value={text}
        onChange={(next) => {
          setText(next);
          setFailure(null);
        }}
        // The last search is there to be done again; typing replaces it.
        onFocus={(event) => {
          if (event.target instanceof HTMLInputElement) event.target.select();
        }}
        // The dialog exists to be typed into; focus starts in its field (APG Dialog).
        // eslint-disable-next-line jsx-a11y/no-autofocus -- see above
        autoFocus
        spellCheck="false"
        autoComplete="off"
      />
      <Select
        label={t.format("ui-find-in")}
        value={field === null ? "all" : `field:${field}`}
        onChange={(key) => {
          setField(
            typeof key === "string" && key.startsWith("field:")
              ? key.slice("field:".length)
              : null,
          );
          setFailure(null);
        }}
      >
        {[
          <Option key="all" id="all">
            {t.format("ui-find-all-fields")}
          </Option>,
          ...fields.map(({ name, heading }): ReactNode => (
            <Option key={`field:${name}`} id={`field:${name}`}>
              {heading}
            </Option>
          )),
        ]}
      </Select>
      {/* Its place is there from the start, as a screen reader needs for a live region. */}
      <p role="status" className={styles.status}>
        {slow ? t.format("ui-find-searching") : ""}
      </p>
      {failure !== null && (
        <p key={failure.key} role="alert" className={styles.failure}>
          {failure.text}
        </p>
      )}
      <DialogActions>
        <Button onPress={close}>{t.format("ui-cancel")}</Button>
        <Button type="submit">{t.format("ui-find-action")}</Button>
      </DialogActions>
    </form>
  );
}

/**
 * "Find in the table" (Primary+F in the Table tab; keyboard §5.18): what to find, and in
 * which field. It stays open until something is found, and says in an alert why nothing was;
 * the announcer is not used while it is open. Escape and Cancel drop a search that runs.
 */
export function FindInTable({
  isOpen,
  onClose,
  fields,
  last,
  onFind,
}: {
  readonly isOpen: boolean;
  readonly onClose: () => void;
  readonly fields: readonly FindField[];
  /** The last search, to start with. */
  readonly last: FindWhat | null;
  readonly onFind: (what: FindWhat) => Promise<FindResult>;
}) {
  const t = useLocalizer();
  return (
    <ModalDialog
      title={t.format("ui-find-title")}
      isOpen={isOpen}
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
    >
      {(close) => (
        <FindForm fields={fields} last={last} close={close} onFind={onFind} />
      )}
    </ModalDialog>
  );
}
