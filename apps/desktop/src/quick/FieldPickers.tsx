// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import { Option, Select } from "@sonarithm/ui";

import { useLocalizer } from "../i18n.ts";

/** A field as the pickers show it: its name, and its unit when it has one. */
export interface PickableField {
  readonly name: string;
  readonly unit: string | null;
}

/** What is heard, and the field it is played along; `null` is the "no field" option. */
export interface FieldChoice {
  readonly value: string;
  readonly along: string | null;
}

/** Props for {@link FieldPickers}. */
export interface FieldPickersProps {
  /** The fields that can be heard. */
  readonly values: readonly PickableField[];
  /** The fields to play along; the chosen value is left out of the list by itself. */
  readonly along: readonly PickableField[];
  /** The choice, held by the dialog, which fills it first. */
  readonly choice: FieldChoice;
  readonly onChange: (next: FieldChoice) => void;
  /** What to play `value` along when the field played along becomes the value. */
  readonly alongFor: (value: string) => string | null;
  /** The labels and hints, already in the user's language. */
  readonly text: {
    readonly value: string;
    readonly valueHint: string;
    readonly along: string;
    readonly alongHint: string;
    /** An option for no field, such as "As it arrives"; without it there is none. */
    readonly noField?: string;
  };
}

/** Fields are data, so their keys cannot meet the key of "no field". */
const NO_FIELD = "none";
const keyOf = (name: string | null) =>
  name === null ? NO_FIELD : `field:${name}`;

/**
 * The value to hear and the field to play it along, as two selects: "Choose what to hear"
 * and the live setup use it. It keeps no state and makes no default: the dialog holds the
 * choice and fills it first.
 */
export function FieldPickers({
  values,
  along,
  choice,
  onChange,
  alongFor,
  text,
}: FieldPickersProps) {
  const t = useLocalizer();
  const options = (fields: readonly PickableField[]) =>
    fields.map(({ name, unit }) => (
      <Option key={keyOf(name)} id={keyOf(name)}>
        {unit === null || name.includes(unit)
          ? // "Temp (°C)" names its unit already.
            name
          : t.format("ui-quick-field-unit", { field: name, unit })}
      </Option>
    ));
  const nameOf = (fields: readonly PickableField[], key: unknown) =>
    fields.find(({ name }) => keyOf(name) === key)?.name ?? null;
  return (
    <>
      <Select
        label={text.value}
        description={text.valueHint}
        value={keyOf(choice.value)}
        onChange={(key) => {
          const value = nameOf(values, key);
          if (value === null) return;
          onChange({
            value,
            // A field is never played along itself.
            along: value === choice.along ? alongFor(value) : choice.along,
          });
        }}
      >
        {options(values)}
      </Select>
      <Select
        label={text.along}
        description={text.alongHint}
        value={keyOf(choice.along)}
        onChange={(key) => {
          onChange({ ...choice, along: nameOf(along, key) });
        }}
      >
        {[
          ...(text.noField === undefined
            ? []
            : [
                <Option key={NO_FIELD} id={NO_FIELD}>
                  {text.noField}
                </Option>,
              ]),
          ...options(along.filter(({ name }) => name !== choice.value)),
        ]}
      </Select>
    </>
  );
}
