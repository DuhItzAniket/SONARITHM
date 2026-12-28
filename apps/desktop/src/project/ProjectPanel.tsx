// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { AutosaveInfo, ProjectSummary } from "@sonarithm/ipc";
import { Button } from "@sonarithm/ui";
import type { ReactNode, Ref } from "react";
import { useId } from "react";

import { useLocalizer } from "../i18n.ts";
import {
  plainMessage,
  projectName,
  projectNotes,
  unavailable,
  unsavedText,
} from "./model.ts";
import styles from "./project.module.css";

/**
 * Work that earlier sessions left when they did not close properly: one button to recover
 * each, and one to delete them all, which asks first ({@link DiscardDialog}). It is a
 * part of the region, not a dialog, so it never takes the focus at start.
 */
function Recovery({
  offers,
  onRecover,
  onDiscard,
}: {
  readonly offers: readonly AutosaveInfo[];
  readonly onRecover: (id: number) => void;
  readonly onDiscard: () => void;
}) {
  const t = useLocalizer();
  const heading = useId();
  const count = { number: offers.length };
  const time = new Intl.DateTimeFormat(t.locale, {
    dateStyle: "medium",
    timeStyle: "short",
  });
  return (
    <section aria-labelledby={heading} className={styles.section}>
      <h4 id={heading} className={styles.heading}>
        {t.format("ui-recovery-title")}
      </h4>
      <p className={styles.text}>{t.format("ui-recovery-offer")}</p>
      {offers.map(({ id, modifiedS }) => (
        <Button
          key={id}
          onPress={() => {
            onRecover(id);
          }}
        >
          {t.format("ui-recovery-recover", {
            time: time.format(modifiedS * 1000),
          })}
        </Button>
      ))}
      <Button onPress={onDiscard}>
        {t.format("ui-recovery-discard", { count })}
      </Button>
    </section>
  );
}

/**
 * The Project region (B05-T09): the project's name, whether it has unsaved changes in
 * words, work to recover, data that is unavailable with Check and relink for each file, and
 * the app core's notes. The project tree is B03's.
 */
export function ProjectPanel({
  project,
  offers,
  headingRef,
  onRecover,
  onDiscard,
  onRelink,
  children,
}: {
  /** The project; `null` until the app core has described it. */
  readonly project: ProjectSummary | null;
  readonly offers: readonly AutosaveInfo[];
  /** The name's heading, which takes the focus when a control it was on has gone. */
  readonly headingRef: Ref<HTMLHeadingElement>;
  readonly onRecover: (id: number) => void;
  /** Asks whether to delete the recovered work. */
  readonly onDiscard: () => void;
  /** Checks the linked file of the dataset `id`. */
  readonly onRelink: (id: string) => void;
  readonly children?: ReactNode;
}) {
  const t = useLocalizer();
  const ids = useId();
  const missing = project === null ? [] : unavailable(project);
  const notes = project === null ? [] : projectNotes(project);
  return (
    <div className={styles.panel}>
      <div>
        <h3
          ref={headingRef}
          tabIndex={-1}
          data-lands-else=""
          className={styles.name}
        >
          {projectName(t, project)}
        </h3>
        {project !== null && (
          <p className={styles.text}>{unsavedText(t, project)}</p>
        )}
      </div>
      {offers.length > 0 && (
        <Recovery offers={offers} onRecover={onRecover} onDiscard={onDiscard} />
      )}
      {missing.length > 0 && (
        <section
          aria-labelledby={`${ids}-unavailable`}
          className={styles.section}
        >
          <h4 id={`${ids}-unavailable`} className={styles.heading}>
            {t.format("ui-project-unavailable")}
          </h4>
          <ul className={styles.list}>
            {missing.map(({ id, name }) => (
              <li key={id}>
                <span id={`${ids}-${id}`} className={styles.file}>
                  {name}
                </span>
                <Button
                  // "This file" is the one named above it.
                  aria-describedby={`${ids}-${id}`}
                  onPress={() => {
                    onRelink(id);
                  }}
                >
                  {t.format("ui-project-relink")}
                </Button>
              </li>
            ))}
          </ul>
        </section>
      )}
      {notes.length > 0 && (
        <section aria-labelledby={`${ids}-notes`} className={styles.section}>
          <h4 id={`${ids}-notes`} className={styles.heading}>
            {t.format("ui-project-notes")}
          </h4>
          <ul className={styles.list}>
            {notes.map(({ code, message }) => (
              <li key={`${code} ${message}`} className={styles.text}>
                {plainMessage(message)}
              </li>
            ))}
          </ul>
        </section>
      )}
      {children}
    </div>
  );
}
