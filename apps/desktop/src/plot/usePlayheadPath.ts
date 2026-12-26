// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Client, DatasetSummary } from "@sonarithm/ipc";
import { readView } from "@sonarithm/ipc";
import type { PlayheadPath } from "@sonarithm/viz/playhead";
import { useEffect, useState } from "react";

import type { Range } from "./zoom.ts";

/** The plot the path is for. */
export interface PlayheadPlot {
  readonly dataset: DatasetSummary;
  readonly x: string;
  readonly y: string;
  /** The x range shown, `null` for all of it. */
  readonly range: Range | null;
  readonly pxWidth: number;
}

/** `playhead_map`'s two columns. */
export function pathOf(buffer: ArrayBuffer): PlayheadPath {
  const view = readView(buffer);
  const values = (name: string) => {
    const column = view.columns.find((c) => c.name === name);
    return column?.dataType === "f64" ? column.values : [];
  };
  return { t: values("t"), x: values("x") };
}

/**
 * Which x value of `plot` plays when (B04-T04, `playhead_map`), read again whenever the plot
 * changes or `heard` does: a string that names what is heard, such as the Score and the
 * series that are filtered out. `null` until the answer for this `heard` has come, so a new
 * Score is never shown with the last one's times.
 */
export function usePlayheadPath(
  client: Client,
  plot: PlayheadPlot | null,
  heard: string,
): PlayheadPath | null {
  const [found, setFound] = useState<{
    readonly path: PlayheadPath;
    readonly heard: string;
    readonly dataset: DatasetSummary;
  } | null>(null);
  const dataset = plot?.dataset;
  const { x, y, range, pxWidth } = plot ?? {};
  useEffect(() => {
    if (
      dataset === undefined ||
      x === undefined ||
      y === undefined ||
      range === undefined ||
      pxWidth === undefined
    ) {
      return;
    }
    let current = true;
    client
      .binary({
        command: "playhead_map",
        args: {
          dataset: dataset.id,
          x,
          y,
          range: range === null ? null : { start: range.min, end: range.max },
          pxWidth,
        },
      })
      .then(
        (buffer) => {
          if (current) setFound({ path: pathOf(buffer), heard, dataset });
        },
        // Without an answer there is no playhead; the Status region still says the time.
        () => undefined,
      );
    return () => {
      current = false;
    };
  }, [client, dataset, x, y, range, pxWidth, heard]);
  // A new range or width keeps the path until the finer one comes: its places are the same.
  return found?.heard === heard && found.dataset === dataset
    ? found.path
    : null;
}
