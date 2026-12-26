// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import { open } from "@tauri-apps/plugin-dialog";
import { Button, DialogActions, ModalDialog, TextField } from "@sonarithm/ui";
import { useRef, useState } from "react";

import { useLocalizer } from "../i18n.ts";
import styles from "./open.module.css";
import { isImage, openOptions } from "./model.ts";

/** A failure's text, and a key that tells repeated failures apart (so each is said). */
interface Failure {
  readonly text: string;
  readonly key: number;
}

/**
 * "Open…" (`file.open`, Ctrl+O; C01-T13, B05-T09): a project, data or chart file, by its path or from the OS
 * open dialog (ADR-0033's amendment: one file, no folder). The app core checks the path; the dialog shows only what the app core says, which names the file
 * alone (rule 9). A project
 * replaces the session, so its unsaved changes are asked about over this dialog.
 */
export function OpenFileDialog({
  isOpen,
  onClose,
  onOpen,
}: {
  readonly isOpen: boolean;
  readonly onClose: () => void;
  /**
   * Opens the file at `path`; rejects with what to say when it cannot. `false` when the
   * user cancelled a question on the way: the dialog then stays as it was.
   */
  readonly onOpen: (path: string) => Promise<boolean>;
}) {
  const t = useLocalizer();
  const [path, setPath] = useState("");
  const [failure, setFailureState] = useState<Failure | null>(null);
  const count = useRef(0);
  const setFailure = (text: string | null) => {
    count.current += 1;
    setFailureState(text === null ? null : { text, key: count.current });
  };
  // A press while a file is opening does nothing; no button is disabled under the focus.
  const busy = useRef(false);

  const close = () => {
    setPath("");
    setFailure(null);
    onClose();
  };

  const submit = (chosen: string) => {
    const trimmed = chosen.trim();
    if (busy.current || trimmed === "") return;
    if (isImage(trimmed)) {
      setFailure(t.format("ui-open-image-refused"));
      return;
    }
    busy.current = true;
    onOpen(trimmed).then(
      (opened) => {
        busy.current = false;
        if (opened) close();
      },
      (error: unknown) => {
        busy.current = false;
        setFailure(error instanceof Error ? error.message : String(error));
      },
    );
  };

  const choose = () => {
    if (busy.current) return;
    open(
      openOptions(t.format("ui-open-title"), {
        all: t.format("ui-open-filter-all"),
        data: t.format("ui-open-filter-data"),
        chart: t.format("ui-open-filter-chart"),
        project: t.format("ui-open-filter-project"),
      }),
    ).then(
      (chosen) => {
        // A cancelled dialog changes nothing; a chosen file opens at once.
        if (typeof chosen !== "string") return;
        setPath(chosen);
        submit(chosen);
      },
      (error: unknown) => {
        setFailure(error instanceof Error ? error.message : String(error));
      },
    );
  };

  return (
    <ModalDialog
      title={t.format("ui-open-title")}
      isOpen={isOpen}
      onOpenChange={(next) => {
        if (!next) close();
      }}
    >
      {(dismiss) => (
        <form
          className={styles.form}
          onSubmit={(event) => {
            event.preventDefault();
            submit(path);
          }}
        >
          <TextField
            label={t.format("ui-open-path")}
            description={t.format("ui-open-path-hint")}
            value={path}
            onChange={setPath}
            isRequired
            // The dialog exists to name the file; focus starts in its field (APG Dialog).
            // eslint-disable-next-line jsx-a11y/no-autofocus -- see above
            autoFocus
            spellCheck="false"
            autoComplete="off"
          />
          <Button onPress={choose}>{t.format("ui-open-choose")}</Button>
          {failure !== null && (
            <p key={failure.key} role="alert" className={styles.failure}>
              {failure.text}
            </p>
          )}
          <DialogActions>
            <Button onPress={dismiss}>{t.format("ui-cancel")}</Button>
            <Button type="submit">{t.format("ui-open-open")}</Button>
          </DialogActions>
        </form>
      )}
    </ModalDialog>
  );
}
