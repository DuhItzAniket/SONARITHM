// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, within } from "storybook/test";

import { storyLocalizer } from "../../.storybook/localizer.ts";
import { LevelMeter } from "./LevelMeter.tsx";

const t = storyLocalizer();
const label = t.format("ui-level");
const db = (value: number, style: "symbol" | "verbose") =>
  t.format("unit-decibel", { style, value: { number: value } });
const reading = (state: string) =>
  t.format("ui-level-reading", { state, value: db(-60, "symbol") });

const meta = {
  title: "Components/LevelMeter",
  component: LevelMeter,
  args: {
    label,
    minValue: -60,
    maxValue: 0,
    value: -14,
    valueText: db(-14, "verbose"),
    reading: db(-14, "symbol"),
    mark: null,
  },
} satisfies Meta<typeof LevelMeter>;

export default meta;
type Story = StoryObj<typeof meta>;

const meter = (canvasElement: HTMLElement) =>
  within(canvasElement).getByRole("meter", { name: label });

const width = (element: Element | null) =>
  element?.getBoundingClientRect().width ?? 0;

/** Sound goes out at −14 dB: the bar, the number and the value text say the same. */
export const Level: Story = {
  play: async ({ canvasElement }) => {
    const element = meter(canvasElement);
    await expect(element).toHaveAttribute("aria-valuenow", "-14");
    await expect(element).toHaveAttribute("aria-valuemin", "-60");
    await expect(element).toHaveAttribute("aria-valuemax", "0");
    await expect(element).toHaveAttribute("aria-valuetext", db(-14, "verbose"));
    const fill = element.querySelector("[data-level-fill]");
    const track = fill?.parentElement ?? null;
    await expect(
      Math.abs(width(fill) / (width(track) - 2) - 46 / 60),
    ).toBeLessThan(0.02);
    // Not a live region and not a Tab stop (A11Y-17).
    await expect(element.closest("[aria-live]")).toBeNull();
    await expect(element).not.toHaveAttribute("tabindex");
  },
};

const limited = (state: "now" | "earlier"): Story => ({
  args: {
    value: -1,
    valueText: t.format("ui-level-marked", {
      state,
      value: db(-1, "verbose"),
    }),
    reading: db(-1, "symbol"),
    mark: t.format("ui-level-mark", { state }),
  },
  play: async ({ canvasElement }) => {
    // The word is the mark; the icon repeats it (DL-X08).
    const word = t.format("ui-level-mark", { state });
    const mark = within(canvasElement).getByText(word);
    await expect(mark).toBeVisible();
    await expect(mark.querySelector("svg")).toHaveAttribute(
      "aria-hidden",
      "true",
    );
  },
});

/** The limiter holds the output down. */
export const Limiting: Story = limited("now");

/** It did, since this sound started. */
export const LimitedEarlier: Story = limited("earlier");

/** Nothing plays: the value is the scale's lowest, never missing, and the bar is empty. */
export const NotPlaying: Story = {
  args: {
    value: -60,
    valueText: reading("stopped"),
    reading: reading("stopped"),
  },
  play: async ({ canvasElement }) => {
    const element = meter(canvasElement);
    await expect(element).toHaveAttribute("aria-valuenow", "-60");
    await expect(element).toHaveAttribute("aria-valuetext", reading("stopped"));
    await expect(width(element.querySelector("[data-level-fill]"))).toBe(0);
  },
};

const STATES = [
  "stopped",
  "off",
  "waiting",
  "starting",
  "none",
  "no-data",
  "silent",
  "low",
];

/** Each reading, with and without a mark: every part keeps its place, and nothing is cut. */
export const EveryReading: Story = {
  render: (args) => (
    <>
      {STATES.flatMap((state) =>
        [null, t.format("ui-level-mark", { state: "earlier" })].map((mark) => (
          <LevelMeter
            {...args}
            key={`${state}-${mark ?? ""}`}
            value={-60}
            valueText={reading(state)}
            reading={reading(state)}
            mark={mark}
          />
        )),
      )}
    </>
  ),
  play: async ({ canvasElement }) => {
    const meters = within(canvasElement).getAllByRole("meter");
    await expect(meters).toHaveLength(2 * STATES.length);
    const places = new Set(
      meters.map((element) =>
        [...element.children]
          .map((part) => Math.round(part.getBoundingClientRect().left))
          .join(),
      ),
    );
    await expect(places.size).toBe(1);
    for (const element of meters) {
      for (const part of element.children) {
        await expect(part.scrollWidth).toBeLessThanOrEqual(
          part.clientWidth + 1,
        );
      }
    }
  },
};
