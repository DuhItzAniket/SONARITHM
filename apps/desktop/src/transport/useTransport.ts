// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Client, RequestFor, TransportState } from "@sonarithm/ipc";
import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import type { Actor, SnapshotFrom } from "xstate";
import { createActor } from "xstate";

import type { ShownStatus, TransportIntent } from "./machine.ts";
import { askedSpeed, requestFor, transportMachine } from "./machine.ts";

/** The app-core commands whose reply is the transport state. */
type TransportCommand =
  | "transport_state"
  | "transport_play"
  | "transport_pause"
  | "transport_stop"
  | "transport_seek"
  | "transport_seek_by"
  | "transport_set_speed"
  | "transport_set_loop";

/** What the transport UI reads and does. */
export interface TransportView {
  /** The status the app core last reported; `unknown` before the first report. */
  readonly status: ShownStatus;
  /** The app core's last state, or `null` before the first report. */
  readonly state: TransportState | null;
  /** Sends an intent; the status changes only when the app core reports it. */
  readonly intend: (intent: TransportIntent) => void;
  /** Takes a state that another command than the transport's own replied with. */
  readonly take: (state: TransportState) => void;
  /** Where the last seek went, from its reply; `seq` counts seeks. */
  readonly seeked: { readonly seq: number; readonly positionS: number } | null;
  /** The speed the last change gave; `null` in `speed` when it was refused. */
  readonly sped: { readonly seq: number; readonly speed: number | null } | null;
  /** The speed asked for and not yet answered. */
  readonly askedSpeed: number | null;
}

/**
 * The transport machine for one connection: it asks for the state at once, follows the
 * `clock` channel's anchors, and sends the user's intents (B01-T05).
 */
export function useTransport(
  client: Client | null,
  /**
   * Runs before every Play: what Play must wait for (a compile of corrected data, F-246).
   * `false` when playback must not start after all, since it was stopped meanwhile.
   */
  beforePlay?: () => Promise<boolean>,
): TransportView {
  const ready = useRef(beforePlay);
  useLayoutEffect(() => {
    ready.current = beforePlay;
  });
  const actor = useRef<Actor<typeof transportMachine> | null>(null);
  const [snapshot, setSnapshot] = useState<SnapshotFrom<
    typeof transportMachine
  > | null>(null);

  useEffect(() => {
    if (client === null) {
      return;
    }
    const running = createActor(transportMachine, {
      input: {
        send: async (intent) => {
          const go =
            intent.kind !== "play" || (await ready.current?.()) !== false;
          // Every transport command replies with the authoritative state (09 §2.1).
          return client.call(
            requestFor(
              go ? intent : { kind: "state" },
            ) as RequestFor<TransportCommand>,
          );
        },
      },
    });
    const subscription = running.subscribe(setSnapshot);
    running.start();
    actor.current = running;
    running.send({ type: "intent", intent: { kind: "state" } });
    const stopClock = client.subscribe("clock", (event) => {
      if (event.event === "clock") {
        running.send({ type: "authority", state: event.transport });
      }
    });
    return () => {
      stopClock();
      subscription.unsubscribe();
      running.stop();
      actor.current = null;
    };
  }, [client]);

  const intend = useCallback((intent: TransportIntent) => {
    actor.current?.send({ type: "intent", intent });
  }, []);

  const take = useCallback((state: TransportState) => {
    actor.current?.send({ type: "authority", state });
  }, []);

  const value = snapshot?.value as { status: ShownStatus } | undefined;
  return {
    status: value?.status ?? "unknown",
    state: snapshot?.context.authority ?? null,
    intend,
    take,
    seeked: snapshot?.context.seeked ?? null,
    sped: snapshot?.context.sped ?? null,
    askedSpeed: snapshot === null ? null : askedSpeed(snapshot.context),
  };
}
