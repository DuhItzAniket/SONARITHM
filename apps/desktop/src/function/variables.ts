// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { DiagnosticInfo } from "@sonarithm/ipc";

/**
 * The names in a function's expression that stand for a number, as `a` in `a*x^2` (C03-T08).
 * A name gets a value only when the person asks for it: taken for a number by itself, a
 * mistyped `pie*x` would open as another function than the one that was meant.
 */

/** The most names a function gives a value (ADR-0028: `SNR-ENG-403` above it). */
export const MAX_VARIABLES = 16;

/** `SNR-ENG-401`: the expression has a name that the app core does not know. */
const UNKNOWN_NAME = "SNR-ENG-401";

/** What the name of a number may be (ADR-0028). */
const NAME = /^[A-Za-z][A-Za-z0-9_]{0,31}$/;

/** A name without a value, and the character where it stands, counted from 1. */
export interface Unknown {
  readonly name: string;
  readonly at: number;
}

/**
 * The name that `expr` stopped at, when it can stand for a number; `null` for any other
 * refusal: a name with a bracket after it is an unknown function, and `log` is one that the
 * app core asks to be written otherwise.
 */
export function unknownName(
  expr: string,
  diagnostic: Pick<DiagnosticInfo, "code"> | undefined,
  span: readonly [number, number] | null,
): Unknown | null {
  if (diagnostic?.code !== UNKNOWN_NAME || span === null) return null;
  const [at, length] = span;
  // The app core counts characters, not UTF-16 units.
  const characters = Array.from(expr);
  const name = characters.slice(at - 1, at - 1 + length).join("");
  const next = characters
    .slice(at - 1 + length)
    .join("")
    .trimStart();
  return NAME.test(name) && name !== "log" && !next.startsWith("(")
    ? { name, at }
    : null;
}

/** The names that have a value in `values` and stand in `expr`, in the order they are met. */
export function namesIn(
  expr: string,
  values: Readonly<Record<string, number>>,
): string[] {
  const met = expr.match(/[A-Za-z][A-Za-z0-9_]*/g) ?? [];
  return [...new Set(met)].filter((name) => Object.hasOwn(values, name));
}

/**
 * A first step for a range that the person has not divided yet: a thousandth of it, as the
 * default of 1,000 samples, with one digit that counts, so it is short to hear.
 */
export function firstStep(from: number, to: number): number {
  const step = (to - from) / 1000;
  return Number.isFinite(step) && step > 0 ? Number(step.toPrecision(1)) : 0.01;
}
