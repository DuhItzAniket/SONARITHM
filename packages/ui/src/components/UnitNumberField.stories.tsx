// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Meta, StoryObj } from "@storybook/react-vite";
import { useState } from "react";
import { expect, userEvent, within } from "storybook/test";

import { storyLocalizer } from "../../.storybook/localizer.ts";
import { UnitNumberField } from "./UnitNumberField.tsx";

const t = storyLocalizer();

const hertz = (value: number) =>
  t.format("unit-hertz", { style: "symbol", value: { number: value } });

/** A pitch range bound as the inspector shows it (B05-T02): hertz, 20 to 20000. */
function PitchHigh() {
  const [value, setValue] = useState(1400);
  return (
    <UnitNumberField
      label={t.format("ui-inspector-range-high", {
        name: t.format("ui-channel-pitch"),
      })}
      description={t.format("ui-inspector-range-limits", {
        from: hertz(20),
        to: hertz(20000),
      })}
      value={value}
      unit="hz"
      formatValue={hertz}
      onChange={setValue}
      minValue={20}
      maxValue={20000}
      step={10}
      invalidMessage={t.format("ui-inspector-not-a-number", { unit: "Hz" })}
    />
  );
}

const meta = {
  title: "Components/UnitNumberField",
  component: PitchHigh,
} satisfies Meta<typeof PitchHigh>;

export default meta;

const field = (canvasElement: HTMLElement) =>
  within(canvasElement).getByRole("textbox", {
    name: t.format("ui-inspector-range-high", {
      name: t.format("ui-channel-pitch"),
    }),
  });

/**
 * The value says its unit, the range is in its description, and the arrows step (keyboard
 * §5.8). Typing "1.2 kHz" commits 1200 Hz.
 */
export const Hertz: StoryObj<typeof meta> = {
  play: async ({ canvasElement }) => {
    const input = field(canvasElement);
    await expect(input).toHaveValue(hertz(1400));
    await expect(input).toHaveValue(hertz(1400));
    await expect(input).toHaveAttribute("aria-roledescription", "Number field");
    await expect(input).toHaveAccessibleDescription(
      t.format("ui-inspector-range-limits", {
        from: hertz(20),
        to: hertz(20000),
      }),
    );
    await userEvent.tab();
    await expect(input).toHaveFocus();
    await userEvent.keyboard("{ArrowUp}");
    await expect(input).toHaveValue(hertz(1410));
    await userEvent.keyboard("{ArrowDown}{ArrowDown}");
    await expect(input).toHaveValue(hertz(1390));
    await userEvent.clear(input);
    await userEvent.type(input, "1.2 kHz{Enter}");
    await expect(input).toHaveValue(hertz(1200));
    await expect(input).toHaveValue(hertz(1200));
  },
};

/** Text that is not a number in hertz is kept, marked invalid and explained in words. */
export const Invalid: StoryObj<typeof meta> = {
  play: async ({ canvasElement }) => {
    const input = field(canvasElement);
    await userEvent.click(input);
    await userEvent.clear(input);
    await userEvent.type(input, "3 s{Enter}");
    await expect(input).toHaveAttribute("aria-invalid", "true");
    await expect(
      within(canvasElement).getByText(
        t.format("ui-inspector-not-a-number", { unit: "Hz" }),
      ),
    ).toBeVisible();
    await expect(input).toHaveValue("3 s");
    // Typing a number clears the error; the value goes past the maximum and is clamped.
    await userEvent.clear(input);
    await userEvent.type(input, "30000{Enter}");
    await expect(input).not.toHaveAttribute("aria-invalid", "true");
    await expect(input).toHaveValue(hertz(20000));
  },
};
