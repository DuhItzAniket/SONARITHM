// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type {
  Client,
  DatasetSummary,
  ProjectSummary,
  RelinkReason,
} from "@sonarithm/ipc";
import { Button, DialogActions, ModalDialog } from "@sonarithm/ui";
import { useRef, useState } from "react";

import type { Announcer } from "../announcer/announcer.ts";
import { useLocalizer } from "../i18n.ts";
import type { SaveFailure } from "./flow.ts";
import styles from "./project.module.css";

/** The dialog's first sentence, by why the data could not be verified (RFC-0008 §12 to §14). */
const LEAD = {
  olderBuild: "ui-relink-older",
  changed: "ui-relink-changed",
  readDifferently: "ui-relink-read-differently",
  unchanged: "ui-relink-unchanged",
} as const satisfies Record<RelinkReason, string>;

/** What `dataset_relink_check` found, and the dataset it was asked about. */
export interface RelinkCheck {
  readonly id: string;
  readonly name: string;
  readonly rows: number;
  readonly recordedRows: number;
  readonly reason: RelinkReason;
}

/** Checking and relinking one unavailable dataset at a time. */
export interface Relinking {
  readonly check: RelinkCheck | null;
  readonly failure: SaveFailure | null;
  /** Reads the file again, then asks with what it found. */
  readonly start: (id: string) => void;
  readonly confirm: () => void;
  readonly cancel: () => void;
}

/**
 * Check and relink (RFC-0008 §6, ADR-0017 "Relinking linked data"): the app core reads the
 * file again and nothing uses it until the user has heard what differs and chosen Relink.
 */
export function useRelink(
  client: Client | null,
  announcer: Announcer,
  onRelinked: (project: ProjectSummary, dataset: DatasetSummary) => void,
): Relinking {
  const [check, setCheck] = useState<RelinkCheck | null>(null);
  const [failure, setFailure] = useState<SaveFailure | null>(null);
  // A press while a file is being read does nothing; no button is disabled under the focus.
  const busy = useRef(false);
  const text = (error: unknown) =>
    error instanceof Error ? error.message : String(error);
  return {
    check,
    failure,
    start: (id) => {
      if (client === null || busy.current) return;
      busy.current = true;
      client
        .call({ command: "dataset_relink_check", args: { id } })
        .then(
          ({ name, rows, recordedRows, reason }) => {
            setFailure(null);
            setCheck({ id, name, rows, recordedRows, reason });
          },
          // A refused check opens no dialog (ADR-0017); the message names the file alone.
          (error: unknown) => {
            announcer.announce({ text: text(error), assertive: true });
          },
        )
        .finally(() => {
          busy.current = false;
        });
    },
    confirm: () => {
      if (client === null || check === null || busy.current) return;
      busy.current = true;
      client
        .call({ command: "dataset_relink", args: { id: check.id } })
        .then(
          // The app core says that it is relinked, and how to undo it.
          ({ project, dataset }) => {
            setCheck(null);
            onRelinked(project, dataset);
          },
          (error: unknown) => {
            setFailure((last) => ({
              text: text(error),
              key: (last?.key ?? 0) + 1,
            }));
          },
        )
        .finally(() => {
          busy.current = false;
        });
    },
    cancel: () => {
      setCheck(null);
    },
  };
}

/**
 * The relink question: what differs, in words, and what relinking changes. Cancel has the
 * focus, and Escape is Cancel.
 */
export function RelinkDialog({ relinking }: { readonly relinking: Relinking }) {
  const t = useLocalizer();
  const { check, failure, confirm, cancel } = relinking;
  return (
    <ModalDialog
      role="alertdialog"
      title={t.format("ui-relink-title", { name: check?.name ?? "" })}
      text={
        check !== null && (
          <>
            <p>
              {t.format(LEAD[check.reason])}{" "}
              {check.reason === "unchanged"
                ? t.format("ui-relink-rows-same", {
                    rows: { number: check.rows },
                  })
                : t.format("ui-relink-rows", {
                    rows: { number: check.rows },
                    total: { number: check.recordedRows },
                  })}
              {check.rows !== check.recordedRows &&
                ` ${t.format("ui-relink-rows-differ")}`}
            </p>
            <p>
              {t.format(
                check.reason === "unchanged"
                  ? "ui-relink-effect-unchanged"
                  : "ui-relink-effect",
              )}
            </p>
          </>
        )
      }
      isOpen={check !== null}
      isDismissable={false}
      onOpenChange={(open) => {
        if (!open) cancel();
      }}
    >
      {() =>
        check !== null && (
          <div className={styles.form}>
            {failure !== null && (
              <p key={failure.key} role="alert" className={styles.failure}>
                {failure.text}
              </p>
            )}
            <DialogActions>
              {/* The least destructive action takes the focus (APG Alert Dialog). */}
              <Button
                // eslint-disable-next-line jsx-a11y/no-autofocus -- see above
                autoFocus
                onPress={cancel}
              >
                {t.format("ui-cancel")}
              </Button>
              <Button onPress={confirm}>{t.format("ui-relink-relink")}</Button>
            </DialogActions>
          </div>
        )
      }
    </ModalDialog>
  );
}
