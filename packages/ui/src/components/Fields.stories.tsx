// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Meta, StoryObj } from "@storybook/react-vite";
import { I18nProvider } from "react-aria-components";
import { expect, fn, userEvent, within } from "storybook/test";

import { storyLocalizer } from "../../.storybook/localizer.ts";
import {
  ComboBox,
  ListBox,
  NumberField,
  Option,
  Select,
  TextField,
} from "./Fields.tsx";

const t = storyLocalizer();

const meta = {
  title: "Components/Fields",
  component: NumberField,
  args: {
    label: t.format("ui-duration"),
    formatOptions: { style: "unit", unit: "second" },
    minValue: 0.5,
    maxValue: 60,
    step: 0.1,
    defaultValue: 2.5,
  },
} satisfies Meta<typeof NumberField>;

export default meta;

type Story = StoryObj<typeof meta>;

/** The value reads with its unit; ArrowUp steps it. */
export const NumberWithUnit: Story = {
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await userEvent.tab();
    const input = canvas.getByRole("textbox", {
      name: t.format("ui-duration"),
    });
    await expect(input).toHaveFocus();
    // Intl writes the unit; React Aria may pluralise it ("2.5 secs").
    await expect((input as HTMLInputElement).value).toMatch(/^2\.5 \p{L}+$/u);
    await userEvent.keyboard("{ArrowUp}");
    await expect((input as HTMLInputElement).value).toMatch(/^2\.6 \p{L}+$/u);
  },
};

/** The error is text linked to the field, never colour alone (DL-X08). */
export const NumberError: Story = {
  args: {
    isInvalid: true,
    errorMessage: t.format("ui-error-out-of-range", {
      low: "0.5 s",
      high: "60 s",
    }),
  },
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    const input = canvas.getByRole("textbox", {
      name: t.format("ui-duration"),
    });
    await expect(input).toHaveAttribute("aria-invalid", "true");
    await expect(input).toHaveAccessibleDescription(
      t.format("ui-error-out-of-range", { low: "0.5 s", high: "60 s" }),
    );
  },
};

/** The values the fields below keep. */
const kept = fn();

/**
 * What is typed is kept: small, large and with an exponent (F-351). React Aria kept three
 * decimals, so 0.0001234 became 0, and dropped the letter of "1.5e-7", which left 1.57.
 */
export const NumberKeptAsTyped: StoryObj<typeof NumberField> = {
  render: () => (
    <NumberField label={t.format("ui-explorer-find-value")} onChange={kept} />
  ),
  play: async ({ canvasElement }) => {
    const input = within(canvasElement).getByRole("textbox");
    for (const [typed, value, shown] of [
      ["0.0001234", 0.0001234, "0.0001234"],
      ["-0.00000025", -2.5e-7, "-0.00000025"],
      ["1.5e-7", 1.5e-7, "0.00000015"],
      ["2E+6", 2_000_000, "2,000,000"],
      ["123456789.12345678", 123456789.12345678, "123,456,789.12345678"],
    ] as const) {
      await userEvent.clear(input);
      await userEvent.type(input, typed);
      await userEvent.tab();
      await expect(kept).toHaveBeenLastCalledWith(value);
      await expect(input).toHaveValue(shown);
    }
    // A letter goes nowhere else, and an exponent without its digits is no number.
    await userEvent.clear(input);
    await userEvent.type(input, "e5x");
    await expect(input).toHaveValue("5");
  },
};

/** Going through a field changes nothing, however long its number is. */
export const NumberLeftAlone: StoryObj<typeof NumberField> = {
  render: () => (
    <NumberField
      label={t.format("ui-explorer-find-value")}
      value={1 / 3}
      onChange={kept}
    />
  ),
  play: async () => {
    kept.mockClear();
    await userEvent.tab();
    await userEvent.keyboard("{Enter}");
    await userEvent.tab();
    await expect(kept).not.toHaveBeenCalled();
  },
};

/** The same with a decimal comma. */
export const NumberInGerman: StoryObj<typeof NumberField> = {
  render: () => (
    <I18nProvider locale="de-DE">
      <NumberField label={t.format("ui-explorer-find-value")} onChange={kept} />
    </I18nProvider>
  ),
  play: async ({ canvasElement }) => {
    const input = within(canvasElement).getByRole("textbox");
    for (const [typed, value, shown] of [
      ["1234,00005", 1234.00005, "1.234,00005"],
      ["2,5e-6", 2.5e-6, "0,0000025"],
    ] as const) {
      await userEvent.clear(input);
      await userEvent.type(input, typed);
      await userEvent.tab();
      await expect(kept).toHaveBeenLastCalledWith(value);
      await expect(input).toHaveValue(shown);
    }
  },
};

