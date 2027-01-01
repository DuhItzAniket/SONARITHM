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
// story's keyboard test fails if an upgrade changes it (F-230).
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
  /**
   * The unit the value is in; typed values may use it with SI prefixes ("1.2 kHz"). With
   * `null`, only the words of `formatValue` and `speakValue` may stand beside the number.
   */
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
  /** Whether `minValue` itself is not allowed: the lowest value is then `minValue + step`. */
  readonly minExclusive?: boolean;
  /** Whether only whole numbers are allowed: typed values are rounded. */
  readonly integer?: boolean;
  /**
   * Called when a typed value was outside the range or not whole, with the value the field
   * committed instead, so the feature can say it (the change itself is not silent).
   */
  readonly onAdjusted?: (value: number) => void;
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

/** The digits after the decimal point in `value` as written ("0.1" → 1). */
function decimals(value: number): number {
  if (!Number.isFinite(value)) return 0;
  const [, fraction = ""] = String(value).split(".");
  // "1.5e-7" has eight: the seven of the exponent and one before it.
  const small =
    /^(\d*)e-(\d+)$/.exec(fraction) ?? /()e-(\d+)$/.exec(String(value));
  return small === null
    ? fraction.length
    : (small[1] ?? "").length + Number(small[2]);
}

/** `value` rounded to `places` decimals, so steps of 0.1 give 0.3, not 0.30000000000000004. */
function roundTo(value: number, places: number): number {
  return Number(value.toFixed(Math.min(places, 15)));
}

/**
 * A number field that says its unit (#389, B05-T02; keyboard-and-navigation §5.8): a spin
 * button whose value text is the value with its unit in words ("Pitch range high, spin
 * button, 1,400 hertz"), with the range on `aria-valuemin` and `aria-valuemax` and in the
 * description. Up and Down step, PageUp and PageDown take large steps; Home and End keep
 * moving the caret, since this is a text field too.
 *
 * Typing takes the number alone, with its unit and an SI prefix ("1.2 kHz"), or in the words
 * that the field itself shows or says ("7 points per second", "1,200 hertz"); Enter or
 * leaving the field commits it, and the committed value is announced ("1,200 hertz"). Text
 * that is not a number in the unit stays as typed and is marked invalid with the reason in
 * words, while the value stays the last valid one, so a screen reader still reports it.
 *
 * Built from React Aria's `useSpinButton` and `useField` hooks, as the Slider is from its
 * slider hooks, because React Aria Components' `NumberField` formats only through
 * `Intl.NumberFormat`, which has no hertz, decibels or cents (F-171), and is a text box on
 * which a value text with a unit is not allowed (F-230).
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
    minExclusive = false,
    integer = false,
    onAdjusted,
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

  // The lowest allowed value: an exclusive minimum is one step above it.
  const lowest =
    minValue === undefined
      ? undefined
      : minExclusive
        ? roundTo(minValue + step, decimals(minValue) + decimals(step))
        : minValue;
  /** Commits `next`, within the range and whole if it must be; `typed` says it was typed. */
  const commitNumber = (next: number, typed = false) => {
    setTyping(null);
    setUnreadable(false);
    let allowed = clamp(next, lowest, maxValue);
    if (integer) allowed = clamp(Math.round(allowed), lowest, maxValue);
    if (typed && allowed !== next) onAdjusted?.(allowed);
    if (allowed !== value) onChange(allowed);
  };
  /**
   * The number in a typed text. The field's own words are taken too, as it shows and as it
   * says them, in the form of the value it holds and in that of the typed number: "7 points
   * per second", or "7 point per second" where "1 point per second" stood (F-391).
   */
  const read = (text: string): number | null =>
    parseQuantity(text, unit, locale, (number) =>
      (hasValue ? [number, value] : [number]).flatMap((x) => [
        formatValue(x),
        speakValue(x),
      ]),
    );
  /** One step from the current value, rounded to the step's decimals. */
  const stepBy = (delta: number) => {
    const start = from();
    commitNumber(
      roundTo(start + delta, Math.max(decimals(start), decimals(delta))),
    );
  };
  /** Commits what was typed; text that is not a number in the unit is kept and marked. */
  const commit = () => {
    if (typing === null) return;
    if (typing.trim() === "") {
      setTyping(null);
      return;
    }
    const next = read(typing);
    if (next === null) {
      setUnreadable(true);
      return;
    }
    commitNumber(next, true);
  };
  const from = (): number => {
    const typed = typing === null ? null : read(typing);
    return typed ?? (hasValue ? value : (lowest ?? 0));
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
    ...(lowest === undefined ? {} : { minValue: lowest }),
    ...(maxValue === undefined ? {} : { maxValue }),
    isDisabled,
    onIncrement: () => {
      stepBy(step);
    },
    onDecrement: () => {
      stepBy(-step);
    },
    onIncrementPage: () => {
      stepBy(largeStep);
    },
    onDecrementPage: () => {
      stepBy(-largeStep);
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
