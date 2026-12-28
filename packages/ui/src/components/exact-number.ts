// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

/** The options of `Intl.NumberFormat` that limit how much of a number is written. */
const DIGITS = [
  "maximumFractionDigits",
  "minimumFractionDigits",
  "maximumSignificantDigits",
  "minimumSignificantDigits",
] as const;

/** The most digits `Intl.NumberFormat` writes. It writes no more than tell a number apart. */
const ALL: Intl.NumberFormatOptions = { maximumSignificantDigits: 21 };

/**
 * `options` with every digit of the number, unless they choose the digits themselves. Such
 * text reads back as the same number, in every locale and at every size (F-351).
 */
export function everyDigit(
  options?: Intl.NumberFormatOptions,
): Intl.NumberFormatOptions {
  if (options === undefined) return ALL;
  return DIGITS.some((key) => options[key] !== undefined)
    ? options
    : { ...ALL, ...options };
}

/**
 * Whether `text` is a number with an exponent, or could become one as typing goes on: "1.5e",
 * "1.5e-", "1.5e-7". `isNumber` decides about the part before the letter.
 */
export function mayBecomeExponent(
  text: string,
  isNumber: (text: string) => boolean,
): boolean {
  const match = /^(.*\d)[eE][-+]?\d{0,3}$/u.exec(text);
  return match?.[1] !== undefined && isNumber(match[1]);
}
