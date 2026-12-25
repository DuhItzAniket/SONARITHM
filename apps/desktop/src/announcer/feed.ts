// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { AnnouncementInfo, Client, Event } from "@sonarithm/ipc";
import { useEffect, useMemo, useState } from "react";

import type { Announcement, RoutedAnnouncer } from "./announcer.ts";
import type { HistoryEntry } from "./history.ts";
import { append } from "./history.ts";

/**
 * Speaks one app-core announcement and returns what the log should show. A self-voiced
 * announcement was already spoken by SONARITHM, and a muted one came while speech was
 * turned off (B03-T09), so both are only logged (A11Y-19).
 */
export function deliver(
  info: AnnouncementInfo,
  announcer: RoutedAnnouncer,
): AnnouncementInfo {
  if (!info.selfVoiced && !info.muted) {
    announcer.announce({
      text: info.speech,
      assertive: info.assertive,
      passing: info.interrupt,
    });
  }
  return info;
}

/** The announcer the UI speaks with: it follows the speech modality (keyboard §5.5). */
export interface UiAnnouncer extends RoutedAnnouncer {
  /**
   * Says whether speech is on in the app core's effective settings. `null` when the app
   * core could not say: what was known stays, and speech is on when nothing was.
   */
  setSpeech(on: boolean | null): void;
}

/**
 * An announcer that speaks through `announcer` and records each announcement with
 * `record`, so an announcement the UI makes itself reaches the history too (A11Y-24,
 * #502). It keeps `announcer`'s route.
 *
 * With speech off it follows the app core's rule (keyboard §5.5, ADR-0017 "Modality
 * toggles"): a text is recorded and not spoken, except errors and alarms (INFER, OD-30).
 * Until the first `setSpeech` nobody knows, so other texts wait for it. "Speech off" and
 * "Speech on" are the app core's own texts, which do not come through here.
 */
export function logged(
  announcer: RoutedAnnouncer,
  record: (entry: HistoryEntry) => void,
): UiAnnouncer {
  let count = 0;
  let speech: boolean | null = null;
  let held: Announcement[] = [];
  return {
    setSpeech(on) {
      speech = on ?? speech ?? true;
      const waiting = held;
      held = [];
      if (speech) for (const text of waiting) announcer.announce(text);
    },
    get route() {
      return announcer.route;
    },
    setRoute(route) {
      announcer.setRoute(route);
    },
    announce(announcement) {
      const urgent = announcement.assertive || announcement.error === true;
      if (urgent || speech === true) announcer.announce(announcement);
      else if (speech === null) held.push(announcement);
      count += 1;
      record({
        id: `ui-${String(count)}`,
        display: announcement.text,
        ...(announcement.live === undefined ? {} : { live: announcement.live }),
      });
    },
  };
}

/**
 * Connects the announcer to the app core: reads the route from `speech.announcer`, then
 * speaks every event on the `announcements` channel. Returns the announcement history
 * (keyboard §9.1) and the announcer the UI speaks with, which writes to the same history,
 * so everything heard is also in the log whoever said it. That announcer needs to be told
 * whether speech is on ({@link UiAnnouncer.setSpeech}).
 */
export function useAnnouncementFeed(
  client: Client | null,
  announcer: RoutedAnnouncer,
): {
  readonly log: readonly HistoryEntry[];
  readonly announcer: UiAnnouncer;
} {
  const [log, setLog] = useState<readonly HistoryEntry[]>([]);
  const ui = useMemo(
    () =>
      logged(announcer, (entry) => {
        setLog((entries) => append(entries, entry));
      }),
    [announcer],
  );
  useEffect(() => {
    if (client === null) {
      return;
    }
    // A host that cannot read settings keeps the default route (live regions).
    client.call({ command: "settings_get" }).then(
      (settings) => {
        announcer.setRoute(settings.speech.announcer);
      },
      () => undefined,
    );
    return client.subscribe("announcements", (event: Event) => {
      if (event.event === "announcement") {
        const info = deliver(event, announcer);
        setLog((entries) =>
          append(entries, {
            id: `core-${String(info.seq)}`,
            display: info.display,
          }),
        );
      }
    });
  }, [client, announcer]);
  return { log, announcer: ui };
}
