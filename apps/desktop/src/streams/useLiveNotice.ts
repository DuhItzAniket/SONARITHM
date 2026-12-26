// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Client, IpcError } from "@sonarithm/ipc";
import { useEffect, useLayoutEffect, useRef, useState } from "react";

import type { Announcer } from "../announcer/announcer.ts";
import { plainMessage } from "../project/model.ts";

/**
 * The notices that the app core says itself, so the page only shows them: a live window that
 * cannot be played ("Live sound: …", an error), many values outside the range that is heard,
 * and values that were not played. The last two are said over the sound, which only the app
 * core can lower meanwhile.
 */
const SAID_BY_CORE: ReadonlySet<string> = new Set([
  "SNR-APP-074",
  "SNR-APP-103",
  "SNR-APP-104",
]);

/** The last notice about the live sound, and how a new listening begins. */
export interface LiveNotices {
  /** What the app core last reported of the stream listened to; `null` for nothing. */
  readonly notice: IpcError | null;
  /**
   * Call before `live_start`: what comes from now on is about the new listening. Call what
   * it returns with whether it started; if not, the old listening and its notice go on.
   */
  readonly starting: () => (started: boolean) => void;
}

/**
 * The app core's notices about the live sound (`live_notice`, ADR-0017): why a window
 * cannot be played, and that a spec has no window. The last one stays until the next one or
 * the end of the listening. The event names no stream, because only one is heard, and the
 * first can come before `live_start` has answered; so it is kept from the moment that is
 * sent. One that comes with nothing heard is late, and about nothing any more.
 */
export function useLiveNotice({
  client,
  announcer,
  live,
}: {
  readonly client: Client | null;
  readonly announcer: Announcer;
  /** Whether a stream is listened to. */
  readonly live: boolean;
}): LiveNotices {
  const [notice, setNotice] = useState<IpcError | null>(null);
  const now = useRef({ announcer, live, notice });
  useLayoutEffect(() => {
    now.current = { announcer, live, notice };
  });
  /** `live_start` was sent and its state is not shown yet. */
  const pending = useRef(false);
  /** What the page has said since this listening began. */
  const said = useRef(new Set<string>());

  useEffect(() => {
    if (client === null) return;
    return client.subscribe("app", (event) => {
      if (event.event !== "live_notice") return;
      if (!now.current.live && !pending.current) return;
      const { error } = event;
      setNotice(error);
      const text = plainMessage(error.message);
      if (SAID_BY_CORE.has(error.code) || said.current.has(text)) return;
      said.current.add(text);
      now.current.announcer.announce({ text, assertive: false });
    });
  }, [client]);

  useEffect(() => {
    if (live) pending.current = false;
    else if (!pending.current) setNotice(null);
  }, [live]);

  return {
    notice,
    starting: () => {
      const before = now.current.notice;
      const saidBefore = said.current;
      pending.current = true;
      said.current = new Set();
      setNotice(null);
      return (started) => {
        if (started) {
          // Until the new state is shown, unless another stream was heard already.
          pending.current = !now.current.live;
          return;
        }
        pending.current = false;
        said.current = saidBefore;
        setNotice(now.current.live ? before : null);
      };
    },
  };
}
