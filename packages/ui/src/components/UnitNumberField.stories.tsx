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

const pace = (value: number) =>
  t.format("ui-inspector-pace-value", { value: { number: value } });

/** The pace as the inspector shows it: no unit of its own, but words after the number. */
function Pace() {
  const [value, setValue] = useState(1);
  return (
    <UnitNumberField
      label={plainLabel}
      value={value}
      unit={null}
      formatValue={pace}
      speakValue={pace}
      onChange={setValue}
      minValue={0.01}
      step={0.5}
      invalidMessage={t.format("ui-inspector-pace-not-a-number")}
    />
  );
}

/**
 * The field takes its own text back: somebody who changes only the number is understood, also
 * where "1 point" becomes "7 point" and "7 points" becomes "1 points" (F-391).
 */
export const OwnWords: StoryObj<typeof meta> = {
  render: () => <Pace />,
  play: async ({ canvasElement }) => {
    const input = count(canvasElement);
    await userEvent.click(input);
    for (const next of [7, 1, 8.5]) {
      const old = (input as HTMLInputElement).value;
      await userEvent.type(input, `${String(next)}{Enter}`, {
        initialSelectionStart: 0,
        initialSelectionEnd: old.indexOf(" "),
      });
      await expect(input).not.toHaveAttribute("aria-invalid");
      await expect(input).toHaveValue(pace(next));
      await expect(input).toHaveAttribute("aria-valuenow", String(next));
    }
    // Other words are still refused, and the reason names the field's own.
    await userEvent.clear(input);
    await userEvent.type(input, "7 points per minute{Enter}");
    await expect(input).toHaveAttribute("aria-invalid", "true");
    await expect(input).toHaveAttribute("aria-valuenow", "8.5");
  },
};

const plain = (value: number) => String(value);
const plainLabel = t.format("ui-inspector-pace");

/** A field without a unit, for the step and whole-number stories. */
function Plain({
  start,
  step,
  integer = false,
}: {
  readonly start: number;
  readonly step: number;
  readonly integer?: boolean;
}) {
  const [value, setValue] = useState(start);
  const [adjusted, setAdjusted] = useState<number | null>(null);
  return (
    <>
      <UnitNumberField
        label={plainLabel}
        value={value}
        unit={null}
        formatValue={plain}
        speakValue={plain}
        onChange={setValue}
        onAdjusted={setAdjusted}
        minValue={0}
        minExclusive
        maxValue={100}
        integer={integer}
        step={step}
        invalidMessage={invalid}
      />
      <output data-testid="adjusted">
        {adjusted === null ? "" : String(adjusted)}
      </output>
    </>
  );
}

const count = (canvasElement: HTMLElement) =>
  within(canvasElement).getByRole("spinbutton", { name: plainLabel });

/**
 * Steps land on the step's decimals (0.3, not 0.30000000000000004), and an exclusive minimum
 * of 0 makes the lowest value one step above it (#505 review).
 */
export const DecimalSteps: StoryObj<typeof meta> = {
  render: () => <Plain start={0.2} step={0.1} />,
  play: async ({ canvasElement }) => {
    const input = count(canvasElement);
    await expect(input).toHaveAttribute("aria-valuemin", "0.1");
    await userEvent.click(input);
    await userEvent.keyboard("{ArrowUp}");
    await expect(input).toHaveAttribute("aria-valuenow", "0.3");
    await expect(input).toHaveValue("0.3");
    await userEvent.keyboard("{ArrowDown}{ArrowDown}{ArrowDown}");
    // 0 is not allowed: the lowest value is 0.1.
    await expect(input).toHaveAttribute("aria-valuenow", "0.1");
  },
};

/**
 * A whole-number setting rounds what is typed, and a typed value outside the range is
 * brought into it; either way the field reports the value it kept, for the feature to say.
 */
export const WholeNumbers: StoryObj<typeof meta> = {
  render: () => <Plain start={4} step={1} integer />,
  play: async ({ canvasElement }) => {
    const input = count(canvasElement);
    const adjusted = within(canvasElement).getByTestId("adjusted");
    await userEvent.tripleClick(input);
    await userEvent.keyboard("2.6{Enter}");
    await expect(input).toHaveAttribute("aria-valuenow", "3");
    await expect(adjusted).toHaveTextContent("3");
    await userEvent.tripleClick(input);
    await userEvent.keyboard("0{Enter}");
    await waitFor(() => expect(input).toHaveAttribute("aria-valuenow", "1"));
    await expect(adjusted).toHaveTextContent("1");
    // A value already allowed is kept as typed, and nothing is reported.
    await userEvent.tripleClick(input);
    await userEvent.keyboard("7{Enter}");
    await expect(input).toHaveAttribute("aria-valuenow", "7");
    await expect(adjusted).toHaveTextContent("1");
  },
};
