// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { DatasetSummary, ProjectDatasetInfo } from "@sonarithm/ipc";
import {
  Button,
  DialogActions,
  ModalDialog,
  ToggleButton,
} from "@sonarithm/ui";
import { useId } from "react";

import { useLocalizer } from "../i18n.ts";
import type { DataLabels } from "./data.ts";
import { lossText } from "./data.ts";
import styles from "./project.module.css";
import type { CloseQuestion } from "./useOpenData.ts";

/** The element ID of a dataset's Show button, which takes the focus after a close. */
export const showButtonId = (id: string) => `open-data-show-${id}`;

/**
 * Every open dataset (F-300): its file's name, its rows, and Show and Close. Show is
 * pressed for the one the workspace shows, so a screen reader says which it is, and the
 * words say it too.
 */
export function OpenDataList({
  datasets,
  labels,
  shown,
  onShow,
  onClose,
}: {
  readonly datasets: readonly DatasetSummary[];
  readonly labels: DataLabels;
  /** The ID of the dataset the workspace shows. */
  readonly shown: string | null;
  readonly onShow: (dataset: DatasetSummary) => void;
  readonly onClose: (id: string) => void;
}) {
  const t = useLocalizer();
  const ids = useId();
  if (datasets.length === 0) return null;
  return (
    <section aria-labelledby={ids} className={styles.section}>
      <h4 id={ids} className={styles.heading}>
        {t.format("ui-data-title")}
      </h4>
      <ul className={`${styles.list ?? ""} ${styles.datasets ?? ""}`}>
        {datasets.map((dataset) => {
          const { id, rows } = dataset;
          const name = labels.get(id) ?? dataset.name;
          return (
            <li key={id}>
              <span className={styles.file}>{name}</span>
              <span className={styles.file}>
                {t.format("ui-data-rows", {
                  rows: { number: rows },
                  current: id === shown ? "yes" : "no",
                })}
              </span>
              <span className={styles.actions}>
                <ToggleButton
                  id={showButtonId(id)}
                  isSelected={id === shown}
                  aria-label={t.format("ui-data-show-name", { name })}
                  // Pressing the one that is shown keeps it shown.
                  onChange={() => {
                    onShow(dataset);
                  }}
                >
                  {t.format("ui-data-show")}
                </ToggleButton>
                <Button
                  aria-label={t.format("ui-data-close-name", { name })}
                  onPress={() => {
                    onClose(id);
                  }}
                >
                  {t.format("ui-data-close")}
                </Button>
              </span>
            </li>
          );
        })}
      </ul>
    </section>
  );
}

/**
 * In a save dialog: the data the spec does not read, each with a button that closes it, so
 * that it stays out of the file. The app core has no other way to leave data out.
 */
export function UnusedData({
  unused,
  labels,
  onClose,
}: {
  readonly unused: readonly ProjectDatasetInfo[];
  readonly labels: DataLabels;
  readonly onClose: (id: string) => void;
}) {
  const t = useLocalizer();
  const hint = useId();
  if (unused.length === 0) return null;
  return (
    <div className={styles.section}>
      <p id={hint} className={styles.text}>
        {t.format("ui-project-leave-out")}
      </p>
      <span className={styles.actions}>
        {unused.map(({ id, name }) => (
          <Button
            key={id}
            data-closes=""
            aria-describedby={hint}
            onPress={() => {
              onClose(id);
            }}
          >
            {t.format("ui-data-close-name", { name: labels.get(id) ?? name })}
          </Button>
        ))}
      </span>
    </div>
  );
}

/**
 * The question before a close that loses something, saying what (F-300). Like the discard
 * question, it is not part of the Project region, which folds away in a narrow window.
 */
export function CloseDataDialog({
  question,
  onAnswer,
}: {
  readonly question: CloseQuestion | null;
  readonly onAnswer: (close: boolean) => void;
}) {
  const t = useLocalizer();
  return (
    <ModalDialog
      role="alertdialog"
      title={t.format("ui-data-close-title", { name: question?.name ?? "" })}
      isOpen={question !== null}
      isDismissable={false}
      onOpenChange={(open) => {
        if (!open) onAnswer(false);
      }}
    >
      {() => (
        <div className={styles.form}>
          {question?.losses.map((loss) => (
            <p key={loss.kind} className={styles.text}>
              {lossText(t, loss)}
            </p>
          ))}
          <p className={styles.text}>
            {t.format("ui-data-close-final", {
              saved: question?.saved === true ? "yes" : "no",
            })}
          </p>
          <DialogActions>
            {/* The least destructive action takes the focus (APG Alert Dialog). */}
            <Button
              // eslint-disable-next-line jsx-a11y/no-autofocus -- see above
              autoFocus
              onPress={() => {
                onAnswer(false);
              }}
            >
              {t.format("ui-cancel")}
            </Button>
            <Button
              onPress={() => {
                onAnswer(true);
              }}
            >
              {t.format("ui-data-close")}
            </Button>
          </DialogActions>
        </div>
      )}
    </ModalDialog>
  );
}
