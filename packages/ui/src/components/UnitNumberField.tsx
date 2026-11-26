// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import { useMemo, useRef, useState } from "react";
import {
  mergeProps,
  useFocusRing,
  useHover,
  useLocale,
  useNumberField,
} from "react-aria";
import type { NumberFieldState } from "react-stately";

import { cx } from "./cx.ts";
import styles from "./fields.module.css";
import type { QuantityUnit } from "./quantity.ts";
import { isPartialQuantity, parseQuantity } from "./quantity.ts";

/** Props for {@link UnitNumberField}. */
export interface UnitNumberFieldProps {
  /** The visible label, which names the field. */
  readonly label: string;
  /** Help text, linked with `aria-describedby`: the range in words, a default and its rule. */
  readonly description?: string;
  /** The value, or `NaN` for none. */
  readonly value: number;
  /** The unit the value is in; typed values may use it with SI prefixes ("1.2 kHz"). */
  readonly unit: QuantityUnit;
  /**
   * Writes a value with its unit ("1400 Hz"), from SONARITHM's shared unit messages (DL-P12).
   * It is what the field shows, so it is what a screen reader reads.
   */
  readonly formatValue: (value: number) => string;
  /** Called with a committed value (on Enter, blur or a step), never with `NaN`. */
  readonly onChange: (value: number) => void;
  readonly minValue?: number;
  readonly maxValue?: number;
  /** The arrow keys' step. */
  readonly step?: number;
  /** The message shown and announced when the typed text is not a number in this unit. */
  readonly invalidMessage: string;
  /** An error from elsewhere (validation of the spec), shown below the field. */
  readonly errorMessage?: string;
  readonly isDisabled?: boolean;
}

function clamp(value: number, min?: number, max?: number): number {
  return Math.min(max ?? Infinity, Math.max(min ?? -Infinity, value));
}

/**
 * A number field that shows and speaks its unit: "Pitch range high, 1400 Hz". As React Aria's
 * number fields are, it is a text box described as a "Number field", so a screen reader keeps
 * its editing keys; the range goes in `description`. Typing accepts the number alone or
 * with its unit and an SI prefix ("1.4 kHz"); Enter or leaving the field commits it, and
 * Up and Down step. Text that is not a number in the unit is kept, marked invalid, and the
 * reason is shown in words (#389).
 *
 * Built on React Aria's `useNumberField` with a state of its own, because React Aria
 * Components' `NumberField` formats and parses only through `Intl.NumberFormat`, whose units
 * have no hertz, decibels or cents (F-171).
 */
export function UnitNumberField(props: UnitNumberFieldProps) {
  const {
    label,
    description,
    value,
    unit,
    formatValue,
    onChange,
    minValue,
    maxValue,
    step = 1,
    invalidMessage,
    errorMessage,
    isDisabled = false,
  } = props;
  const { locale } = useLocale();
  const inputRef = useRef<HTMLInputElement>(null);
  const shown = Number.isNaN(value) ? "" : formatValue(value);
  // What the user is typing, until it is committed; `null` shows the value.
  const [typing, setTyping] = useState<string | null>(null);
  const [unreadable, setUnreadable] = useState(false);

  const state = useMemo((): NumberFieldState => {
    const inputValue = typing ?? shown;
    const parsed =
      typing === null
        ? value
        : (parseQuantity(typing, unit, locale) ?? Number.NaN);
    const commitNumber = (next: number) => {
      setTyping(null);
      setUnreadable(false);
      const clamped = clamp(next, minValue, maxValue);
      if (clamped !== value) onChange(clamped);
    };
    const invalid = unreadable || errorMessage !== undefined;
    const validation = {
      isInvalid: invalid,
      validationErrors: invalid
        ? [unreadable ? invalidMessage : (errorMessage ?? "")]
        : [],
      validationDetails: {} as ValidityState,
    };
    const stepFrom = (base: number, by: number) => {
      const start = Number.isNaN(base) ? (minValue ?? 0) : base;
      commitNumber(start + by);
    };
    return {
      inputValue,
      numberValue: parsed,
      defaultNumberValue: Number.NaN,
      ...(minValue === undefined ? {} : { minValue }),
      ...(maxValue === undefined ? {} : { maxValue }),
      canIncrement:
        maxValue === undefined || Number.isNaN(parsed) || parsed < maxValue,
      canDecrement:
        minValue === undefined || Number.isNaN(parsed) || parsed > minValue,
      validate: isPartialQuantity,
      setInputValue: (text: string) => {
        setTyping(text);
        setUnreadable(false);
      },
      setNumberValue: commitNumber,
      commit: (text?: string) => {
        const source = text ?? typing;
        if (source === null) return;
        if (source.trim() === "") {
          setTyping(null);
          return;
        }
        const next = parseQuantity(source, unit, locale);
        if (next === null) {
          setUnreadable(true);
          return;
        }
        commitNumber(next);
      },
      increment: () => {
        stepFrom(parsed, step);
      },
      decrement: () => {
        stepFrom(parsed, -step);
      },
      incrementToMax: () => {
        if (maxValue !== undefined) commitNumber(maxValue);
      },
      decrementToMin: () => {
        if (minValue !== undefined) commitNumber(minValue);
      },
      realtimeValidation: validation,
      displayValidation: validation,
      updateValidation: () => undefined,
      resetValidation: () => undefined,
      commitValidation: () => undefined,
    };
  }, [
    typing,
    shown,
    value,
    unit,
    locale,
    minValue,
    maxValue,
    onChange,
    unreadable,
    errorMessage,
    invalidMessage,
    step,
  ]);

  const {
    labelProps,
    groupProps,
    inputProps,
    descriptionProps,
    errorMessageProps,
  } = useNumberField(
    {
      label,
      ...(description === undefined ? {} : { description }),
      isDisabled,
      isInvalid: state.displayValidation.isInvalid,
      validationBehavior: "aria",
      ...(minValue === undefined ? {} : { minValue }),
      ...(maxValue === undefined ? {} : { maxValue }),
      step,
      isWheelDisabled: true,
    },
    state,
    inputRef,
  );
  const { focusProps, isFocused, isFocusVisible } = useFocusRing({
    isTextInput: true,
  });
  const { hoverProps, isHovered } = useHover({ isDisabled });
  const error = state.displayValidation.validationErrors[0];
  return (
    <div className={cx(styles.field)}>
      <label {...labelProps} className={cx(styles.label)}>
        {label}
      </label>
      <div {...groupProps} className={cx(styles.group)}>
        <input
          {...mergeProps(inputProps, focusProps, hoverProps)}
          // Units are typed as letters ("1.2 kHz"), so touch keyboards offer them.
          inputMode="text"
          ref={inputRef}
          className={cx(styles.input)}
          data-focused={isFocused || undefined}
          data-focus-visible={isFocusVisible || undefined}
          data-hovered={isHovered || undefined}
          data-invalid={state.displayValidation.isInvalid || undefined}
          data-disabled={isDisabled || undefined}
        />
      </div>
      {description !== undefined && (
        <span {...descriptionProps} className={cx(styles.description)}>
          {description}
        </span>
      )}
      {error !== undefined && error !== "" && (
        <span {...errorMessageProps} className={cx(styles.error)}>
          {error}
        </span>
      )}
    </div>
  );
}
