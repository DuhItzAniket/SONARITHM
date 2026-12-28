// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import {
  Button,
  DialogActions,
  ModalDialog,
  Radio,
  RadioGroup,
} from "@sonarithm/ui";
import type { ReactNode } from "react";
import { useId, useState } from "react";

import { useLocalizer } from "../i18n.ts";
import type { DataChoice } from "./data.ts";
import styles from "./project.module.css";

/**
 * Whether the data goes into the project file or is only linked, with what each means in
 * plain words and which data it is, by name, since it decides who can read the data
 * (RFC-0002 §15, F-300). It is the first control of its dialog, so the focus starts on the
 * chosen radio, whose description names the data, and the arrows change the choice (F-236).
 * Without a choice the words are there with the ID `noteId`, for the dialog's first control
 * to be described by.
 */
export function DataChoiceFields({
  choice,
  embed,
  onChange,
  noteId,
}: {
  readonly choice: DataChoice;
  readonly embed: boolean;
  readonly onChange: (embed: boolean) => void;
  readonly noteId: string;
}) {
  const t = useLocalizer();
  const [startsOn] = useState(embed);
  if (!choice.offered) {
    return choice.embed === "" ? null : (
      <p id={noteId} className={styles.text}>
        {choice.embed}
      </p>
    );
  }
  return (
    <RadioGroup
      label={t.format("ui-project-data")}
      value={embed ? "embed" : "link"}
      onChange={(value) => {
        onChange(value === "embed");
      }}
    >
      <Radio
        value="embed"
        description={choice.embed}
        // eslint-disable-next-line jsx-a11y/no-autofocus -- see above
        autoFocus={startsOn}
      >
        {t.format("ui-project-embed")}
      </Radio>
      <Radio
        value="link"
        description={choice.link}
        // eslint-disable-next-line jsx-a11y/no-autofocus -- see above
        autoFocus={!startsOn}
      >
        {t.format("ui-project-link")}
      </Radio>
    </RadioGroup>
  );
}

/** The form; mounted with the dialog, so each question starts afresh. */
function DataForm({
  choice,
  startsEmbedded,
  children,
  onAnswer,
}: {
  readonly choice: DataChoice;
  readonly startsEmbedded: boolean;
  readonly children: ReactNode;
  readonly onAnswer: (embed: boolean | null) => void;
}) {
  const t = useLocalizer();
  const note = useId();
  const [embed, setEmbed] = useState(startsEmbedded);
  const none = choice.embed === "";
  return (
    <form
      className={styles.form}
      onSubmit={(event) => {
        event.preventDefault();
        onAnswer(embed);
      }}
    >
      <DataChoiceFields
        choice={choice}
        embed={embed}
        onChange={setEmbed}
        noteId={note}
      />
      {children}
      <DialogActions>
        <Button
          onPress={() => {
            onAnswer(null);
          }}
        >
          {t.format("ui-cancel")}
        </Button>
        <Button
          type="submit"
          {...(choice.offered || none ? {} : { "aria-describedby": note })}
        >
          {t.format("ui-project-save")}
        </Button>
      </DialogActions>
    </form>
  );
}

/**
 * The question a plain Save asks when the project has data that its file does not hold yet
 * and that nobody has chosen for (`SNR-APP-101`), or that would be copied into the file
 * (F-301): nothing is copied into a file unasked.
 */
export function DataChoiceDialog({
  isOpen,
  name,
  choice,
  startsEmbedded,
  children,
  onAnswer,
}: {
  readonly isOpen: boolean;
  /** The project file's name. */
  readonly name: string;
  readonly choice: DataChoice;
  /** Whether "Include the data" is chosen at first. */
  readonly startsEmbedded: boolean;
  /** What to do about data the spec does not read. */
  readonly children: ReactNode;
  readonly onAnswer: (embed: boolean | null) => void;
}) {
  const t = useLocalizer();
  return (
    <ModalDialog
      title={t.format("ui-project-data-title", { name })}
      text={
        <p>
          {t.format(
            choice.embed === ""
              ? "ui-project-data-none"
              : "ui-project-data-body",
          )}
        </p>
      }
      isOpen={isOpen}
      isDismissable={false}
      onOpenChange={(open) => {
        if (!open) onAnswer(null);
      }}
    >
      {() => (
        <DataForm
          choice={choice}
          startsEmbedded={startsEmbedded}
          onAnswer={onAnswer}
        >
          {children}
        </DataForm>
      )}
    </ModalDialog>
  );
}
