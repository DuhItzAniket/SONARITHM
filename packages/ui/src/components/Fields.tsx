// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { ReactNode, RefObject } from "react";
import { useContext, useLayoutEffect, useRef } from "react";
import type {
  ComboBoxProps as AriaComboBoxProps,
  ListBoxItemProps as AriaListBoxItemProps,
  ListBoxProps as AriaListBoxProps,
  NumberFieldProps as AriaNumberFieldProps,
  SelectProps as AriaSelectProps,
  TextFieldProps as AriaTextFieldProps,
} from "react-aria-components";
import {
  Button as AriaButton,
  ComboBox as AriaComboBox,
  FieldError,
  Group,
  Input,
  Label,
  ListBox as AriaListBox,
  ListBoxItem as AriaListBoxItem,
  NumberField as AriaNumberField,
  NumberFieldStateContext,
  Popover,
  Select as AriaSelect,
  SelectStateContext,
  SelectValue,
  Text,
  TextField as AriaTextField,
} from "react-aria-components";

import { Chevron } from "../icons/Chevron.tsx";
import { cx } from "./cx.ts";
import { everyDigit, mayBecomeExponent } from "./exact-number.ts";
import styles from "./fields.module.css";
import overlays from "./overlays.module.css";
import { ownScrollKeys } from "./scroll-keys.ts";
import { TriggerInView } from "./TriggerInView.tsx";

/** What every labelled field takes besides its own props. */
interface FieldText {
  /** The visible label, which names the field. */
  readonly label: string;
  /** Help text, linked with `aria-describedby`. */
  readonly description?: string;
  /** The error shown and announced when the field is invalid (`isInvalid`). */
  readonly errorMessage?: string;
}

function Messages({
  description,
  errorMessage,
}: {
  readonly description: string | undefined;
  readonly errorMessage: string | undefined;
}) {
  return (
    <>
      {description !== undefined && (
        <Text slot="description" className={cx(styles.description)}>
          {description}
        </Text>
      )}
      <FieldError className={cx(styles.error)}>{errorMessage}</FieldError>
    </>
  );
}

/** Props for {@link NumberField}. */
export interface NumberFieldProps
  extends FieldText, Omit<AriaNumberFieldProps, "className" | "style"> {}

/**
 * A number input (APG Spinbutton) that formats and parses its unit through `formatOptions`
 * (`{ style: "unit", unit: "second" }`): the value reads "2.5 s" and typing "2.5" or "2.5 s"
 * both work. Arrow keys step; PageUp and PageDown take larger steps.
 *
 * What is typed is kept as it is, and what is shown is all of the value (F-351). React Aria
 * writes back the value it can show, and shows three decimals unless it is told otherwise, so
 * 0.0001 became 0 on leaving the field, and a value nobody touched was rounded too. A field
 * with a `step` keeps multiples of it, and one with limits keeps to them; it then shows and
 * announces what it kept.
 *
 * A field of plain numbers without a step also takes an exponent ("1.5e-7").
 */
export function NumberField({
  label,
  description,
  errorMessage,
  formatOptions,
  ...props
}: NumberFieldProps) {
  const exponents =
    props.step === undefined &&
    (formatOptions?.style ?? "decimal") === "decimal";
  return (
    <AriaNumberField
      {...props}
      formatOptions={everyDigit(formatOptions)}
      className={cx(styles.field)}
    >
      <Label className={cx(styles.label)}>{label}</Label>
      <Input className={cx(styles.input)} />
      {exponents && <TakesExponents />}
      <Messages description={description} errorMessage={errorMessage} />
    </AriaNumberField>
  );
}

/**
 * Lets the {@link NumberField} around it take an exponent. React Aria reads "1e-5" when it is
 * pasted, but drops the letter when it is typed, so that the field held 15 (F-351). Its state
 * decides which text may stand in the field; this widens that one answer, before any key can
 * ask. The story's keyboard test fails if an upgrade changes it.
 */
function TakesExponents() {
  const state = useContext(NumberFieldStateContext);
  useLayoutEffect(() => {
    if (state === null) return;
    const number = state.validate.bind(state);
    Object.assign(state, {
      validate: (text: string) =>
        number(text) || mayBecomeExponent(text, number),
    });
  }, [state]);
  return null;
}

/** Props for {@link TextField}. */
export interface TextFieldProps
  extends FieldText, Omit<AriaTextFieldProps, "className" | "style"> {}

/**
 * A one-line text input: an expression, a name. The description and the error are linked
 * with `aria-describedby`; the error shows only while `isInvalid`, as text beside the
 * field, and is not a live region, so typing is never interrupted by it.
 */
