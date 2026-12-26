// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import { useEffect, useId, useRef, useState } from "react";
import uPlot from "uplot";
import "uplot/dist/uPlot.min.css";

import type { PlayheadClock, PlayheadPath } from "./playhead.ts";
import { followPlayhead, placeOnPath } from "./playhead.ts";
import head from "./playhead.module.css";
import styles from "./plot.module.css";
import { dashFor, seriesToken } from "./series.ts";

/**
 * The plot's summary from the NavTree (08 §2, A11Y-01): the L1 sentence names the plot, the
 * L2 paragraph describes it. Until the explorer (B03-T09) passes them in, callers build them
 * from the dataset.
 */
export interface PlotSummary {
  /** L1: what the plot is, in one sentence ("Temperature over 2026, 365 days"). */
  readonly l1: string;
  /** L2: the overview a reader needs first: series, ranges, units, trend. */
  readonly l2: string;
}

/** One line on the plot. */
export interface PlotSeries {
  /** The series' name, shown in the legend. */
  readonly label: string;
  /** The y values, one per x value; `null` for a gap. */
  readonly values: ArrayLike<number | null>;
}

/** How the x axis is marked when plain numbers would not say what they are, as for dates. */
export interface PlotTicks {
  /** The steps between marks to choose from, ascending; uPlot's own when left out. */
  readonly steps?: readonly number[];
  /** The text of each mark, for marks `step` apart. */
  readonly text: (values: readonly number[], step: number) => readonly string[];
}

/** Props for {@link Plot}. */
export interface PlotProps {
  readonly summary: PlotSummary;
  /** The x values, ascending. */
  readonly x: ArrayLike<number>;
  /** The x axis's marks; `null` or none for numbers. Keep the object between renders. */
  readonly xTicks?: PlotTicks | null;
  /** Up to eight series; more wrap the palette, so use small multiples instead (§6). */
  readonly series: readonly PlotSeries[];
  /** The plot area's height in CSS pixels; the width follows the container. */
  readonly height: number;
  /**
   * The shared cursor's point (B04-T06): a crosshair at `x` and a marker at `y` when it is
   * known. Rust owns the cursor; the plot only shows it.
   */
  readonly cursor?: PlotCursor | null;
  /**
   * The playhead (B04-T04): a solid line at the x value that is heard, moved outside React.
   * `null`, or a path with no entries, shows none.
   */
  readonly playhead?: PlotPlayhead | null;
  /**
   * Called with the x value under a click (B04-T06): the caller moves the cursor to the
   * nearest row. Pointers only; the table and the chart explorer are the keyboard ways.
   */
  readonly onPick?: (x: number) => void;
  /**
   * Called with the x range a drag across the plot selected (B04-T07). Dragging is never the
   * only way: the caller offers zoom buttons and commands (A11Y-26, WCAG 2.5.7).
   */
  readonly onZoom?: (range: PlotRange) => void;
}

/** An x range in data units. */
export interface PlotRange {
  readonly min: number;
  readonly max: number;
}

/** A pointer that moved further than this between press and release dragged; it did not click. */
const DRAG_PX = 4;

/** Where the cursor is on the plot, in data units. */
export interface PlotCursor {
  readonly x: number;
  readonly y: number | null;
}

/** What moves the playhead over a plot. */
export interface PlotPlayhead {
  /** The clock the anchors feed; it is read every frame, never copied into React state. */
  readonly clock: PlayheadClock;
  /** The output latency in seconds. */
  readonly latencyS: number;
  /** Which x value plays when. */
  readonly path: PlayheadPath;
}

/** Changes whenever the theme can change: the `data-theme` setting or the OS preferences. */
function useThemeVersion(): number {
  const [version, setVersion] = useState(0);
  useEffect(() => {
    const bump = () => {
      setVersion((v) => v + 1);
    };
    const observer = new MutationObserver(bump);
    observer.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ["data-theme"],
    });
    const queries = [
      "(prefers-color-scheme: dark)",
      "(prefers-contrast: more)",
      "(forced-colors: active)",
    ].map((query) => window.matchMedia(query));
    for (const query of queries) {
      query.addEventListener("change", bump);
    }
    return () => {
      observer.disconnect();
      for (const query of queries) {
        query.removeEventListener("change", bump);
      }
    };
  }, []);
  return version;
}

