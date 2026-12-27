// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { TableQuery } from "@sonarithm/ipc";
import type { Localizer } from "@sonarithm/i18n";

/** The longest text the app core searches for, in characters (`SNR-APP-105`). */
export const FIND_TEXT_MAX = 256;

/** Whether the app core would refuse `text`. It counts code points, as Rust's `char`s. */
export function isTooLong(text: string): boolean {
  return Array.from(text).length > FIND_TEXT_MAX;
}

/** What to find in the table, as the dialog has it. */
export interface FindWhat {
  readonly text: string;
  /** The one field to look in; `null` for all of them. */
  readonly field: string | null;
}

/**
 * The number `text` is in `locale`, as plain decimal text ("-1234.5"), or `null` when it is
 * none: digits in groups as the locale writes them or in none, with its decimal separator
 * and a sign. It never goes through a JavaScript number, which cannot hold every 64-bit
 * integer. A plus sign is dropped; "1e3" is not a number here, only text.
 */
export function plainDecimal(text: string, locale: string): string | null {
  const parts = new Intl.NumberFormat(locale).formatToParts(12345678.9);
  const part = (type: "group" | "decimal", other: string) =>
    parts.find((p) => p.type === type)?.value ?? other;
  const quoted = (separator: string) =>
    // Every space a locale groups with stands for any other, as no keyboard has them all.
    /^\s$/u.test(separator)
      ? "\\s"
      : separator.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const group = quoted(part("group", ","));
  const number = new RegExp(
    `^([+\\-\u2212]?)(\\d{1,3}(?:${group}\\d{3})+|\\d+)(?:${quoted(part("decimal", "."))}(\\d+))?$`,
    "u",
  );
  const found = number.exec(text.trim());
  if (found === null) return null;
  const [, sign = "", whole = "", fraction] = found;
  const minus = sign === "-" || sign === "\u2212" ? "-" : "";
  const digits = whole.replace(/\D/g, "");
  return `${minus}${digits}${fraction === undefined ? "" : `.${fraction}`}`;
}

/**
 * The query for `text` (ADR-0017 "Finding a cell"): the app core gets the number as plain
 * text, and is told when the text is a word the table shows for true, false or a missing
 * value, since it never sees localized text.
 */
export function queryOf(t: Localizer, text: string): TableQuery {
  const wanted = text.trim();
  const same = (id: string) =>
    wanted.localeCompare(t.format(id), t.locale, { sensitivity: "accent" }) ===
    0;
  return {
    text: wanted,
    number: plainDecimal(wanted, t.locale),
    truth: same("ui-table-yes") ? true : same("ui-table-no") ? false : null,
    missing: same("ui-table-no-value"),
  };
}
