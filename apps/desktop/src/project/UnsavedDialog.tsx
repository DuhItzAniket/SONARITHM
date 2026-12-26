// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import { Button, DialogActions, ModalDialog } from "@sonarithm/ui";

import { useLocalizer } from "../i18n.ts";
import type { Prompt, UnsavedAnswer } from "./flow.ts";
import styles from "./project.module.css";

const TITLES = {
  changes: "ui-project-ask-title",
  noSpec: "ui-project-ask-no-spec-title",
  draftOnly: "ui-project-ask-draft-title",
} as const;

/**
 * The unsaved-changes question (B05-T09), before New, Open or closing the window ends the
 * session: Save, Don't save, Cancel. Save is offered only where it can work: without a
 * spec, or when only the Spec tab's unapplied edits would go, the choice is to discard
 * them or not. Cancel has the focus, and Escape is Cancel.
 */
export function UnsavedDialog({
  prompt,
  name,
  stream,
  onAnswer,
}: {
  readonly prompt: Extract<Prompt, { kind: "unsaved" }> | null;
  /** The project's name. */
  readonly name: string;
  /** The live stream the project plays, whose data no save keeps. */
  readonly stream: string | null;
  readonly onAnswer: (answer: UnsavedAnswer) => void;
}) {
  const t = useLocalizer();
  const about = prompt?.about ?? "changes";
  return (
    <ModalDialog
      role="alertdialog"
      title={t.format(TITLES[about], { name })}
      isOpen={prompt !== null}
      // A press outside is too easy to make by accident to answer this.
      isDismissable={false}
      onOpenChange={(open) => {
        if (!open) onAnswer("cancel");
      }}
    >
      {() => (
        <div className={styles.form}>
          {about === "noSpec" && (
            <p className={styles.text}>{t.format("ui-project-no-spec")}</p>
          )}
          {about !== "draftOnly" && (
            <p className={styles.text}>{t.format("ui-project-ask-body")}</p>
          )}
          {about === "changes" && stream !== null && (
            <p className={styles.text}>
              {t.format("ui-project-stream", { name: stream })}
            </p>
          )}
          {prompt?.draft === true && (
            <p className={styles.text}>
              {t.format(
                about === "draftOnly"
                  ? "ui-project-ask-draft-only"
                  : "ui-project-ask-draft",
              )}
            </p>
          )}
          <DialogActions>
            {/* The least destructive action takes the focus (APG Alert Dialog). */}
            <Button
              // eslint-disable-next-line jsx-a11y/no-autofocus -- see above
              autoFocus
              onPress={() => {
                onAnswer("cancel");
              }}
            >
              {t.format("ui-cancel")}
            </Button>
            <Button
              onPress={() => {
                onAnswer("discard");
              }}
            >
              {t.format(
                about === "changes"
                  ? "ui-project-dont-save"
                  : "ui-project-discard",
              )}
            </Button>
            {about === "changes" && (
              <Button
                onPress={() => {
                  onAnswer("save");
                }}
              >
                {t.format("ui-project-save")}
              </Button>
            )}
          </DialogActions>
        </div>
      )}
    </ModalDialog>
  );
}
