// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import { Button, DialogActions, ModalDialog } from "@sonarithm/ui";

import { LOG_LIMIT } from "../announcer/history.ts";
import { displayChord } from "../commands/chords.ts";
import { useAvailableCommands, useCommands } from "../commands/context.tsx";
import { useLocalizer } from "../i18n.ts";
import styles from "./help.module.css";
import type { HelpTopic } from "./topics.ts";
import { HELP, worksAt } from "./topics.ts";

/** What the help explains, and whether it was asked for inside a dialog. */
export interface HelpRequest {
  readonly topic: HelpTopic;
  readonly inDialog: boolean;
}

/** One key and what it does, both in words. */
interface Row {
  readonly id: string;
  readonly does: string;
  readonly key: string;
}

/**
 * F1: what the focused place is, and its keys (KB-09, A11Y-30; keyboard §5.17). The keys the
 * place's control has by itself come first, then its commands with their current bindings, so
 * a remapped key is right here too. A command whose key works only elsewhere, such as one of
 * the explorer's, is shown without it: the palette runs it from anywhere.
 *
 * The focus starts on the dialog itself, so no child takes it (`autoFocus`), and the screen
 * reader reads the text as it reads any dialog: nothing is announced, and speech off changes
 * nothing. Closing it gives the focus back to where F1 was pressed, in a dialog too.
 */
export function HelpDialog({
  request,
  onClose,
}: {
  /** `null` while closed. */
  readonly request: HelpRequest | null;
  readonly onClose: () => void;
}) {
  const t = useLocalizer();
  const registry = useCommands();
  const commands = useAvailableCommands();
  const topic = request?.topic ?? "app";
  const { keys = [], scope, commands: ids = [], mode } = HELP[topic];
  const primary = registry.platform === "mac" ? "Cmd" : "Ctrl";
  const rows: Row[] = [
    ...keys.map(({ key, does }) => ({
      id: `${key} ${does}`,
      does: t.format(does),
      key: t.format(key, { primary }),
    })),
    ...commands
      .filter(({ spec }) => spec.scope === scope || ids.includes(spec.id))
      .map(({ spec, bindings }) => ({
        id: spec.id,
        does: t.format(spec.name),
        key:
          bindings.length === 0 || !worksAt(spec.scope, scope)
            ? t.format("ui-help-in-palette")
            : bindings
                .map((chord) => displayChord(chord, registry.platform))
                .join(", "),
      })),
  ];
  const shortcuts = registry.bindings("help.keyboard")[0];
  const reading = (
    <p className={styles.text}>{t.format("ui-help-reading-mode")}</p>
  );
  return (
    <ModalDialog
      title={t.format("ui-help-title", {
        place: t.format(`ui-help-${topic}`),
      })}
      isOpen={request !== null}
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
    >
      {(close) => (
        <div className={styles.help}>
          {mode === "first" && reading}
          <p className={styles.text}>
            {t.format(`ui-help-${topic}-about`, {
              limit: { number: LOG_LIMIT },
            })}
          </p>
          {rows.length > 0 && (
            <>
              <h3 className={styles.heading}>{t.format("ui-help-keys")}</h3>
              <dl className={styles.keys}>
                {rows.map(({ id, does, key }) => (
                  <div key={id} className={styles.row}>
                    <dt>{does}</dt>
                    <dd className={styles.key}>{key}</dd>
                  </div>
                ))}
              </dl>
            </>
          )}
          {mode === "last" && reading}
          {/* Neither key works in a dialog, so it would be no use there. */}
          {request?.inDialog === false && shortcuts !== undefined && (
            <p className={styles.text}>
              {t.format("ui-help-all-shortcuts", {
                keys: displayChord(shortcuts, registry.platform),
              })}
            </p>
          )}
          <DialogActions>
            <Button onPress={close}>{t.format("ui-close")}</Button>
          </DialogActions>
        </div>
      )}
    </ModalDialog>
  );
}
