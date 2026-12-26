// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Client, LiveSound, StreamInfo } from "@sonarithm/ipc";
import { useRef, useState } from "react";

import type { Announcer } from "../announcer/announcer.ts";
import { useLocalizer } from "../i18n.ts";
import type { SpecStore } from "../spec/store.ts";
import type { TransportView } from "../transport/useTransport.ts";
import type { Begin, SetupRequest } from "./ListenDialog.tsx";
import { streamName, streamRead } from "./model.ts";
import type { LiveNotices } from "./useLiveNotice.ts";

/** Listening to a live stream: what the Streams tab and the palette do. */
export interface Listening {
  /**
   * Starts listening to `stream`, or ends it when it is the one heard. When the spec does
   * not play it, the setup opens instead.
   */
  readonly toggle: (stream: StreamInfo) => void;
  /** Opens the setup, also for a stream the spec plays already. */
  readonly setUp: (stream: StreamInfo) => void;
  /** The setup that is open. */
  readonly request: SetupRequest | null;
  readonly begin: Begin;
  readonly closeSetup: () => void;
}

const messageOf = (error: unknown) =>
  error instanceof Error ? error.message : String(error);

/**
 * Starting and ending "Listen live" (ADR-0017). The app core says what happens ("Listening
 * live to…"), so nothing is said here but a control that failed. Its reply goes to the
 * transport at once, so a button that is read again already has its new state.
 */
export function useListening({
  client,
  announcer,
  transport,
  store,
  beforePlay,
  dropCompile,
  onRestored,
  starting,
}: {
  readonly client: Client | null;
  readonly announcer: Announcer;
  readonly transport: Pick<TransportView, "state" | "take">;
  readonly store: SpecStore | null;
  /** Waits for a compile that is due; `false` when all audio was stopped meanwhile. */
  readonly beforePlay: () => Promise<boolean>;
  /** Drops a compile of the old spec that is due; what it returns asks for it again. */
  readonly dropCompile: () => () => void;
  /** The old spec is back, because listening did not start after all. */
  readonly onRestored: () => void;
  /** Says that listening begins; what it returns takes whether it did. */
  readonly starting: LiveNotices["starting"];
}): Listening {
  const t = useLocalizer();
  const [request, setRequest] = useState<SetupRequest | null>(null);
  const busy = useRef(false);

  /** `false` when all audio was stopped before it began. */
  const listen = async (stream: StreamInfo): Promise<boolean> => {
    if (client === null || !(await beforePlay())) return false;
    const started = starting();
    try {
      transport.take(
        await client.call({
          command: "live_start",
          args: { stream: stream.id, play: true },
        }),
      );
    } catch (error) {
      started(false);
      throw error;
    }
    started(true);
    return true;
  };
  const end = async () => {
    if (client === null) return;
    transport.take(await client.call({ command: "live_stop" }));
  };
  const setUpNow = async (stream: StreamInfo) => {
    if (client === null || store === null) return;
    const first = await client.call({
      command: "stream_fields",
      args: { id: stream.id },
    });
    const { text } = store.snapshot();
    setRequest({
      stream,
      first,
      canKeep: !stream.playable && streamRead(text) !== null,
      replaces: text !== null,
    });
  };
  /** Runs one control at a time and says why it failed. */
  const run = (
    stream: StreamInfo,
    action: "listen" | "stop-listening",
    work: () => Promise<unknown>,
  ) => {
    if (busy.current) return;
    busy.current = true;
    work()
      .catch((error: unknown) => {
        announcer.announce({
          text: t.format("ui-stream-control-failed", {
            action,
            target: streamName(t, stream),
            detail: messageOf(error),
          }),
          assertive: true,
        });
      })
      .finally(() => {
        busy.current = false;
      });
  };

  return {
    toggle: (stream) => {
      const { state } = transport;
      if (state?.live === true && state.liveStream === stream.id) {
        run(stream, "stop-listening", end);
      } else {
        run(stream, "listen", () =>
          stream.playable ? listen(stream) : setUpNow(stream),
        );
      }
    },
    setUp: (stream) => {
      run(stream, "listen", () => setUpNow(stream));
    },
    request,
    begin: async (
      stream: StreamInfo,
      sound: LiveSound | null,
      cancelled: () => boolean,
    ) => {
      if (store === null) return null;
      const askAgain = dropCompile();
      const failed = (cause: string, restored: boolean) =>
        t.format("ui-quick-failed", {
          cause,
          restored: restored ? "yes" : "no",
        });
      const { refused, undoable } = await store.live({
        stream: stream.id,
        sound,
      });
      if (refused !== null) {
        askAgain();
        return failed(refused.message, true);
      }
      let cause: string | null = null;
      try {
        if (!cancelled() && (await listen(stream))) {
          if (!cancelled()) return null;
          await end();
        }
      } catch (error) {
        cause = messageOf(error);
      }
      // Nothing is heard, so the person has the spec they had, as after "Choose what to
      // hear".
      const restored = !undoable || (await store.undo()).kind === "stepped";
      askAgain();
      onRestored();
      return cause === null ? null : failed(cause, restored);
    },
    closeSetup: () => {
      setRequest(null);
    },
  };
}