export const NumberDisabled: Story = { args: { isDisabled: true } };

/** Enter opens the list, arrows move, Enter chooses and closes it. */
export const ScaleSelect: StoryObj<typeof Select> = {
  render: () => (
    <Select label={t.format("ui-scale")} defaultValue="linear">
      <Option id="linear">{t.format("ui-scale-linear")}</Option>
      <Option id="log">{t.format("ui-scale-log")}</Option>
    </Select>
  ),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await userEvent.tab();
    const trigger = canvas.getByRole("button");
    await expect(trigger).toHaveFocus();
    await expect(trigger).toHaveTextContent(t.format("ui-scale-linear"));
    await userEvent.keyboard("{Enter}");
    const page = within(document.body);
    await expect(await page.findByRole("listbox")).toBeInTheDocument();
    await userEvent.keyboard("{ArrowDown}");
    await userEvent.keyboard("{Enter}");
    await expect(page.queryByRole("listbox")).toBeNull();
    await expect(trigger).toHaveTextContent(t.format("ui-scale-log"));
  },
};

/** Typing filters the options; ArrowDown and Enter choose one. */
export const ConceptComboBox: StoryObj<typeof ComboBox> = {
  render: () => (
    <ComboBox label={t.format("ui-concept")} openLabel={t.format("ui-concept")}>
      <Option id="temperature">{t.format("ui-concept-temperature")}</Option>
      <Option id="price">{t.format("ui-concept-price")}</Option>
      <Option id="count">{t.format("ui-concept-count")}</Option>
    </ComboBox>
  ),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await userEvent.tab();
    const input = canvas.getByRole("combobox", {
      name: t.format("ui-concept"),
    });
    await expect(input).toHaveFocus();
    await userEvent.keyboard("Pr");
    const page = within(document.body);
    const options = await page.findAllByRole("option");
    await expect(options.map((o) => o.textContent)).toEqual([
      t.format("ui-concept-price"),
    ]);
    await userEvent.keyboard("{ArrowDown}");
    await userEvent.keyboard("{Enter}");
    await expect(input).toHaveValue(t.format("ui-concept-price"));
  },
};

/** A list in place: arrows move the focus between options. */
export const ScaleListBox: StoryObj<typeof ListBox> = {
  render: () => (
    <ListBox label={t.format("ui-scale")} selectionMode="single">
      <Option id="linear">{t.format("ui-scale-linear")}</Option>
      <Option id="log">{t.format("ui-scale-log")}</Option>
    </ListBox>
  ),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await userEvent.tab();
    await userEvent.keyboard("{ArrowDown}");
    await expect(
      canvas.getByRole("option", { name: t.format("ui-scale-log") }),
    ).toHaveFocus();
  },
};

/** An error as the app core words it, with its place (C03-T08b). */
const EXPRESSION_ERROR = "The expression does not read here (at character 6).";

/**
 * A text field with help text; when invalid, its error is text linked to the field, never
 * colour alone (DL-X08), and it is not a live region.
 */
export const TextWithError: StoryObj<typeof TextField> = {
  render: () => (
    <TextField
      label={t.format("ui-function-expression")}
      description={t.format("ui-function-expression-hint")}
      defaultValue="x^2 +"
      isInvalid
      errorMessage={EXPRESSION_ERROR}
    />
  ),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await userEvent.tab();
    const input = canvas.getByRole("textbox", {
      name: t.format("ui-function-expression"),
    });
    await expect(input).toHaveFocus();
    await expect(input).toHaveAttribute("aria-invalid", "true");
    await expect(input).toHaveAccessibleDescription(
      expect.stringContaining(EXPRESSION_ERROR),
    );
    await expect(canvas.queryByRole("alert")).toBeNull();
  },
};

/**
 * A text field: its label names it, its note describes it, and leaving a required one
 * empty shows and links the error (a stream's address, B06-T06).
 */
export const TextRequired: StoryObj<typeof TextField> = {
  render: () => (
    <TextField
      label={t.format("ui-stream-url")}
      description={t.format("ui-stream-url-note")}
      isRequired
      validationBehavior="aria"
      errorMessage={t.format("ui-stream-required")}
    />
  ),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await userEvent.tab();
    const input = canvas.getByRole("textbox", {
      name: t.format("ui-stream-url"),
    });
    await expect(input).toHaveFocus();
    await expect(input).toHaveAccessibleDescription(
      t.format("ui-stream-url-note"),
    );
    await expect(input).toBeRequired();
    await userEvent.keyboard("ws://localhost:8080");
    await expect((input as HTMLInputElement).value).toBe("ws://localhost:8080");
  },
};
