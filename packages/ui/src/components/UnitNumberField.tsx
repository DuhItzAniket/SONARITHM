// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { ChangeEvent, KeyboardEvent } from "react";
import { useRef, useState } from "react";
import {
  mergeProps,
  useField,
  useFocusRing,
  useHover,
  useLocale,
} from "react-aria";
// React Aria's spin button hook. It is not re-exported from the package root, so it comes
// from the package's own subpath export; the catalogue pins react-aria exactly, and the
// story's keyboard test fails if an upgrade changes it (F-229).
import { useSpinButton } from "react-aria/private/spinbutton/useSpinButton";

import { cx } from "./cx.ts";
import styles from "./fields.module.css";
import type { QuantityUnit } from "./quantity.ts";
import { parseQuantity } from "./quantity.ts";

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
  /** Writes a value with its unit symbol for the eye ("1,400 Hz"), from the unit messages. */
  readonly formatValue: (value: number) => string;
  /**
   * Says a value with its unit in words ("1,400 hertz"), from the unit messages' spoken
   * style (DL-P12): the spin button's `aria-valuetext`.
   */
  readonly speakValue: (value: number) => string;
  /** Called with a committed value (on Enter, blur or a step), never with `NaN`. */
  readonly onChange: (value: number) => void;
  readonly minValue?: number;
  readonly maxValue?: number;
  /** The arrow keys' step. */
  readonly step?: number;
  /** PageUp and PageDown's step; ten steps by default. */
  readonly largeStep?: number;
  /** The message shown when the typed text is not a number in this unit. */
  readonly invalidMessage: string;
  /** An error from elsewhere (validation of the spec), shown below the field. */
  readonly errorMessage?: string;
  readonly isDisabled?: boolean;
}

function clamp(value: number, min?: number, max?: number): number {
  return Math.min(max ?? Infinity, Math.max(min ?? -Infinity, value));
}

/**
 * A number field that says its unit (#389, B05-T02; keyboard-and-navigation §5.8): a spin
 * button whose value text is the value with its unit in words ("Pitch range high, spin
 * button, 1,400 hertz"), with the range on `aria-valuemin` and `aria-valuemax` and in the
 * description. Up and Down step, PageUp and PageDown take large steps; Home and End keep
 * moving the caret, since this is a text field too.
 *
 * Typing takes the number alone or with its unit and an SI prefix ("1.2 kHz"); Enter or
 * leaving the field commits it, and the committed value is announced ("1,200 hertz"). Text
 * that is not a number in the unit stays as typed and is marked invalid with the reason in
 * words, while the value stays the last valid one, so a screen reader still reports it.
 *
 * Built from React Aria's `useSpinButton` and `useField` hooks, as the Slider is from its
 * slider hooks, because React Aria Components' `NumberField` formats only through
 * `Intl.NumberFormat`, which has no hertz, decibels or cents (F-171), and is a text box on
 * which a value text with a unit is not allowed (F-229).
 */
export function UnitNumberField(props: UnitNumberFieldProps) {
  const {
    label,
    description,
    value,
    unit,
    formatValue,
    speakValue,
    onChange,
    minValue,
    maxValue,
    step = 1,
    largeStep = step * 10,
    invalidMessage,
    errorMessage,
    isDisabled = false,
  } = props;
  const { locale } = useLocale();
  const inputRef = useRef<HTMLInputElement>(null);
  // What the user is typing, until it is committed; `null` shows the value.
  const [typing, setTyping] = useState<string | null>(null);
  const [unreadable, setUnreadable] = useState(false);
  const hasValue = !Number.isNaN(value);

  const commitNumber = (next: number) => {
    setTyping(null);
    setUnreadable(false);
    const clamped = clamp(next, minValue, maxValue);
    if (clamped !== value) onChange(clamped);
  };
  /** Commits what was typed; text that is not a number in the unit is kept and marked. */
  const commit = () => {
    if (typing === null) return;
    if (typing.trim() === "") {
      setTyping(null);
      return;
    }
    const next = parseQuantity(typing, unit, locale);
    if (next === null) {
      setUnreadable(true);
      return;
    }
    commitNumber(next);
  };
  const from = (): number => {
    const typed = typing === null ? null : parseQuantity(typing, unit, locale);
    return typed ?? (hasValue ? value : (minValue ?? 0));
  };

  const isInvalid = unreadable || errorMessage !== undefined;
  const error = unreadable ? invalidMessage : errorMessage;
  const { labelProps, fieldProps, descriptionProps, errorMessageProps } =
    useField({
      label,
      ...(description === undefined ? {} : { description }),
      ...(error === undefined ? {} : { errorMessage: error }),
      isInvalid,
      validationBehavior: "aria",
    });
  const { spinButtonProps } = useSpinButton({
    ...(hasValue ? { value } : {}),
    textValue: hasValue ? speakValue(value) : "",
    ...(minValue === undefined ? {} : { minValue }),
    ...(maxValue === undefined ? {} : { maxValue }),
    isDisabled,
    onIncrement: () => {
      commitNumber(from() + step);
    },
    onDecrement: () => {
      commitNumber(from() - step);
    },
    onIncrementPage: () => {
      commitNumber(from() + largeStep);
    },
    onDecrementPage: () => {
      commitNumber(from() - largeStep);
    },
  });
  const { focusProps, isFocused, isFocusVisible } = useFocusRing({
    isTextInput: true,
  });
  const { hoverProps, isHovered } = useHover({ isDisabled });
  return (
    <div className={cx(styles.field)}>
      <label {...labelProps} className={cx(styles.label)}>
        {label}
      </label>
      <div className={cx(styles.group)}>
        <input
          {...mergeProps(spinButtonProps, fieldProps, focusProps, hoverProps, {
            onChange: (event: ChangeEvent<HTMLInputElement>) => {
              setTyping(event.target.value);
              setUnreadable(false);
            },
            onKeyDown: (event: KeyboardEvent<HTMLInputElement>) => {
              if (event.key === "Enter") commit();
            },
            onBlur: commit,
          })}
          ref={inputRef}
          type="text"
          // Units are typed as letters ("1.2 kHz"), so touch keyboards offer them.
          inputMode="text"
          autoComplete="off"
          spellCheck={false}
          disabled={isDisabled}
          aria-invalid={isInvalid || undefined}
          value={typing ?? (hasValue ? formatValue(value) : "")}
          className={cx(styles.input)}
          data-focused={isFocused || undefined}
          data-focus-visible={isFocusVisible || undefined}
          data-hovered={isHovered || undefined}
          data-invalid={isInvalid || undefined}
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
