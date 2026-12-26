// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import { Button, DialogActions, ModalDialog, TextField } from "@sonarithm/ui";
import { save } from "@tauri-apps/plugin-dialog";
import type { ReactNode } from "react";
import { useId, useState } from "react";

import { useLocalizer } from "../i18n.ts";
import { PROJECT_EXTENSION } from "../open/model.ts";
import type { DataChoice } from "./data.ts";
import { DataChoiceFields } from "./DataChoice.tsx";
import type { Prompt, SaveFailure, SaveRequest } from "./flow.ts";
import { saveTarget } from "./model.ts";
import styles from "./project.module.css";

type SaveAsPrompt = Extract<Prompt, { kind: "saveAs" | "replace" }>;

/** The form; mounted with the dialog, so each Save as starts afresh. */
function SaveAsForm({
  failure,
  suggested,
  choice,
  startsEmbedded,
  children,
  onAnswer,
}: {
  readonly failure: SaveFailure | null;
  readonly choice: DataChoice;
  readonly suggested: string;
  readonly startsEmbedded: boolean;
  readonly children: ReactNode;
  readonly onAnswer: (request: SaveRequest | null) => void;
}) {
  const t = useLocalizer();
  const note = useId();
  const [embed, setEmbed] = useState(startsEmbedded);
  const [path, setPath] = useState("");
  // The OS dialog's own failure; the app core's comes from the flow.
  const [chooseFailure, setChooseFailure] = useState<SaveFailure | null>(null);
  const shown = failure ?? chooseFailure;

  const submit = (chosen: string, from: "typed" | "dialog") => {
    const target = saveTarget(chosen, from);
    if (target === null) return;
    setChooseFailure(null);
    onAnswer({ ...target, embed });
  };

  const choose = () => {
    save({
      title: t.format("ui-project-save-as-title"),
      defaultPath: `${suggested}.${PROJECT_EXTENSION}`,
      filters: [
        {
          name: t.format("ui-open-filter-project"),
          extensions: [PROJECT_EXTENSION],
        },
      ],
    }).then(
      (chosen) => {
        // A cancelled dialog changes nothing; a chosen file is saved at once.
        if (chosen === null) return;
        setPath(chosen);
        submit(chosen, "dialog");
      },
      (error: unknown) => {
        setChooseFailure((last) => ({
          text: error instanceof Error ? error.message : String(error),
          key: (last?.key ?? 0) - 1,
        }));
      },
    );
  };

  return (
    <form
      className={styles.form}
      onSubmit={(event) => {
        event.preventDefault();
        submit(path, "typed");
      }}
    >
      {/* The choice decides who can read the data, so it comes first. */}
      <DataChoiceFields
        choice={choice}
        embed={embed}
        onChange={setEmbed}
        noteId={note}
      />
      {children}
      <Button
        // The first control when there is no choice about the data.
        // eslint-disable-next-line jsx-a11y/no-autofocus -- see above
        autoFocus={!choice.offered}
        {...(choice.offered || choice.embed === ""
          ? {}
          : { "aria-describedby": note })}
        onPress={choose}
      >
        {t.format("ui-project-choose")}
      </Button>
      <TextField
        label={t.format("ui-project-path")}
        description={t.format("ui-project-path-hint")}
        value={path}
        onChange={setPath}
        isRequired
        spellCheck="false"
        autoComplete="off"
      />
      {shown !== null && (
        <p key={shown.key} role="alert" className={styles.failure}>
          {t.format("ui-project-failed", { cause: shown.text })}
        </p>
      )}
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
 * Save as (B05-T09): whether the data goes into the project file or is only linked, said
 * in plain words with each choice, and where to save, from the OS save dialog (ADR-0033)
 * or a typed path. The app core checks the path and refuses to replace a file nobody asked
 * about; an alert dialog then asks, with Cancel as the default, as the export does. Only
 * file names are shown (rule 9).
 */
export function SaveAsDialog({
  prompt,
  suggested,
  choice,
  startsEmbedded,
  children,
  onAnswer,
  onReplace,
}: {
  readonly prompt: SaveAsPrompt | null;
  /** The file name the save dialog suggests, without its extension. */
  readonly suggested: string;
  readonly choice: DataChoice;
  /** Whether "Include the data" is chosen at first. */
  readonly startsEmbedded: boolean;
  /** What to do about data the spec does not read. */
  readonly children: ReactNode;
  readonly onAnswer: (request: SaveRequest | null) => void;
  readonly onReplace: (replace: boolean) => void;
}) {
  const t = useLocalizer();
  const replacing = prompt?.kind === "replace" ? prompt : null;
  return (
    <ModalDialog
      title={t.format("ui-project-save-as-title")}
      isOpen={prompt !== null}
      isDismissable={false}
      onOpenChange={(open) => {
        if (!open) onAnswer(null);
      }}
    >
      {() => (
        <>
          <SaveAsForm
            failure={prompt?.kind === "saveAs" ? prompt.failure : null}
            suggested={suggested}
            choice={choice}
            startsEmbedded={startsEmbedded}
            onAnswer={onAnswer}
          >
            {children}
          </SaveAsForm>
          <ModalDialog
            role="alertdialog"
            title={t.format("ui-project-exists", {
              name: replacing?.name ?? "",
            })}
            isOpen={replacing !== null}
            onOpenChange={(open) => {
              if (!open) onReplace(false);
            }}
          >
            {() => (
              <DialogActions>
                {/* Cancel is the default, so Enter keeps the file (APG Alert Dialog). */}
                <Button
                  // eslint-disable-next-line jsx-a11y/no-autofocus -- see above
                  autoFocus
                  onPress={() => {
                    onReplace(false);
                  }}
                >
                  {t.format("ui-cancel")}
                </Button>
                <Button
                  onPress={() => {
                    onReplace(true);
                  }}
                >
                  {t.format("ui-project-replace")}
                </Button>
              </DialogActions>
            )}
          </ModalDialog>
        </>
      )}
    </ModalDialog>
  );
}