export function TextField({
  label,
  description,
  errorMessage,
  ...props
}: TextFieldProps) {
  return (
    <AriaTextField {...props} className={cx(styles.field)}>
      <Label className={cx(styles.label)}>{label}</Label>
      <Input className={cx(styles.input)} />
      <Messages description={description} errorMessage={errorMessage} />
    </AriaTextField>
  );
}

/** Props for {@link Select}. */
export interface SelectProps<T extends object>
  extends
    FieldText,
    Omit<AriaSelectProps<T>, "className" | "style" | "children"> {
  /** The options: {@link Option} elements. */
  readonly children: ReactNode;
}

/** A single choice from a short list (APG Listbox in a popover): the scale selector. */
export function Select<T extends object>({
  label,
  description,
  errorMessage,
  children,
  ...props
}: SelectProps<T>) {
  const trigger = useRef<HTMLButtonElement>(null);
  return (
    <AriaSelect {...props} className={cx(styles.field)}>
      <Label className={cx(styles.label)}>{label}</Label>
      <AriaButton ref={trigger} className={cx(styles.trigger)}>
        <SelectValue />
        <Chevron className={cx(styles.chevron)} />
      </AriaButton>
      <Messages description={description} errorMessage={errorMessage} />
      <SelectInView trigger={trigger} />
      <Popover className={cx(overlays.popover)}>
        <AriaListBox ref={ownScrollKeys} className={cx(styles.list)}>
          {children}
        </AriaListBox>
      </Popover>
    </AriaSelect>
  );
}

/** {@link TriggerInView} for the {@link Select} around it. */
function SelectInView({
  trigger,
}: {
  readonly trigger: RefObject<HTMLButtonElement | null>;
}) {
  const state = useContext(SelectStateContext);
  return <TriggerInView isOpen={state?.isOpen === true} trigger={trigger} />;
}

/** Props for {@link ComboBox}. */
export interface ComboBoxProps<T extends object>
  extends
    FieldText,
    Omit<AriaComboBoxProps<T>, "className" | "style" | "children"> {
  /** The options: {@link Option} elements. */
  readonly children: ReactNode;
  /** The name of the button that opens the list. */
  readonly openLabel: string;
}

/** Type to filter a long list (APG Combobox): the concept selector. */
export function ComboBox<T extends object>({
  label,
  description,
  errorMessage,
  openLabel,
  children,
  ...props
}: ComboBoxProps<T>) {
  return (
    <AriaComboBox {...props} className={cx(styles.field)}>
      <Label className={cx(styles.label)}>{label}</Label>
      <Group className={cx(styles.group)}>
        <Input className={cx(styles.input)} />
        <AriaButton aria-label={openLabel} className={cx(styles.trigger)}>
          <Chevron className={cx(styles.chevron)} />
        </AriaButton>
      </Group>
      <Messages description={description} errorMessage={errorMessage} />
      <Popover className={cx(overlays.popover)}>
        <AriaListBox ref={ownScrollKeys} className={cx(styles.list)}>
          {children}
        </AriaListBox>
      </Popover>
    </AriaComboBox>
  );
}

/** Props for {@link ListBox}. */
export interface ListBoxProps<T extends object> extends Omit<
  AriaListBoxProps<T>,
  "className" | "style" | "aria-label"
> {
  /** The list's accessible name. */
  readonly label: string;
}

/** A list of choices shown in place (APG Listbox). */
export function ListBox<T extends object>({
  label,
  ...props
}: ListBoxProps<T>) {
  return (
    <AriaListBox
      {...props}
      ref={ownScrollKeys}
      aria-label={label}
      className={cx(styles.list)}
    />
  );
}

/** Props for {@link Option}. */
export interface OptionProps extends Omit<
  AriaListBoxItemProps,
  "className" | "style" | "children"
> {
  readonly children: string;
  /** A second line that a screen reader says after the name, such as an effect to expect. */
  readonly description?: string;
}

/** One option of a {@link Select}, {@link ComboBox} or {@link ListBox}. */
export function Option({ children, description, ...props }: OptionProps) {
  return (
    <AriaListBoxItem
      {...props}
      textValue={children}
      className={cx(styles.option)}
    >
      {description === undefined ? (
        children
      ) : (
        <span className={cx(styles.twoLines)}>
          <Text slot="label">{children}</Text>
          <Text slot="description" className={cx(styles.description)}>
            {description}
          </Text>
        </span>
      )}
    </AriaListBoxItem>
  );
}
