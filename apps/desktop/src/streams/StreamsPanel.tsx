// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Client, StreamInfo } from "@sonarithm/ipc";
import { Button, ToggleButton } from "@sonarithm/ui";
import { useId } from "react";

import { useLocalizer } from "../i18n.ts";
import styles from "./streams.module.css";

/**
 * The open live streams in the status region (B06-T06; A11Y-16, T-14). Each stream is a
 * named group with its status in words and three controls: Pause (pressed while paused:
 * data discarded, notices held), Hide notices (pressed while hidden: logged, not spoken)
 * and Stop. The app core's `stream_resume` lifts both pause and hide, so turning one off
 * resumes and then puts the other back.
 */
export function StreamsPanel({
  client,
  streams,
  onChange,
}: {
  readonly client: Client | null;
  readonly streams: readonly StreamInfo[];
  /** Gets the open streams after a control. */
  readonly onChange: (streams: readonly StreamInfo[]) => void;
}) {
  const t = useLocalizer();
  const open = streams.filter((stream) => stream.connection !== "stopped");
  if (open.length === 0) {
    return <p className={styles.empty}>{t.format("ui-streams-empty")}</p>;
  }
  return (
    <ul className={styles.list}>
      {open.map((stream) => (
        <StreamRow
          key={stream.id}
          client={client}
          stream={stream}
          onChange={onChange}
        />
      ))}
    </ul>
  );
}

function StreamRow({
  client,
  stream,
  onChange,
}: {
  readonly client: Client | null;
  readonly stream: StreamInfo;
  readonly onChange: (streams: readonly StreamInfo[]) => void;
}) {
  const t = useLocalizer();
  const status = useId();
  const paused = stream.connection === "paused";
  const hidden = stream.notices === "hidden";
  const send = async (
    command: "stream_pause" | "stream_resume" | "stream_hide" | "stream_stop",
  ) => {
    if (client === null) return null;
    const reply = await client.call({ command, args: { id: stream.id } });
    return reply.streams;
  };
  const run = (steps: readonly Parameters<typeof send>[0][]) => {
    void (async () => {
      let latest: readonly StreamInfo[] | null = null;
      for (const step of steps) latest = await send(step);
      if (latest !== null) onChange(latest);
    })().catch(() => undefined);
  };
  return (
    <li className={styles.stream}>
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
            // Resume lifts the hide too, so it is put back.
            run(
              pause
                ? ["stream_pause"]
                : hidden
                  ? ["stream_resume", "stream_hide"]
                  : ["stream_resume"],
            );
          }}
        >
          {t.format("ui-stream-pause")}
        </ToggleButton>
        <ToggleButton
          isSelected={hidden}
          onChange={(hide) => {
            run(
              hide
                ? ["stream_hide"]
                : paused
                  ? ["stream_resume", "stream_pause"]
                  : ["stream_resume"],
            );
          }}
        >
          {t.format("ui-stream-hide")}
        </ToggleButton>
        <Button
          onPress={() => {
            run(["stream_stop"]);
          }}
        >
          {t.format("ui-stream-stop")}
        </Button>
      </div>
    </li>
  );
}
