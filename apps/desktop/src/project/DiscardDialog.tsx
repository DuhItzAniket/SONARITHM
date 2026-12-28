// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import { Button, DialogActions, ModalDialog } from "@sonarithm/ui";

import { useLocalizer } from "../i18n.ts";

/**
 * Whether to delete the work earlier sessions left, which cannot be undone. The Project
 * region's button opens it, but it is not part of the region: that one folds away when the
 * window gets narrower, and an open question must not go with it (F-238).
 */
export function DiscardDialog({
  isOpen,
  sessions,
  onAnswer,
}: {
  readonly isOpen: boolean;
  /** How many sessions left work. */
  readonly sessions: number;
  readonly onAnswer: (discard: boolean) => void;
}) {
  const t = useLocalizer();
  return (
    <ModalDialog
      role="alertdialog"
      title={t.format("ui-recovery-discard-title")}
      text={
        <p>
          {t.format("ui-recovery-discard-body", {
            count: { number: sessions },
          })}
        </p>
      }
      isOpen={isOpen}
      isDismissable={false}
      onOpenChange={(open) => {
        if (!open) onAnswer(false);
      }}
    >
      {() => (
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
            {t.format("ui-recovery-discard-now")}
          </Button>
        </DialogActions>
      )}
    </ModalDialog>
  );
}
