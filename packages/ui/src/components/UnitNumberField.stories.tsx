// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Meta, StoryObj } from "@storybook/react-vite";
import { useState } from "react";
import { expect, userEvent, waitFor, within } from "storybook/test";

import { storyLocalizer } from "../../.storybook/localizer.ts";
import { UnitNumberField } from "./UnitNumberField.tsx";

const t = storyLocalizer();

const hertz = (value: number) =>
  t.format("unit-hertz", { style: "symbol", value: { number: value } });
const spoken = (value: number) =>
  t.format("unit-hertz", { style: "verbose", value: { number: value } });
const label = t.format("ui-inspector-range-high", {
  name: t.format("ui-channel-pitch"),
});
const limits = t.format("ui-inspector-range-limits", {
  from: hertz(20),
  to: hertz(20000),
});
const invalid = t.format("ui-inspector-not-a-number", { unit: "Hz" });

/** A pitch range bound as the inspector shows it (B05-T02): hertz, 20 to 20000. */
function PitchHigh() {
  const [value, setValue] = useState(1400);
  return (
    <UnitNumberField
      label={label}
      description={limits}
      value={value}
      unit="hz"
      formatValue={hertz}
      speakValue={spoken}
      onChange={setValue}
      minValue={20}
      maxValue={20000}
      step={10}
      invalidMessage={invalid}
    />
  );
}

const meta = {
  title: "Components/UnitNumberField",
  component: PitchHigh,
} satisfies Meta<typeof PitchHigh>;

export default meta;

const field = (canvasElement: HTMLElement) =>
  within(canvasElement).getByRole("spinbutton", { name: label });

/** What React Aria's announcer last said (its live region). */
const announced = () =>
  document.querySelector("[data-live-announcer]")?.textContent ?? "";

/**
 * The value is said with its unit in words, the range is on the spin button and in the
 * description, and the arrows step (keyboard §5.8). "1.2 kHz" commits as 1200 hertz, which
 * is announced.
 */
export const Hertz: StoryObj<typeof meta> = {
  play: async ({ canvasElement }) => {
    const input = field(canvasElement);
    await expect(input).toHaveValue(hertz(1400));
    await expect(input).toHaveAttribute("aria-valuetext", spoken(1400));
    await expect(input).toHaveAttribute("aria-valuenow", "1400");
    await expect(input).toHaveAttribute("aria-valuemin", "20");
    await expect(input).toHaveAttribute("aria-valuemax", "20000");
    await expect(input).toHaveAccessibleDescription(limits);
    await userEvent.tab();
    await expect(input).toHaveFocus();
    await userEvent.keyboard("{ArrowUp}");
    await expect(input).toHaveAttribute("aria-valuetext", spoken(1410));
    await userEvent.keyboard("{ArrowDown}{ArrowDown}");
    await expect(input).toHaveAttribute("aria-valuetext", spoken(1390));
    await userEvent.keyboard("{PageUp}");
    await expect(input).toHaveAttribute("aria-valuetext", spoken(1490));
    await userEvent.clear(input);
    await userEvent.type(input, "1.2 kHz{Enter}");
    await expect(input).toHaveValue(hertz(1200));
    await expect(input).toHaveAttribute("aria-valuetext", spoken(1200));
    await waitFor(() => expect(announced()).toContain(spoken(1200)));
  },
};

/**
 * Text that is not a number in hertz stays as typed, marked invalid and explained in words,
 * while the value stays the last valid one; a value past the limit is clamped.
 */
export const Invalid: StoryObj<typeof meta> = {
  play: async ({ canvasElement }) => {
    const input = field(canvasElement);
    await userEvent.click(input);
    await userEvent.clear(input);
    await userEvent.type(input, "3 s{Enter}");
    await expect(input).toHaveAttribute("aria-invalid", "true");
    await expect(within(canvasElement).getByText(invalid)).toBeVisible();
    await expect(input).toHaveAccessibleDescription(
      expect.stringContaining(invalid),
    );
    await expect(input).toHaveValue("3 s");
    await expect(input).toHaveAttribute("aria-valuenow", "1400");
    await expect(input).toHaveAttribute("aria-valuetext", spoken(1400));
    await userEvent.clear(input);
    await userEvent.type(input, "30000{Enter}");
    await expect(input).not.toHaveAttribute("aria-invalid");
    await expect(input).toHaveValue(hertz(20000));
    await expect(input).toHaveAttribute("aria-valuetext", spoken(20000));
  },
};
