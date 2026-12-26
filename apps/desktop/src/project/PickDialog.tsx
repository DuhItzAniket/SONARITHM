// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import {
  ActionList,
  type ActionItem,
  Button,
  DialogActions,
  ModalDialog,
} from "@sonarithm/ui";

import { useLocalizer } from "../i18n.ts";
import styles from "./project.module.css";

/**
 * A dialog to pick one item of a list, for the palette's commands that need one: a recent
 * project, an unavailable file. It closes first, so what the choice opens gets the focus.
 */
export function PickDialog({
  title,
  empty,
  items,
  isOpen,
  onClose,
  onPick,
}: {
  readonly title: string;
  /** What an empty list says. */
  readonly empty: string;
  readonly items: readonly ActionItem[];
  readonly isOpen: boolean;
  readonly onClose: () => void;
  readonly onPick: (id: ActionItem["id"]) => void;
}) {
  const t = useLocalizer();
  return (
    <ModalDialog
      title={title}
      isOpen={isOpen}
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
    >
      {() => (
        <div className={styles.form}>
          {items.length === 0 ? (
            <p className={styles.text}>{empty}</p>
          ) : (
            <ActionList
              label={title}
              items={items}
              // The dialog exists to pick a row; focus starts on the first (APG Dialog).
              // eslint-disable-next-line jsx-a11y/no-autofocus -- see above
              autoFocus
              onAction={(id) => {
                onClose();
                onPick(id);
              }}
            />
          )}
          <DialogActions>
            <Button
              // eslint-disable-next-line jsx-a11y/no-autofocus -- nothing to pick
              autoFocus={items.length === 0}
              onPress={onClose}
            >
              {t.format("ui-cancel")}
            </Button>
          </DialogActions>
        </div>
      )}
    </ModalDialog>
  );
}
