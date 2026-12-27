// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { NumberArg } from "@sonarithm/i18n";

/** A number with at most this many digits is written in full. */
const SHORT = 10;

/**
 * A number that a person typed, or may have typed, as a message argument: written in full
 * when it is short, so that the app says what it kept (F-351). A longer one, such as a value
 * read from a picture, is rounded to `decimals`, but never so far that a small number reads
 * as 0.
 */
export function shownNumber(value: number, decimals = 3): NumberArg {
  if (value === 0 || !Number.isFinite(value)) return { number: value };
  const [digits = "", power = "0"] = Math.abs(value).toExponential().split("e");
  const after = digits.length > 1 ? digits.length - 2 : 0;
  const needed = Math.max(0, after - Number(power));
  if (after < SHORT) return fraction(value, needed);
  // Four digits of a small number say how small it is.
  return fraction(
    value,
    Math.max(decimals, Math.min(needed, 3 - Number(power))),
  );
}

/** `Intl.NumberFormat` takes at most 100 decimals. */
function fraction(value: number, digits: number): NumberArg {
  return { number: value, maximumFractionDigits: Math.min(100, digits) };
}
