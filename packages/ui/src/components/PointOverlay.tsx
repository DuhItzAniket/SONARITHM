// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { MouseEvent } from "react";

import { cx } from "./cx.ts";
import styles from "./overlay.module.css";

/** How a point was obtained, which its mark's shape shows. */
export type PointKind = "estimate" | "edited" | "exact";

/** One point drawn on the image. */
export interface OverlayPoint {
  /** Its stable ID, given back to `onSelect`. */
  readonly id: string;
  /** Its pixel position on the image, a pixel's centre at `i + 0.5`. */
  readonly at: readonly [number, number];
  readonly kind: PointKind;
}

/** Props for {@link PointOverlay}. */
export interface PointOverlayProps {
  /** The chart image, as a `data:` URL. */
  readonly src: string;
  readonly width: number;
  readonly height: number;
  /** The image's text alternative: what it is and how many points are marked. */
  readonly label: string;
  readonly points: readonly OverlayPoint[];
  /** The point the cursor is on, ringed; `null` for none. */
  readonly selected: string | null;
  /** A click on the image chooses the nearest point (A11Y-26: one pointer, no drag). */
  readonly onSelect: (id: string) => void;
}

/**
 * The correction view's overlay (C02-T11): a chart image with a mark on every point read
 * from it. A mark's shape says how the point was obtained, never its colour alone (DL-X08):
 * an estimate is a hollow circle, an edited point a filled square, any other a filled
 * circle; the cursor's point is ringed. The image is not focusable: its text alternative
 * names it, and the points table beside it is the keyboard's way to every point.
 */
export function PointOverlay({
  src,
  width,
  height,
  label,
  points,
  selected,
  onSelect,
}: PointOverlayProps) {
  // A mark's size in image pixels, kept readable on small and large images alike.
  const size = Math.max(3, Math.round(Math.min(width, height) / 80));
  const choose = (event: MouseEvent<SVGSVGElement>) => {
    const box = event.currentTarget.getBoundingClientRect();
    if (box.width <= 0 || box.height <= 0 || points.length === 0) return;
    const px = ((event.clientX - box.left) / box.width) * width;
    const py = ((event.clientY - box.top) / box.height) * height;
    let best: OverlayPoint | null = null;
    let distance = Number.POSITIVE_INFINITY;
    for (const point of points) {
      const d = Math.hypot(point.at[0] - px, point.at[1] - py);
      if (d < distance) {
        best = point;
        distance = d;
      }
    }
    // Only a click near a mark chooses it.
    if (best !== null && distance <= size * 4) onSelect(best.id);
  };
  return (
    <svg
      className={cx(styles.overlay)}
      viewBox={`0 0 ${String(width)} ${String(height)}`}
      role="img"
      aria-label={label}
      onClick={choose}
    >
      <image href={src} width={width} height={height} />
      {points.map((point) => {
        const [x, y] = point.at;
        return (
          <g
            key={point.id}
            className={cx(styles.mark)}
            data-kind={point.kind}
            data-point={point.id}
            data-selected={point.id === selected ? "" : undefined}
          >
            {point.kind === "edited" ? (
              <rect
                x={x - size}
                y={y - size}
                width={size * 2}
                height={size * 2}
              />
            ) : (
              <circle cx={x} cy={y} r={size} />
            )}
            {point.id === selected && (
              <circle
                className={cx(styles.ring)}
                cx={x}
                cy={y}
                r={size * 2.5}
              />
            )}
          </g>
        );
      })}
    </svg>
  );
}
