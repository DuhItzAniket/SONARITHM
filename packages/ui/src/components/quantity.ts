// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

/**
 * Reading a number typed with or without its unit (#389, B05-T02): "1400", "1400 Hz",
 * "1.4 kHz", "250 ms" in a field of seconds. Formatting stays with the caller's Fluent unit
 * messages (DL-P12); this only parses what people type.
 */

/** A field's unit: the spec's unit keys (ADR-0017 `channels`), or `null` for a plain number. */
export type QuantityUnit = "hz" | "midi" | "cents" | "s" | "ms" | "db" | null;

/** The symbols each unit accepts, lower case, with the factor to the field's unit. */
const SYMBOLS: Readonly<Record<string, Readonly<Record<string, number>>>> = {
  hz: { "": 1, hz: 1, khz: 1e3, mhz: 1e6 },
  s: { "": 1, s: 1, sec: 1, secs: 1, ms: 1e-3, µs: 1e-6, us: 1e-6, min: 60 },
  ms: { "": 1, ms: 1, s: 1e3, sec: 1e3, µs: 1e-3, us: 1e-3 },
  db: { "": 1, db: 1 },
  cents: { "": 1, cent: 1, cents: 1, ct: 1, "¢": 1 },
  midi: { "": 1 },
};

/** The decimal and grouping separators of `locale`. */
function separators(locale: string): { decimal: string; group: string } {
  const parts = new Intl.NumberFormat(locale).formatToParts(12345.6);
  return {
    decimal: parts.find((p) => p.type === "decimal")?.value ?? ".",
    group: parts.find((p) => p.type === "group")?.value ?? ",",
  };
}

const MINUS = /^[-\u2212]/;

/** What stands before a number, the number, and what stands after it. */
const AROUND_NUMBER =
  /^(\D*?)([-+\u2212]?\s*[.,]?\d(?:[\d\s.,\u00a0\u202f']*\d)?(?:[eE][-+]?\d+)?)(.*)$/u;

/** The words of a unit as they compare: without case and with single spaces. */
const plainWords = (text: string) =>
  text.trim().replaceAll(/\s+/gu, " ").toLowerCase();

/** `text` in its parts, or `null` if there is no number in it. */
function parts(
  text: string,
): { before: string; digits: string; after: string } | null {
  const match = AROUND_NUMBER.exec(text.trim());
  if (match === null) return null;
  const [, before = "", digits = "", after = ""] = match;
  return { before: plainWords(before), digits, after: plainWords(after) };
}

/**
 * The number `text` means in a field of `unit`, or `null` if it does not read as one.
 * A unit symbol is optional; an SI prefix converts ("1.2 kHz" is 1200 in a field of hertz).
 *
 * `own` gives the texts in which the field itself writes and says a number, such as "3 points
 * per second". The words around the number there are taken around a typed one as well, so
 * that somebody who changes only the number in the field is understood, in every language
 * (F-391).
 */
export function parseQuantity(
  text: string,
  unit: QuantityUnit,
  locale = "en-US",
  own: (value: number) => readonly string[] = () => [],
): number | null {
  const typed = parts(text);
  if (typed === null) return null;
  const { decimal, group } = separators(locale);
  const normal = typed.digits
    .replace(MINUS, "-")
    .replaceAll(group, "")
    .replaceAll(/[\s\u00a0\u202f']/g, "")
    .replace(decimal, ".");
  if (!/^[-+]?(\d+\.?\d*|\.\d+)(e[-+]?\d+)?$/i.test(normal)) {
    return null;
  }
  const factors = unit === null ? { "": 1 } : SYMBOLS[unit];
  const isOwn = (written: string) => {
    const words = parts(written);
    return words?.before === typed.before && words.after === typed.after;
  };
  const factor =
    (typed.before === "" ? factors?.[typed.after] : undefined) ??
    (own(Number(normal)).some(isOwn) ? 1 : undefined);
  if (factor === undefined) {
    return null;
  }
  // Without a factor the number is kept as typed; with one, as if it had been typed in the
  // field's unit (0.3 ms is 0.0003 s, not 0.00029999999999999997).
  const value =
    factor === 1
      ? Number(normal)
      : Number((Number(normal) * factor).toPrecision(15));
  return Number.isFinite(value) ? value : null;
}

/** Whether `text` could become a quantity as typing goes on (no letters out of place). */
export function isPartialQuantity(text: string): boolean {
  return /^\s*[-+\u2212]?[\d\s.,\u00a0\u202f']*(?:[eE][-+]?\d*)?\s*[^\d\s]{0,4}\s*$/u.test(
    text,
  );
}
