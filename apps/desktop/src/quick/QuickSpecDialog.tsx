// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { DatasetSummary, FieldSummary } from "@sonarithm/ipc";
import {
  Button,
  DialogActions,
  ModalDialog,
  Option,
  Select,
} from "@sonarithm/ui";
import { useId, useRef, useState } from "react";

import type { Announcer } from "../announcer/announcer.ts";
import { useLocalizer } from "../i18n.ts";
import { useSpecContext, useSpecSnapshot } from "../spec/context.ts";
import type { Choices } from "./model.ts";
import { alongFor, choicesOf } from "./model.ts";
import styles from "./quick.module.css";
import { quickSpeech, refusalText } from "./speech.ts";

/**
 * "Choose what to hear" (11 §1): the value to hear and the field to play it along, from the
 * data shown. It is how a data file or a function gets its first sound: the app core makes
 * the spec (`spec_quick`, which picks every default) as one undoable edit, and the spec is
 * compiled, so Play and the explorer work.
 *
 * The fields start with what a time series means, and the focus starts on "Make the
 * sound", which is described by what it will do, so Enter alone is enough and is never
 * blind. When the project has a spec already, that description says it is replaced.
 */
export function QuickSpecDialog({
  dataset,
  announcer,
  isOpen,
  onClose,
  onMade,
}: {
  readonly dataset: DatasetSummary | null;
  readonly announcer: Announcer;
  readonly isOpen: boolean;
  readonly onClose: () => void;
  /** The spec was made and the dialog has closed. */
  readonly onMade: () => void;
}) {
  const t = useLocalizer();
  const found = dataset === null ? null : choicesOf(dataset);
  return (
    <ModalDialog
      title={t.format("ui-quick-title")}
      isOpen={isOpen}
      onOpenChange={(next) => {
        if (!next) onClose();
      }}
    >
      {(close) =>
        dataset !== null && found !== null && "choices" in found ? (
          <QuickForm
            // Other data has other fields: the choices start again.
            key={dataset.id}
            dataset={dataset}
            choices={found.choices}
            announcer={announcer}
            close={close}
            onMade={onMade}
          />
        ) : (
          <NothingToHear
            text={
              dataset !== null && found !== null && "refusal" in found
                ? refusalText(t, dataset.name, found.refusal)
                : t.format("ui-quick-no-data")
            }
            close={close}
          />
        )
      }
    </ModalDialog>
  );
}

/** Why nothing can be heard: the one button is described by it, so it is read at once. */
function NothingToHear({
  text,
  close,
}: {
  readonly text: string;
  readonly close: () => void;
}) {
  const t = useLocalizer();
  const why = useId();
  return (
    <div className={styles.form}>
      <p id={why} className={styles.note}>
        {text}
      </p>
      <DialogActions>
        <Button
          onPress={close}
          aria-describedby={why}
          // The dialog's only control (APG Dialog).
          // eslint-disable-next-line jsx-a11y/no-autofocus -- see above
          autoFocus
        >
          {t.format("ui-close")}
        </Button>
      </DialogActions>
    </div>
  );
}

function QuickForm({
  dataset,
  choices,
  announcer,
  close,
  onMade,
}: {
  readonly dataset: DatasetSummary;
  readonly choices: Choices;
  readonly announcer: Announcer;
  readonly close: () => void;
  readonly onMade: () => void;
}) {
  const t = useLocalizer();
  const store = useSpecContext()?.store ?? null;
  const replaces = useSpecSnapshot(store).text !== null;
  const [value, setValue] = useState(choices.value);
  const [x, setX] = useState(choices.x);
  const [failure, setFailure] = useState<string | null>(null);
  const summary = useId();
  // A press while the sound is being made does nothing; no button is disabled under the
  // focus.
  const busy = useRef(false);

  const make = async () => {
    if (store === null || busy.current) return;
    busy.current = true;
    setFailure(null);
    const outcome = await store.quick({ dataset: dataset.id, x, y: value });
    busy.current = false;
    if (outcome.kind === "notApplied") {
      // Nothing changed, so the choice stays open to change.
      setFailure(outcome.error.message);
      return;
    }
    close();
    onMade();
    announcer.announce(quickSpeech(t, value, outcome));
  };

  const options = (fields: readonly FieldSummary[]) =>
    fields.map((field) => (
      <Option key={field.name} id={field.name}>
        {field.unit === null
          ? field.name
          : t.format("ui-quick-field-unit", {
              field: field.name,
              unit: field.unit,
            })}
      </Option>
    ));

  return (
    <form
      className={styles.form}
      onSubmit={(event) => {
        event.preventDefault();
        void make();
      }}
    >
      <Select
        label={t.format("ui-quick-value")}
        description={t.format("ui-quick-value-hint")}
        value={value}
        onChange={(key) => {
          const next = String(key);
          setFailure(null);
          setValue(next);
          // A field is never played along itself.
          if (next === x) setX(alongFor(dataset.fields, next) ?? x);
        }}
      >
        {options(choices.values)}
      </Select>
      <Select
        label={t.format("ui-quick-along")}
        description={t.format("ui-quick-along-hint")}
        value={x}
        onChange={(key) => {
          setFailure(null);
          setX(String(key));
        }}
      >
        {options(choices.along.filter((field) => field.name !== value))}
      </Select>
      <p id={summary} className={styles.note}>
        {t.format("ui-quick-summary", {
          field: value,
          x,
          name: dataset.name,
          replaces: replaces ? "yes" : "no",
        })}
      </p>
      {failure !== null && (
        <p role="alert" className={styles.failure}>
          {failure}
        </p>
      )}
      <DialogActions>
        <Button onPress={close}>{t.format("ui-cancel")}</Button>
        <Button
          type="submit"
          aria-describedby={summary}
          // The fields hold a sensible choice already, so the focus starts on the button
          // that uses it (APG Dialog: the most likely action); the fields are before it.
          // eslint-disable-next-line jsx-a11y/no-autofocus -- see above
          autoFocus
        >
          {t.format("ui-quick-make")}
        </Button>
      </DialogActions>
    </form>
  );
}
