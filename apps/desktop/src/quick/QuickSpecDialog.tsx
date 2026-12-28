// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Client, DatasetSummary } from "@sonarithm/ipc";
import { Button, DialogActions, ModalDialog } from "@sonarithm/ui";
import { useId, useRef, useState } from "react";

import type { Announcer } from "../announcer/announcer.ts";
import { useLocalizer } from "../i18n.ts";
import { useSpecContext, useSpecSnapshot } from "../spec/context.ts";
import { modeOf } from "../spec/mode.tsx";
import { OVER_BUDGET } from "../spec/speech.ts";
import type { FieldChoice } from "./FieldPickers.tsx";
import { FieldPickers } from "./FieldPickers.tsx";
import type { Choices } from "./model.ts";
import { alongFor, choicesOf } from "./model.ts";
import styles from "./quick.module.css";
import { readyText, refusalText, tooLongText } from "./speech.ts";

/**
 * "Choose what to hear" (11 §1): the value to hear and the field to play it along, from the
 * data shown. It is how a data file or a function gets its first sound: the app core makes
 * the spec (`spec_quick`, which picks every default) as one undoable edit, and the spec is
 * compiled, so Play and the explorer work.
 *
 * The fields start with what a time series means, and the focus starts on "Make the
 * sound", which is described by what it will do, so Enter alone is enough and is never
 * blind. When the project has a spec already, that description says it is replaced, and while
 * a live stream is heard, that this ends it: the app core stops listening for the compile of
 * any other spec, whether that makes a sound or not.
 */
export function QuickSpecDialog({
  dataset,
  client,
  listening,
  announcer,
  isOpen,
  onClose,
  onMade,
}: {
  readonly dataset: DatasetSummary | null;
  readonly client: Client | null;
  /** Whether a live stream is heard now. */
  readonly listening: boolean;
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
            client={client}
            listening={listening}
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
  client,
  listening,
  announcer,
  close,
  onMade,
}: {
  readonly dataset: DatasetSummary;
  readonly choices: Choices;
  readonly client: Client | null;
  readonly listening: boolean;
  readonly announcer: Announcer;
  readonly close: () => void;
  readonly onMade: () => void;
}) {
  const t = useLocalizer();
  const store = useSpecContext()?.store ?? null;
  const now = useSpecSnapshot(store).text;
  // What the sound would replace, as it was when the choice was shown. The spec changes as
  // the sound is made, and the button then said that it replaced one where there had been
  // none (F-309).
  const [replaced, setReplaced] = useState(now);
  // The app core's quick spec is an analysis spec, and it says the change once it is made
  // (SDR-36); here it is said before.
  const mode = modeOf(replaced);
  const changesMode = mode !== null && mode !== "analysis";
  const [choice, setChoice] = useState<FieldChoice>({
    value: choices.value,
    along: choices.x,
  });
  const [failure, setFailure] = useState<string | null>(null);
  const summary = useId();
  const modeNote = useId();
  // A press while the sound is being made does nothing; no button is disabled under the
  // focus.
  const busy = useRef(false);

  /** Whether the compile ended the listening: the app core knows, before its event comes. */
  const endedListening = async (): Promise<boolean> => {
    if (!listening || client === null) return false;
    try {
      return !(await client.call({ command: "transport_state" })).live;
    } catch {
      return false;
    }
  };
  const make = async () => {
    const { value, along } = choice;
    if (store === null || along === null || busy.current) return;
    busy.current = true;
    setFailure(null);
    const outcome = await store.quick({
      dataset: dataset.id,
      x: along,
      y: value,
    });
    if (outcome.kind === "failed") {
      const ended = await endedListening();
      const advice =
        outcome.code === OVER_BUDGET
          ? ` ${await tooLongText(t, client, dataset.id)}`
          : "";
      busy.current = false;
      if (!outcome.restored) setReplaced(store.snapshot().text);
      // The choice stays open to change, with the focus where it is; the alert says why.
      setFailure(
        t.format(ended ? "ui-quick-failed-ended" : "ui-quick-failed", {
          cause: `${outcome.cause}${advice}`,
          restored: outcome.restored ? "yes" : "no",
        }),
      );
      return;
    }
    busy.current = false;
    close();
    onMade();
    announcer.announce({
      text: readyText(t, value, outcome.report),
      assertive: false,
    });
  };

  return (
    <form
      className={styles.form}
      onSubmit={(event) => {
        event.preventDefault();
        void make();
      }}
    >
      <FieldPickers
        values={choices.values}
        along={choices.along}
        choice={choice}
        onChange={(next) => {
          setFailure(null);
          setChoice(next);
        }}
        alongFor={(value) => alongFor(dataset.fields, value)}
        text={{
          value: t.format("ui-quick-value"),
          valueHint: t.format("ui-quick-value-hint"),
          along: t.format("ui-quick-along"),
          alongHint: t.format("ui-quick-along-hint"),
        }}
      />
      <p id={summary} className={styles.note}>
        {t.format("ui-quick-summary", {
          field: choice.value,
          x: choice.along ?? "",
          name: dataset.name,
          replaces: replaced === null ? "no" : "yes",
        })}
        {listening && ` ${t.format("ui-quick-ends-listening")}`}
      </p>
      {changesMode && (
        <p id={modeNote} className={styles.note}>
          {t.format("ui-quick-mode", { mode })}
        </p>
      )}
      {failure !== null && (
        <p role="alert" className={styles.failure}>
          {failure}
        </p>
      )}
      <DialogActions>
        <Button onPress={close}>{t.format("ui-cancel")}</Button>
        <Button
          type="submit"
          aria-describedby={changesMode ? `${summary} ${modeNote}` : summary}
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
