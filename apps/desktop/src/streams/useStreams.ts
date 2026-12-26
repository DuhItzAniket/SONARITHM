// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Client, Event, StreamInfo } from "@sonarithm/ipc";
import { useCallback, useEffect, useState } from "react";

/** How often the open streams' counts are read while any is open. */
const POLL_MS = 2000;

/**
 * The open live streams (B06-T06; A11Y-16), as the app core reports them (`stream_list`).
 * Rust owns them (09 §3): the list is read again after every control, whenever a stream
 * announcement arrives (connected, lost, a notice), and every 2 s while one is open, for
 * its message counts. `set` takes a control's reply. A new spec is another reason to read
 * it: `playable` says whether the spec plays a stream.
 */
export function useStreams(
  client: Client | null,
  /** The session's spec. */
  specText: string | null,
): {
  readonly streams: readonly StreamInfo[];
  readonly set: (streams: readonly StreamInfo[]) => void;
} {
  const [streams, setStreams] = useState<readonly StreamInfo[]>([]);
  const refresh = useCallback(() => {
    if (client === null) return;
    client.call({ command: "stream_list" }).then(
      (reply) => {
        setStreams(reply.streams);
      },
      () => undefined,
    );
  }, [client]);
  useEffect(() => {
    if (client === null) return;
    refresh();
    return client.subscribe("announcements", (event: Event) => {
      if (event.event === "announcement" && event.class === "stream") {
        refresh();
      }
    });
  }, [client, refresh]);
  useEffect(() => {
    refresh();
  }, [specText, refresh]);
  const open = streams.some((stream) => stream.connection !== "stopped");
  useEffect(() => {
    if (!open) return;
    const timer = window.setInterval(refresh, POLL_MS);
    return () => {
      window.clearInterval(timer);
    };
  }, [open, refresh]);
  return { streams, set: setStreams };
}