/**
 * A line or time-series plot on uPlot (Canvas2D; 09 §3). The plot is a named, described
 * object (A11Y-01): an image named by the summary's L1 and described by its L2, whose
 * canvas and legend are presentational. It is not focusable; the chart explorer (B03-T09)
 * is the keyboard surface, and its nodes come from the NavTree, never from pixels (08 §5).
 *
 * Every series has its own colour token (`--series-N`, design-language §6) and its own dash
 * pattern, so colour never carries the series alone (DL-X08). There is no hover readout
 * (DL-X11); the linked cursor arrives with B04-T06. Colours are read from the tokens and
 * the plot is redrawn when the theme changes.
 */
export function Plot({
  summary,
  x,
  xTicks = null,
  series,
  height,
  cursor,
  playhead,
  onPick,
  onZoom,
}: PlotProps) {
  const descriptionId = useId();
  const area = useRef<HTMLDivElement>(null);
  const theme = useThemeVersion();
  const plotRef = useRef<uPlot | null>(null);
  const overlay = useRef<{
    line: HTMLDivElement;
    marker: HTMLDivElement;
    head: HTMLDivElement;
  } | null>(null);
  const redrawHead = useRef<(() => void) | null>(null);
  // Read by uPlot's hooks and the click listener, so a new cursor or callback does not
  // rebuild the plot.
  const latest = useRef({ cursor, playhead, onPick, onZoom });
  useEffect(() => {
    latest.current = { cursor, playhead, onPick, onZoom };
  });

  /** Puts the crosshair and the marker at the cursor, or hides them. */
  const place = (plot: uPlot) => {
    const parts = overlay.current;
    if (parts === null) return;
    const point = latest.current.cursor;
    if (point === null || point === undefined) {
      parts.line.hidden = true;
      parts.marker.hidden = true;
      return;
    }
    const left = plot.valToPos(point.x, "x");
    const inside = left >= 0 && left <= plot.over.clientWidth;
    parts.line.hidden = !inside;
    parts.line.style.transform = `translateX(${String(left)}px)`;
    parts.line.dataset.cursorX = String(point.x);
    const top = point.y === null ? Number.NaN : plot.valToPos(point.y, "y");
    parts.marker.hidden = !inside || Number.isNaN(top);
    parts.marker.style.transform = `translate(${String(left)}px, ${String(top)}px)`;
  };

  useEffect(() => {
    const element = area.current;
    if (element === null) {
      return;
    }
    const style = getComputedStyle(element);
    const token = (name: string) => style.getPropertyValue(name).trim();
    const rem = Number.parseFloat(
      getComputedStyle(document.documentElement).fontSize,
    );
    // The type-12 step (0.75 rem) in the sans family, so axis text follows text scaling.
    const font = `${String(rem * 0.75)}px ${token("--font-sans")}`;
    const axis = {
      stroke: token("--text-2"),
      grid: { stroke: token("--border"), width: 1 },
      ticks: { stroke: token("--border-strong"), width: 1 },
      font,
    };
    const options: uPlot.Options = {
      width: Math.max(element.clientWidth, 1),
      height,
      legend: { show: false },
      // No uPlot cursor: no hover readout (DL-X11). Clicks and drags are handled below.
      cursor: { show: false },
      scales: { x: { time: false } },
      axes: [
        xTicks === null
          ? axis
          : {
              ...axis,
              // Room for a date with its year beside the next one.
              space: 90,
              ...(xTicks.steps === undefined
                ? {}
                : { incrs: [...xTicks.steps] }),
              values: (_plot, splits, _axis, _space, step) => [
                ...xTicks.text(splits, step),
              ],
            },
        axis,
      ],
      series: [
        {},
        ...series.map((s, i) => ({
          label: s.label,
          stroke: token(seriesToken(i)),
          width: 2,
          dash: [...dashFor(i)],
          points: { show: false },
        })),
      ],
    };
    const data = [
      Array.from(x),
      ...series.map((s) => Array.from(s.values)),
    ] as uPlot.AlignedData;
    const plot = new uPlot(options, data, element);
    plotRef.current = plot;
    // The cursor's crosshair and marker live in uPlot's overlay, over the plotting area.
    const line = document.createElement("div");
    line.className = styles.crosshair ?? "";
    line.dataset.plotCursor = "";
    const marker = document.createElement("div");
    marker.className = styles.marker ?? "";
    const playing = document.createElement("div");
    playing.className = head.playhead ?? "";
    playing.dataset.plotPlayhead = "";
    plot.over.append(line, marker, playing);
    overlay.current = { line, marker, head: playing };
    place(plot);
    redrawHead.current?.();
    // A press and release in place is a click, which moves the cursor; a drag across the
    // plot selects an x range to zoom to. Positions come from the overlay's box at each
    // event, never a cached one, so a layout shift cannot misplace them.
    const selection = document.createElement("div");
    selection.className = styles.selection ?? "";
    selection.hidden = true;
    plot.over.append(selection);
    let start: number | null = null;
    let dragged = false;
    const at = (event: PointerEvent) => {
      const box = plot.over.getBoundingClientRect();
      return Math.min(Math.max(event.clientX - box.left, 0), box.width);
    };
    const down = (event: PointerEvent) => {
      if (event.button !== 0) return;
      start = at(event);
      dragged = false;
      plot.over.setPointerCapture(event.pointerId);
    };
    const move = (event: PointerEvent) => {
      if (start === null) return;
      const now = at(event);
      if (!dragged && Math.abs(now - start) < DRAG_PX) return;
      dragged = true;
      selection.hidden = false;
      selection.style.left = `${String(Math.min(start, now))}px`;
      selection.style.width = `${String(Math.abs(now - start))}px`;
    };
    const up = (event: PointerEvent) => {
      if (start === null) return;
      const from = start;
      const to = at(event);
      start = null;
      selection.hidden = true;
      if (dragged) {
        const min = plot.posToVal(Math.min(from, to), "x");
        const max = plot.posToVal(Math.max(from, to), "x");
        if (Number.isFinite(min) && Number.isFinite(max) && max > min) {
          latest.current.onZoom?.({ min, max });
        }
        return;
      }
      const value = plot.posToVal(to, "x");
      if (Number.isFinite(value)) latest.current.onPick?.(value);
    };
    const cancel = () => {
      start = null;
      selection.hidden = true;
    };
    plot.over.addEventListener("pointerdown", down);
    plot.over.addEventListener("pointermove", move);
    plot.over.addEventListener("pointerup", up);
    plot.over.addEventListener("pointercancel", cancel);
    const resize = new ResizeObserver(() => {
      plot.setSize({ width: Math.max(element.clientWidth, 1), height });
      place(plot);
      redrawHead.current?.();
    });
    resize.observe(element);
    return () => {
      resize.disconnect();
      plot.over.removeEventListener("pointerdown", down);
      plot.over.removeEventListener("pointermove", move);
      plot.over.removeEventListener("pointerup", up);
      plot.over.removeEventListener("pointercancel", cancel);
      overlay.current = null;
      plotRef.current = null;
      plot.destroy();
    };
  }, [x, xTicks, series, height, theme]);

  // A cursor move repositions the crosshair without rebuilding or redrawing the plot.
  useEffect(() => {
    if (plotRef.current !== null) place(plotRef.current);
  }, [cursor?.x, cursor?.y]);

  // The playhead moves every frame while it plays, and never through React.
  const clock = playhead?.clock ?? null;
  useEffect(() => {
    if (clock === null) return;
    const following = followPlayhead(
      clock,
      () => latest.current.playhead?.latencyS ?? 0,
      (positionS) => {
        const line = overlay.current?.head;
        const plot = plotRef.current;
        const path = latest.current.playhead?.path;
        if (line === undefined || plot === null) return;
        const x = path === undefined ? null : placeOnPath(path, positionS);
        const left = x === null ? Number.NaN : plot.valToPos(x, "x");
        const inside = left >= 0 && left <= plot.over.clientWidth;
        line.style.visibility = inside ? "visible" : "hidden";
        if (inside) line.style.transform = `translateX(${String(left)}px)`;
      },
    );
    redrawHead.current = following.redraw;
    return () => {
      following.stop();
      redrawHead.current = null;
      const line = overlay.current?.head;
      if (line !== undefined) line.style.visibility = "hidden";
    };
  }, [clock]);
  useEffect(() => {
    redrawHead.current?.();
  }, [playhead?.path, playhead?.latencyS]);

  return (
    <div
      role="img"
      aria-label={summary.l1}
      aria-describedby={descriptionId}
      className={styles.plot}
    >
      <div ref={area} className={styles.area} />
      <ul className={styles.legend}>
        {series.map((s, i) => (
          <li key={s.label} className={styles.entry}>
            <svg
              className={styles.swatch}
              viewBox="0 0 24 8"
              width="24"
              height="8"
            >
              <line
                x1="0"
                y1="4"
                x2="24"
                y2="4"
                stroke={`var(${seriesToken(i)})`}
                strokeWidth="2"
                strokeDasharray={dashFor(i).join(" ")}
              />
            </svg>
            {s.label}
          </li>
        ))}
      </ul>
      <p id={descriptionId} hidden>
        {summary.l2}
      </p>
    </div>
  );
}
