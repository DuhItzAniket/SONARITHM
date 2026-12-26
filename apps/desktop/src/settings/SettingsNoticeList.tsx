// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Client } from "@sonarithm/ipc";
import { Button } from "@sonarithm/ui";
import { useEffect, useId, useRef, useState } from "react";

import type { Announcer } from "../announcer/announcer.ts";
import { useLocalizer } from "../i18n.ts";
import { aboutOwnSettings, noticesOf, noticeSpeech } from "./notices.ts";
import styles from "./notices.module.css";

/** The notices to show, oldest first; the same words are shown once, however often said. */
export function useSettingsNotices(
  client: Client | null,
  announcer: Announcer,
): {
  readonly shown: readonly string[];
  readonly dismiss: (text: string) => void;
} {
  const t = useLocalizer();
  const [shown, setShown] = useState<readonly string[]>([]);
  useEffect(() => {
    if (client === null) return;
    return noticesOf(client).listen((notice) => {
      const said = noticeSpeech(t, notice);
      announcer.announce(said);
      if (aboutOwnSettings(notice)) {
        setShown((texts) =>
          texts.includes(said.text) ? texts : [...texts, said.text],
        );
      }
    });
  }, [client, announcer, t]);
  return {
    shown,
    dismiss: (text) => {
      setShown((texts) => texts.filter((other) => other !== text));
    },
  };
}

/**
 * What happened to the user's settings, in the Status region until each is dismissed
 * (ADR-0017 "Settings notices"): speech passes, and a file that was replaced or changes that
 * will not last need to be read again. After Dismiss the focus goes to the next notice's
 * button, else the previous one's, else the region, so it is never dropped.
 */
export function SettingsNoticeList({
  notices,
  onDismiss,
}: {
  readonly notices: readonly string[];
  readonly onDismiss: (text: string) => void;
}) {
  const t = useLocalizer();
  const id = useId();
  const section = useRef<HTMLElement>(null);
  if (notices.length === 0) return null;
  const dismiss = (index: number) => {
    const buttons = [
      ...(section.current?.querySelectorAll<HTMLElement>("button") ?? []),
    ];
    const next = buttons[index + 1] ?? buttons[index - 1];
    const region = section.current?.closest<HTMLElement>("[data-region]");
    (next ?? region)?.focus();
    const text = notices[index];
    if (text !== undefined) onDismiss(text);
  };
  return (
    <section ref={section} aria-labelledby={id} className={styles.notices}>
      <h2 id={id} className={styles.heading}>
        {t.format("ui-settings-notices")}
      </h2>
      <ul className={styles.list}>
        {notices.map((text, index) => (
          <li key={text} className={styles.notice}>
            <p id={`${id}-${String(index)}`} className={styles.text}>
              {text}
            </p>
            <Button
              aria-describedby={`${id}-${String(index)}`}
              onPress={() => {
                dismiss(index);
              }}
            >
              {t.format("ui-dismiss")}
            </Button>
          </li>
        ))}
      </ul>
    </section>
  );
}
