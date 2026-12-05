// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Meta, StoryObj } from "@storybook/react-vite";
import { useState } from "react";
import { expect, fireEvent, within } from "storybook/test";

import { storyLocalizer } from "../../.storybook/localizer.ts";
import type { OverlayPoint } from "./PointOverlay.tsx";
import { PointOverlay } from "./PointOverlay.tsx";

const t = storyLocalizer();

/** A small line chart drawn as SVG, standing in for a chart image. */
const CHART = `data:image/svg+xml;utf8,${encodeURIComponent(
  '<svg xmlns="http://www.w3.org/2000/svg" width="200" height="120">' +
    '<rect width="200" height="120" fill="white"/>' +
    '<path d="M20 10V100H190" fill="none" stroke="black"/>' +
    '<polyline points="20,90 60,70 100,40 140,55 180,20" fill="none" stroke="steelblue" stroke-width="2"/>' +
    "</svg>",
)}`;

const POINTS: readonly OverlayPoint[] = [
  { id: "rain#0", at: [20.5, 90.5], kind: "estimate" },
  { id: "rain#1", at: [60.5, 70.5], kind: "estimate" },
  { id: "rain#2", at: [100.5, 40.5], kind: "edited" },
  { id: "rain#3", at: [140.5, 55.5], kind: "estimate" },
  { id: "rain#4", at: [180.5, 20.5], kind: "exact" },
];

/** The overlay with its own selection, as the correction view holds the cursor. */
function Selecting() {
  const [selected, setSelected] = useState<string | null>("rain#1");
  return (
    <>
      <PointOverlay
        src={CHART}
        width={200}
        height={120}
        label={t.format("ui-points-overlay", {
          name: "rain.png",
          count: { number: POINTS.length },
        })}
        points={POINTS}
        selected={selected}
        onSelect={setSelected}
      />
      <p data-testid="selected">{selected}</p>
    </>
  );
}

const meta = {
  title: "Components/PointOverlay",
  component: Selecting,
} satisfies Meta<typeof Selecting>;

export default meta;

type Story = StoryObj<typeof meta>;

/** The image is named with its point count; shapes tell estimates from edited points. */
export const Default: Story = {
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    const image = canvas.getByRole("img");
    await expect(image).toHaveAccessibleName(
      t.format("ui-points-overlay", {
        name: "rain.png",
        count: { number: POINTS.length },
      }),
    );
    const svg = canvasElement.querySelector("svg");
    await expect(
      svg?.querySelectorAll('[data-kind="edited"] rect'),
    ).toHaveLength(1);
    // Three estimates, and the ring around the selected one.
    await expect(
      svg?.querySelectorAll('[data-kind="estimate"] circle'),
    ).toHaveLength(4);
    await expect(svg?.querySelectorAll("[data-selected]")).toHaveLength(1);
  },
};

/** A click near a mark chooses that point: the single-pointer path (A11Y-26). */
export const ClickToSelect: Story = {
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    const image = canvas.getByRole("img");
    const box = image.getBoundingClientRect();
    await fireEvent.click(image, {
      clientX: box.left + (180.5 / 200) * box.width,
      clientY: box.top + (20.5 / 120) * box.height,
    });
    await expect(canvas.getByTestId("selected")).toHaveTextContent("rain#4");
  },
};
