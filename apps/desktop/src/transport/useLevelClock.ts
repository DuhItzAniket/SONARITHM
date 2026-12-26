// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

/**
 * Reads the meter frames for the level meter, and nothing else: a frame is never spoken
 * (ADR-0017 "Meter frames"), so this file has no way to speak. A test checks that.
 */
import type { Client } from "@sonarithm/ipc";
import { useEffect, useState } from "react";

import { LevelClock, type LevelContext } from "./level.ts";

/** How often the meter looks again while it plays, for what shows without a frame. */
const LOOK_MS = 250;

const now = () => performance.now() / 1000;

/** The level clock for one connection. */
export function useLevelClock(
  client: Client | null,
  context: LevelContext,
): LevelClock {
  const [clock] = useState(() => new LevelClock());
  const {
    status,
    loaded,
    liveStream,
    liveWaiting,
    quiet,
    sonification,
    sound,
  } = context;
  useEffect(() => {
    clock.update(
      { status, loaded, liveStream, liveWaiting, quiet, sonification, sound },
      now(),
    );
  }, [
    clock,
    status,
    loaded,
    liveStream,
    liveWaiting,
    quiet,
    sonification,
    sound,
  ]);
  useEffect(
    () =>
      client?.meters((frame) => {
        clock.frame(frame, now());
      }),
    [client, clock],
  );
  const playing = status === "playing";
  useEffect(() => {
    if (!playing) return;
    const looking = setInterval(() => {
      clock.tick(now());
    }, LOOK_MS);
    return () => {
      clearInterval(looking);
    };
  }, [clock, playing]);
  return clock;
}
