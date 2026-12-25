// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { AnnouncementInfo, Client, Event } from "@sonarithm/ipc";
import { useEffect, useMemo, useState } from "react";

import type { RoutedAnnouncer } from "./announcer.ts";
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

/**
 * An announcer that speaks through `announcer` and records each announcement with
 * `record`, so an announcement the UI makes itself reaches the history too (A11Y-24,
 * #502). It keeps `announcer`'s route.
 */
export function logged(
  announcer: RoutedAnnouncer,
  record: (entry: HistoryEntry) => void,
): RoutedAnnouncer {
  let count = 0;
  return {
    get route() {
      return announcer.route;
    },
    setRoute(route) {
      announcer.setRoute(route);
    },
    announce(announcement) {
      announcer.announce(announcement);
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
 * so everything heard is also in the log whoever said it.
 */
export function useAnnouncementFeed(
  client: Client | null,
  announcer: RoutedAnnouncer,
): {
  readonly log: readonly HistoryEntry[];
  readonly announcer: RoutedAnnouncer;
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
