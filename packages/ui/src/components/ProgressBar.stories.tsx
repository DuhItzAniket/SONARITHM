// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, within } from "storybook/test";

import { storyLocalizer } from "../../.storybook/localizer.ts";
import { ProgressBar } from "./ProgressBar.tsx";

const t = storyLocalizer();
const label = t.format("ui-export-progress", { name: "temps.wav" });
const valueText = t.format("unit-percent", {
  style: "symbol",
  value: { number: 40 },
});

const meta = {
  title: "Components/ProgressBar",
  component: ProgressBar,
  args: { label, value: 40, valueText },
} satisfies Meta<typeof ProgressBar>;

export default meta;

/** An export at 40 %: named, with its value as text and as the bar's value text. */
export const Export: StoryObj<typeof meta> = {
  play: async ({ canvasElement }) => {
    const bar = within(canvasElement).getByRole("progressbar", { name: label });
    await expect(bar).toHaveAttribute("aria-valuenow", "40");
    await expect(bar).toHaveAttribute("aria-valuetext", valueText);
    await expect(within(canvasElement).getByText(valueText)).toBeVisible();
    // Not a live region: progress is read on demand (A11Y-17).
    await expect(bar.closest("[aria-live]")).toBeNull();
  },
};
