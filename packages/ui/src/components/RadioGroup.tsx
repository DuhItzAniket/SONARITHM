// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import { createContext, useContext, useId } from "react";
import type { RadioGroupProps as RACRadioGroupProps } from "react-aria-components";
import {
  Label,
  RadioButton,
  RadioField,
  RadioGroup as RACRadioGroup,
  Text,
} from "react-aria-components";

import { cx } from "./cx.ts";
import styles from "./radio.module.css";

/** Props for {@link RadioGroup}. */
export interface RadioGroupProps extends Omit<
  RACRadioGroupProps,
  "className" | "style" | "children"
> {
  /** The visible label, which names the group. */
  readonly label: string;
  /**
   * Visible text about the choice, which describes each radio but not the group: React Aria's
   * own slot describes both, and NVDA read it with the group and again with the radio (F-309).
   * Never only a tooltip (DL-X11).
   */
  readonly description?: string;
  /** The choices, in order. */
  readonly children: React.ReactNode;
}

/** The ID of the group's description, for its radios. */
const Description = createContext<string | undefined>(undefined);

/**
 * One choice of a few, all in view (React Aria `RadioGroup`, APG Radio Group): Tab reaches
 * the selected radio, the arrows move the choice, and the chosen one is marked by a filled
 * dot as well as its colour (DL-X08).
 */
export function RadioGroup({
  label,
  description,
  children,
  ...props
}: RadioGroupProps) {
  const id = useId();
  return (
    <RACRadioGroup {...props} className={cx(styles.group)}>
      <Label className={cx(styles.label)}>{label}</Label>
      <div className={cx(styles.choices)}>
        <Description value={description === undefined ? undefined : id}>
          {children}
        </Description>
      </div>
      {description !== undefined && (
        <span id={id} className={cx(styles.description)}>
          {description}
        </span>
      )}
    </RACRadioGroup>
  );
}

/** Props for {@link Radio}. */
export interface RadioProps {
  /** The choice's value. */
  readonly value: string;
  /** The visible text, which names the radio. */
  readonly children: string;
  /**
   * Visible text the radio is described by, when the choice needs explaining: it is read
   * with the choice it belongs to, not with the group. Never only a tooltip (DL-X11).
   */
  readonly description?: string;
  /** Whether the choice cannot be made now; say why in the group's description. */
  readonly isDisabled?: boolean;
  /** Focuses the radio when it appears, as the first control of a dialog. */
  readonly autoFocus?: boolean;
}

/** One choice of a {@link RadioGroup} (React Aria `RadioField` and `RadioButton`). */
export function Radio({
  value,
  children,
  description,
  isDisabled = false,
  autoFocus = false,
}: RadioProps) {
  const about = useContext(Description);
  return (
    <RadioField
      value={value}
      isDisabled={isDisabled}
      // eslint-disable-next-line jsx-a11y/no-autofocus -- the caller's choice
      autoFocus={autoFocus}
      {...(about === undefined ? {} : { "aria-describedby": about })}
    >
      <RadioButton className={cx(styles.radio)}>
        <span className={cx(styles.dot)} aria-hidden="true" />
        {children}
      </RadioButton>
      {description !== undefined && (
        <Text slot="description" className={cx(styles.choiceDescription)}>
          {description}
        </Text>
      )}
    </RadioField>
  );
}
