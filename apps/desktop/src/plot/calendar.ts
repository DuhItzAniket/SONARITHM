// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Localizer } from "@sonarithm/i18n";
import type { FieldSummary } from "@sonarithm/ipc";
import type { PlotTicks } from "@sonarithm/viz";

/**
 * What an x field's numbers are, so that a person never meets the count behind a date
 * (keyboard §6): days since 1970, instants in some unit since then, years, or numbers.
 */
export type XKind =
  | { readonly kind: "number" }
  /** Years written as plain numbers: "1980", never "1,980". */
  | { readonly kind: "year" }
  | { readonly kind: "date" }
  | {
      readonly kind: "instant";
      /** How many of the column's units make a second. */
      readonly perSecond: number;
    };

const NUMBER: XKind = { kind: "number" };
const DAY_S = 86_400;

/** Arrow's names of the time units, long and short, and how many make a second. */
const UNITS: readonly (readonly [RegExp, number])[] = [
  [/^(Nanosecond|ns)/, 1e9],
  [/^(Microsecond|µs|us)/, 1e6],
  [/^(Millisecond|ms)/, 1e3],
  [/^(Second|s)/, 1],
];

/** What `field`'s numbers are in a plot tile (`view_get`), from its storage type. */
export function xKindOf(field: FieldSummary): XKind {
  const { dataType, fieldType } = field;
  if (dataType === "Date32") return { kind: "date" };
  if (dataType === "Date64") return { kind: "instant", perSecond: 1e3 };
  const unit = /^Timestamp\((.*)$/.exec(dataType)?.[1];
  if (unit !== undefined) {
    const found = UNITS.find(([name]) => name.test(unit));
    return found === undefined
      ? NUMBER
      : { kind: "instant", perSecond: found[1] };
  }
  return fieldType === "temporal" && /^(U?Int|Float)/.test(dataType)
    ? { kind: "year" }
    : NUMBER;
}

/**
 * What the explorer's x is for `text`'s spec over `dataset`'s `fields`: its time field's
 * kind, with instants in seconds, as the app core's navigation has them (`XType`).
 */
export function explorerX(
  text: string | null,
  fields: readonly FieldSummary[],
): XKind {
  if (text === null) return NUMBER;
  try {
    const spec = JSON.parse(text) as {
      substrate?: { time?: { field?: unknown } | null } | null;
    } | null;
    const name = spec?.substrate?.time?.field;
    const field = fields.find((candidate) => candidate.name === name);
    const x = field === undefined ? NUMBER : xKindOf(field);
    return x.kind === "instant" ? { kind: "instant", perSecond: 1 } : x;
  } catch {
    return NUMBER;
  }
}

/** The moment behind `value`, or `null` for a number or one no calendar reaches. */
function momentOf(x: XKind, value: number): Date | null {
  const ms =
    x.kind === "date"
      ? // A zoomed range ends within a day: that day.
        Math.floor(value) * DAY_S * 1e3
      : x.kind === "instant"
        ? (value / x.perSecond) * 1e3
        : Number.NaN;
  const moment = new Date(ms);
  return Number.isNaN(moment.getTime()) ? null : moment;
}

/** Dates are kept without a zone, or in UTC: they are never moved to the reader's own. */
const utc = (locale: string, options: Intl.DateTimeFormatOptions) =>
  new Intl.DateTimeFormat(locale, { ...options, timeZone: "UTC" });
const CLOCK = {
  hour: "2-digit",
  minute: "2-digit",
  second: "2-digit",
  hourCycle: "h23",
} as const;

/**
 * `value` as text, worded as the app core's announcements word it: "January 7, 2026", with
 * the time for an instant ("January 7, 2026, 14:30:00").
 */
export function xText(t: Localizer, x: XKind, value: number): string {
  const moment = momentOf(x, value);
  if (moment === null) {
    return new Intl.NumberFormat(t.locale, {
      maximumFractionDigits: 3,
      useGrouping: x.kind !== "year",
    }).format(value);
  }
  const date = utc(t.locale, { dateStyle: "long" }).format(moment);
  return x.kind === "date"
    ? date
    : t.format("announce-date-time", {
        date,
        time: utc(t.locale, CLOCK).format(moment),
      });
}

/** Steps of the axis: whole days, then parts of a day and of a second. */
const DAYS = [1, 2, 7, 14, 28, 91, 182, 365, 730, 1825, 3650, 18_250, 36_500];
const SECONDS = [
  0.001, 0.01, 0.1, 1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 900, 1800, 3600,
  7200, 10_800, 21_600, 43_200,
];

/** How the plot marks an x axis of dates, instants or years; `null` for plain numbers. */
export function ticksOf(locale: string, x: XKind): PlotTicks | null {
  if (x.kind === "number") return null;
  if (x.kind === "year") {
    const plain = new Intl.NumberFormat(locale, { useGrouping: false });
    return { text: (values) => values.map((value) => plain.format(value)) };
  }
  // How many of the column's units make a day.
  const day = x.kind === "date" ? 1 : DAY_S * x.perSecond;
  const steps = [
    ...(x.kind === "date" ? [] : SECONDS.map((s) => s * x.perSecond)),
    ...DAYS.map((days) => days * day),
  ].filter((step) => step >= 1);
  const short = utc(locale, { month: "short", day: "numeric" });
  const full = utc(locale, { dateStyle: "medium" });
  const minutes = utc(locale, {
    hour: "2-digit",
    minute: "2-digit",
    hourCycle: "h23",
  });
  const seconds = utc(locale, CLOCK);
  return {
    steps,
    text: (values, step) => {
      const years = new Set(
        values.map((value) => momentOf(x, value)?.getUTCFullYear()),
      );
      return values.map((value) => {
        const moment = momentOf(x, value);
        if (moment === null) return "";
        // Within a day the time tells the marks apart; midnight says which day begins.
        if (step < day && value % day !== 0) {
          return (step < 60 * (day / DAY_S) ? seconds : minutes).format(moment);
        }
        return (years.size > 1 ? full : short).format(moment);
      });
    },
  };
}

/**
 * The x value a person typed for `x`: a date as `2026-01-07`, or an instant as
 * `2026-01-07 14:30` with the time left out for midnight. `null` when it is no such date.
 */
export function parseX(x: XKind, text: string): number | null {
  const found =
    /^(\d{4})-(\d{1,2})-(\d{1,2})(?:[ T](\d{1,2}):(\d{2})(?::(\d{2}))?Z?)?$/.exec(
      text.trim(),
    );
  if (found === null || (x.kind !== "date" && x.kind !== "instant")) {
    return null;
  }
  const [year = 0, month = 0, day = 0, hour = 0, minute = 0, second = 0] = found
    .slice(1)
    .map((part: string | undefined) => Number(part ?? 0));
  const moment = new Date(Date.UTC(year, month - 1, day, hour, minute, second));
  // Date.UTC takes February 30 for March 2.
  if (
    moment.getUTCFullYear() !== year ||
    moment.getUTCMonth() !== month - 1 ||
    moment.getUTCDate() !== day ||
    hour > 23 ||
    minute > 59 ||
    second > 59
  ) {
    return null;
  }
  const s = moment.getTime() / 1e3;
  if (x.kind === "instant") return s * x.perSecond;
  return found[4] === undefined ? s / DAY_S : null;
}
