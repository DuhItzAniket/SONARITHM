// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { TutorialStep } from "@sonarithm/ipc";

/** The steps of practice with feedback: the person answers, then learns what it was (SDR-37). */
export type PracticeStep = "highIsMore" | "readValue";

export const isPractice = (step: TutorialStep): step is PracticeStep =>
  step === "highIsMore" || step === "readValue";

/**
 * After how many rounds the step suggests to go on. INFER: the study behind SDR-37 had 22
 * trials; five is our guess at what people do in a tour. There is always one more.
 */
export const ROUNDS: Readonly<Record<PracticeStep, number>> = {
  highIsMore: 1,
  readValue: 5,
};

/** A part of the year, four months each. */
export type Part = "start" | "middle" | "end";
export const PARTS: readonly Part[] = ["start", "middle", "end"];

/** What the person answered: a part of the year, or degrees. */
export type Answer = Part | number;

/** One round: data that nobody has heard, one question, and the answer once it is given. */
export interface Practice {
  /** What the data and the question are made from, so that a round can be replayed. */
  readonly seed: number;
  /** The rounds in this step, from 1. */
  readonly round: number;
  /** The temperatures, from month 1. */
  readonly values: readonly number[];
  /** What the person said; `null` before that. It is never stored. */
  readonly said: Answer | null;
  /** The last answer could not be read, so the question is asked again. */
  readonly again: boolean;
}

/** A seed is a whole number of 32 bits. */
export const nextSeed = (seed: number): number => (seed + 1) >>> 0;

/** The month that is asked about, 1 to 12: from the seed, mixed so that neighbours differ. */
export function monthOf(seed: number): number {
  let x = (seed + 0x9e3779b9) >>> 0;
  x = Math.imul(x ^ (x >>> 16), 0x85ebca6b);
  x = Math.imul(x ^ (x >>> 13), 0xc2b2ae35);
  return (((x ^ (x >>> 16)) >>> 0) % 12) + 1;
}

/** The warmest month, from 1. */
export const warmest = (values: readonly number[]): number =>
  values.indexOf(Math.max(...values)) + 1;

/** What the data says to the step's question. */
export function truth(step: PracticeStep, { seed, values }: Practice): Answer {
  if (step === "readValue") return values[monthOf(seed) - 1] ?? 0;
  const month = warmest(values);
  return month <= 4 ? "start" : month <= 8 ? "middle" : "end";
}

/** More digits than this are a slip of the keys. */
const MOST_DIGITS = 6;

/**
 * Reads degrees as people type them: "21", "21.5", "21,5", "-3", "21 degrees", "about 21 °C".
 * `words` are the words that may stand beside the number, in the person's language. Anything
 * else, such as two numbers or another unit, is `null`: it is asked again, never guessed.
 */
export function readDegrees(text: string, words: string): number | null {
  const plain = text
    // Full-width digits and "℃" become the usual ones.
    .normalize("NFKC")
    .toLowerCase()
    .replace(/[\u2212\u2013]/gu, "-");
  const numbers = plain.match(/(?:[+-]\s*)?(?:\d+(?:[.,]\d+)?|[.,]\d+)/gu);
  const [number] = numbers ?? [];
  if (number === undefined || numbers?.length !== 1) return null;
  if (number.replace(/\D/gu, "").length > MOST_DIGITS) return null;
  const known = new Set(words.toLowerCase().split(/\s+/u));
  const beside = plain
    .replace(number, " ")
    .replace(/[°.,~≈!?]/gu, " ")
    .split(/\s+/u)
    .filter((word) => word !== "");
  if (!beside.every((word) => known.has(word))) return null;
  const value = Number(number.replace(/\s/gu, "").replace(",", "."));
  // Two decimals, as they are said again; `+ 0` makes "-0" a zero.
  return Math.round(value * 100) / 100 + 0;
}
