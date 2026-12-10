// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Client, RequestFor, StreamInfo } from "@sonarithm/ipc";

/** The stream controls the panel sends. */
type Control = RequestFor<"stream_set" | "stream_stop">;
import { Button, ToggleButton } from "@sonarithm/ui";
import { useEffect, useId, useRef } from "react";

import type { Announcer } from "../announcer/announcer.ts";
import { useLocalizer } from "../i18n.ts";
import styles from "./streams.module.css";

/** What a stream control does, for the message when it fails. */
type Action = "pause" | "resume" | "hide" | "show" | "stop";

/**
 * The open live streams in the status region (B06-T06; A11Y-16, T-14). Each stream is a
 * named group with its status in words and three controls: Pause (pressed while paused:
 * data discarded, notices held), Hide notices (pressed while hidden: logged, not spoken)
 * and Stop. The two toggles send `stream_set` with both flags, so turning one off never
 * lifts the other for a moment. A control that fails says why, assertively.
 *
 * After Stop the focus goes to the next stream's Pause, else the previous one's, else the
 * empty-state text, so it is never dropped (B06-T06 review, as #517's anchor list).
 */
export function StreamsPanel({
  client,
  streams,
  onChange,
  announcer,
}: {
  readonly client: Client | null;
  readonly streams: readonly StreamInfo[];
  /** Gets the open streams after a control. */
  readonly onChange: (streams: readonly StreamInfo[]) => void;
  /** Says a failed control. */
  readonly announcer?: Announcer;
}) {
  const t = useLocalizer();
  const open = streams.filter((stream) => stream.connection !== "stopped");
  const list = useRef<HTMLUListElement>(null);
  const empty = useRef<HTMLParagraphElement>(null);
  // Where the focus goes once a stop's reply is shown: a stream's ID, or the empty text.
  const refocus = useRef<string | null>(null);
  useEffect(() => {
    const target = refocus.current;
    if (target === null) return;
    refocus.current = null;
    if (target === EMPTY) {
      empty.current?.focus();
      return;
    }
    list.current
      ?.querySelector<HTMLElement>(
        `[data-stream="${CSS.escape(target)}"] button`,
      )
      ?.focus();
  }, [streams]);

  const run = (stream: StreamInfo, action: Action, request: Control) => {
    if (client === null) return;
    client.call<"stream_set" | "stream_stop">(request).then(
      (reply) => {
        if (action === "stop") {
          const at = open.findIndex((s) => s.id === stream.id);
          refocus.current = open[at + 1]?.id ?? open[at - 1]?.id ?? EMPTY;
        }
        onChange(reply.streams);
      },
      (failure: unknown) => {
        announcer?.announce({
          text: t.format("ui-stream-control-failed", {
            action,
            target: stream.target,
            detail:
              failure instanceof Error ? failure.message : String(failure),
          }),
          assertive: true,
        });
      },
    );
  };

  if (open.length === 0) {
    return (
      // A focus target after the last stream stops (tabIndex -1: not a Tab stop).
      <p ref={empty} tabIndex={-1} className={styles.empty}>
        {t.format("ui-streams-empty")}
      </p>
    );
  }
  return (
    <ul ref={list} className={styles.list}>
      {open.map((stream) => (
        <StreamRow key={stream.id} stream={stream} run={run} />
      ))}
    </ul>
  );
}

const EMPTY = "\u0000empty";

function StreamRow({
  stream,
  run,
}: {
  readonly stream: StreamInfo;
  readonly run: (stream: StreamInfo, action: Action, request: Control) => void;
}) {
  const t = useLocalizer();
  const status = useId();
  const paused = stream.connection === "paused";
  const hidden = stream.notices === "hidden";
  const set = (action: Action, next: { paused: boolean; hidden: boolean }) => {
    run(stream, action, {
      command: "stream_set",
      args: { id: stream.id, ...next },
    });
  };
  return (
    <li className={styles.stream} data-stream={stream.id}>
      <div role="group" aria-labelledby={status} className={styles.row}>
        <p id={status} className={styles.status}>
          {t.format("ui-stream-status", {
            target: stream.target,
            connection: stream.connection,
            notices: stream.notices,
            received: { number: stream.received },
            invalid: { number: stream.invalid },
          })}
        </p>
        <ToggleButton
          isSelected={paused}
          onChange={(pause) => {
            set(pause ? "pause" : "resume", { paused: pause, hidden });
          }}
        >
          {t.format("ui-stream-pause")}
        </ToggleButton>
        <ToggleButton
          isSelected={hidden}
          onChange={(hide) => {
            set(hide ? "hide" : "show", { paused, hidden: hide });
          }}
        >
          {t.format("ui-stream-hide")}
        </ToggleButton>
        <Button
          onPress={() => {
            run(stream, "stop", {
              command: "stream_stop",
              args: { id: stream.id },
            });
          }}
        >
          {t.format("ui-stream-stop")}
        </Button>
      </div>
    </li>
  );
}
