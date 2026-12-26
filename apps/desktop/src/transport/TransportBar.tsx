// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import { Button, ToggleButton, Toolbar } from "@sonarithm/ui";
import type { Ref } from "react";
import { useEffect, useId, useRef, useState } from "react";

import type { Announcer } from "../announcer/announcer.ts";
import { useCommand } from "../commands/context.tsx";
import { useLocalizer } from "../i18n.ts";
import type { TransportIntent } from "./machine.ts";
import { SpeedMenu } from "./SpeedMenu.tsx";
import { SEEK_STEP_S, seekRange } from "./seek.ts";
import { TimeDialog } from "./TimeDialog.tsx";
import styles from "./transport.module.css";
import type { TransportView } from "./useTransport.ts";

/** The intent of Play/Pause in this status: pause while playing, play otherwise. */
export function playPauseIntent(
  status: TransportView["status"],
): TransportIntent {
  return status === "playing" ? { kind: "pause" } : { kind: "play" };
}

/** Looping covers the whole Score; the loop editor (B05) sets other ranges. */
export function loopIntent(
  state: TransportView["state"],
  on: boolean,
): TransportIntent {
  return {
    kind: "loop",
    range: on && state !== null ? { startS: 0, endS: state.durationS } : null,
  };
}

/**
 * The transport toolbar (keyboard §5.3): Play/Pause, Stop and Loop, one Tab stop with
 * arrows inside (APG Toolbar). The buttons show what the app core reports, never what was
 * just pressed (B01-T05), and stay disabled until a Score is loaded. Play/Pause and Loop
 * are also commands, so the palette and the keymap reach them (DL-P06).
 *
 * Without a Score, Play is unavailable but keeps its place in the Tab order: its
 * description says why and what to do, and pressing it says the same (A11Y-18). A button
 * that is only disabled cannot be reached, so nobody could learn the reason from it.
 *
 * Scrubbing without a drag (B06-T06; A11Y-26): Back and Forward move 5 seconds, and
 * "Go to time…" takes a typed time, within the Score, or within the band behind the
 * newest data while live. Back and Forward are relative seeks, so the app core moves
 * from where the playhead really is, and it clamps every seek to the Score or the band.
 * While a live stream is listened to, Play, Pause and Stop work before its first window
 * too; Stop ends the listening ("Listen live"), and the loop is off.
 * Each seek says the position its reply reports, once and politely; repeated seeks keep
 * one history entry (keyboard §9.1; B06-T06 review).
 */
export function TransportBar({
  transport,
  nothing = null,
  announcer,
  playRef,
  onLiveStopped,
}: {
  readonly transport: TransportView;
  /** Why there is nothing to play yet, in words; `null` when there is. */
  readonly nothing?: string | null;
  /** The Play button, for moving the focus to it. */
  readonly playRef?: Ref<HTMLButtonElement>;
  /** Says the position after a seek. */
  readonly announcer?: Announcer;
  /**
   * The Stop button ended the listening to this stream, so it is unavailable now and the
   * focus needs another place.
   */
  readonly onLiveStopped?: (stream: string) => void;
}) {
  const t = useLocalizer();
  const { status, state, intend, seeked } = transport;
  const loaded = state?.loaded === true;
  const live = state?.live === true;
  const usable = loaded || live;
  const looping = state?.loopRange !== null && state?.loopRange !== undefined;
  const [timeOpen, setTimeOpen] = useState(false);
  const why = useId();
  const whySpeed = useId();
  const playPause = () => {
    if (usable) {
      intend(playPauseIntent(status));
    } else if (nothing !== null) {
      // The answer to a press that did nothing, so it is said with speech off too.
      announcer?.announce({ text: nothing, assertive: false, error: true });
    }
  };
  const seek = (seconds: number) => {
    if (loaded) intend({ kind: "seek", seconds });
  };
  const step = (direction: -1 | 1) => {
    if (loaded) intend({ kind: "seekBy", deltaS: direction * SEEK_STEP_S });
  };
  // The position is said from the reply, never guessed from a state that may be 2 s old.
  const said = useRef(seeked?.seq ?? 0);
  useEffect(() => {
    if (seeked === null || seeked.seq === said.current) return;
    said.current = seeked.seq;
    announcer?.announce({
      text: t.format("ui-transport-at", {
        seconds: { number: seeked.positionS, maximumFractionDigits: 1 },
      }),
      assertive: false,
      live: "transport-position",
    });
  }, [seeked, announcer, t]);
  useCommand("transport.back", () => {
    step(-1);
  });
  useCommand("transport.forward", () => {
    step(1);
  });
  useCommand("transport.goToTime", () => {
    if (loaded) setTimeOpen(true);
  });

  useCommand("transport.playPause", playPause);
  useCommand("transport.stop", () => {
    if (usable) intend({ kind: "stop" });
  });
  const stopping = useRef<string | null>(null);
  useEffect(() => {
    const stream = stopping.current;
    if (live || stream === null) return;
    stopping.current = null;
    onLiveStopped?.(stream);
  });
  useCommand("transport.loop", () => {
    if (loaded && !live) intend(loopIntent(state, !looping));
  });

  return (
    <div className={styles.bar}>
      <Toolbar label={t.format("ui-transport")}>
        <Button
          variant="quiet"
          {...(playRef === undefined ? {} : { ref: playRef })}
          aria-disabled={!usable}
          {...(nothing === null ? {} : { "aria-describedby": why })}
          onPress={playPause}
        >
          {t.format(status === "playing" ? "ui-pause" : "ui-play")}
        </Button>
        <Button
          variant="quiet"
          // Enabled even when stopped (it then returns to the start): disabling the focused
          // button after a press would drop the keyboard focus.
          isDisabled={!usable}
          onPress={() => {
            stopping.current = state?.liveStream ?? null;
            intend({ kind: "stop" });
          }}
        >
          {t.format("ui-stop")}
        </Button>
        <ToggleButton
          isSelected={looping}
          isDisabled={!loaded || live}
          onChange={(on) => {
            intend(loopIntent(state, on));
          }}
        >
          {t.format("ui-loop")}
        </ToggleButton>
        <Button
          variant="quiet"
          isDisabled={!loaded}
          onPress={() => {
            step(-1);
          }}
        >
          {t.format("ui-seek-back")}
        </Button>
        <Button
          variant="quiet"
          isDisabled={!loaded}
          onPress={() => {
            step(1);
          }}
        >
          {t.format("ui-seek-forward")}
        </Button>
        <Button
          variant="quiet"
          isDisabled={!loaded}
          onPress={() => {
            setTimeOpen(true);
          }}
        >
          {t.format("ui-go-to-time")}
        </Button>
        <SpeedMenu
          transport={transport}
          whyId={whySpeed}
          {...(announcer === undefined ? {} : { announcer })}
        />
        <TimeDialog
          range={state === null ? { min: 0, max: 0 } : seekRange(state)}
          isOpen={timeOpen}
          onOpenChange={setTimeOpen}
          onGo={seek}
        />
      </Toolbar>
      {nothing !== null && (
        <p id={why} className={styles.why}>
          {nothing}
        </p>
      )}
      {live && (
        <p id={whySpeed} className={styles.why}>
          {t.format("ui-speed-live")}
        </p>
      )}
    </div>
  );
}
