// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import {
  Button,
  DialogActions,
  ModalDialog,
  Radio,
  RadioGroup,
} from "@sonarithm/ui";
import { useState } from "react";

import { useLocalizer } from "../i18n.ts";
import type { DataChoice } from "./model.ts";
import styles from "./project.module.css";

/**
 * Whether the data goes into the project file or is only linked, with what each means in
 * plain words, since it decides who can read the data (RFC-0002 §15). Data that came from
 * no file is saved either way, and this says so instead of promising a link. It is the
 * first control of its dialog, so the focus starts on the chosen radio, where the arrows
 * change the choice (F-236).
 */
export function DataChoiceFields({
  choice,
  embed,
  onChange,
}: {
  readonly choice: DataChoice;
  readonly embed: boolean;
  readonly onChange: (embed: boolean) => void;
}) {
  const t = useLocalizer();
  const [startsOn] = useState(embed);
  return (
    <>
      {choice.offered && (
        <RadioGroup
          label={t.format("ui-project-data")}
          value={embed ? "embed" : "link"}
          onChange={(value) => {
            onChange(value === "embed");
          }}
        >
          <Radio
            value="embed"
            description={t.format("ui-project-embed-note")}
            // eslint-disable-next-line jsx-a11y/no-autofocus -- see above
            autoFocus={startsOn}
          >
            {t.format("ui-project-embed")}
          </Radio>
          <Radio
            value="link"
            description={t.format("ui-project-link-note")}
            // eslint-disable-next-line jsx-a11y/no-autofocus -- see above
            autoFocus={!startsOn}
          >
            {t.format("ui-project-link")}
          </Radio>
        </RadioGroup>
      )}
      {choice.always > 0 && (
        <p className={styles.text}>
          {t.format("ui-project-data-always", {
            count: { number: choice.always },
          })}
        </p>
      )}
    </>
  );
}

/** The form; mounted with the dialog, so each question starts afresh. */
function DataForm({
  choice,
  onAnswer,
}: {
  readonly choice: DataChoice;
  readonly onAnswer: (embed: boolean | null) => void;
}) {
  const t = useLocalizer();
  const [embed, setEmbed] = useState(true);
  return (
    <form
      className={styles.form}
      onSubmit={(event) => {
        event.preventDefault();
        onAnswer(embed);
      }}
    >
      <p className={styles.text}>{t.format("ui-project-data-body")}</p>
      <DataChoiceFields choice={choice} embed={embed} onChange={setEmbed} />
      <DialogActions>
        <Button
          onPress={() => {
            onAnswer(null);
          }}
        >
          {t.format("ui-cancel")}
        </Button>
        <Button type="submit">{t.format("ui-project-save")}</Button>
      </DialogActions>
    </form>
  );
}

/**
 * The question a plain Save asks once, when the project has data that was never saved with
 * it (`SNR-APP-101`): nothing is copied into a file, or linked, unasked.
 */
export function DataChoiceDialog({
  isOpen,
  name,
  choice,
  onAnswer,
}: {
  readonly isOpen: boolean;
  /** The project file's name. */
  readonly name: string;
  readonly choice: DataChoice;
  readonly onAnswer: (embed: boolean | null) => void;
}) {
  const t = useLocalizer();
  return (
    <ModalDialog
      title={t.format("ui-project-data-title", { name })}
      isOpen={isOpen}
      isDismissable={false}
      onOpenChange={(open) => {
        if (!open) onAnswer(null);
      }}
    >
      {() => <DataForm choice={choice} onAnswer={onAnswer} />}
    </ModalDialog>
  );
}
