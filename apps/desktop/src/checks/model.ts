// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type {
  FindingInfo,
  FixInfo,
  PatchOp,
  ReplyFor,
  SpecEditInfo,
} from "@sonarithm/ipc";

/**
 * The Checks tab's findings (C05-T11; ADR-0017 "Checks"), without React, so that Node tests
 * it: which findings the tab shows, and the edits it makes itself. The fixes are the app
 * core's.
 */

/** The findings of the last compile, and the fixes once they are worked out. */
export interface Findings {
  readonly list: readonly Finding[];
  readonly experimental: boolean;
  /** What a fix is applied with: the app core refuses one of an older generation. */
  readonly generation: number;
}

/** One finding of the tab. */
export interface Finding {
  /** Stays the same while the finding does, so the focus stays on its row. */
  readonly id: string;
  readonly info: FindingInfo;
  readonly fix: Fix;
}

/** What is known of a finding's fix. */
export type Fix =
  /** There is no edit to try: the finding needs a decision about the data. */
  | { readonly kind: "never" }
  /** There is one, and the app core works out whether it settles the finding. */
  | { readonly kind: "looking" }
  /** It does not. */
  | { readonly kind: "none" }
  | { readonly kind: "edit"; readonly edit: SpecEditInfo };

/**
 * Whether the tab shows a finding. The notes about defaults that carry a lint rule are in the
 * Diagnostics tab: they judge nothing, and among them a warning is hard to find.
 */
function shows({ diagnostic }: FindingInfo): boolean {
  return (
    diagnostic.severity !== "info" || diagnostic.code.startsWith("SNR-LINT-")
  );
}

/** The reply to `lint_list`, with the fixes of the same generation when they have come. */
export function findingsOf(
  reply: ReplyFor<"lint_list">,
  fixes: readonly FixInfo[] | null,
): Findings {
  const seen = new Map<string, number>();
  const list = reply.findings.flatMap((info, place): Finding[] => {
    if (!shows(info)) return [];
    const { code, pointer } = info.diagnostic;
    const key = `${code} ${pointer ?? ""}`;
    const count = seen.get(key) ?? 0;
    seen.set(key, count + 1);
    const edit = fixes?.find(({ finding }) => finding === place)?.edit;
    const fix: Fix = !info.fixable
      ? { kind: "never" }
      : fixes === null
        ? { kind: "looking" }
        : edit === undefined
          ? { kind: "none" }
          : { kind: "edit", edit };
    return [{ id: `${key} ${String(count)}`, info, fix }];
  });
  return {
    list,
    experimental: reply.experimental,
    generation: reply.generation,
  };
}

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function parsed(text: string | null): Record<string, unknown> {
  try {
    const spec: unknown = JSON.parse(text ?? "{}");
    return isObject(spec) ? spec : {};
  } catch {
    // The app core refuses the edit of a text that is not JSON, and says why.
    return {};
  }
}

/** The track a pointer such as `/tracks/0/channels/pan` is in; `null` for the whole spec. */
export function trackAt(
  text: string | null,
  pointer: string | null,
): string | null {
  const index = /^\/tracks\/(\d+)(?:\/|$)/.exec(pointer ?? "")?.[1];
  const { tracks } = parsed(text);
  if (index === undefined || !Array.isArray(tracks)) return null;
  const track: unknown = tracks[Number(index)];
  return isObject(track) && typeof track.id === "string" ? track.id : null;
}

/** Whether the spec is of version 0.1, which has no `lint` (RFC-0004 §8). */
const isFirstVersion = (spec: Record<string, unknown>) =>
  spec.specVersion === "0.1";

/** Whether an edit of `lint` also raises the version of the spec, so that it can be said. */
export function raisesVersion(text: string | null): boolean {
  return isFirstVersion(parsed(text));
}

/**
 * The edits that let a spec have `lint`, which came with version 0.2. The step from 0.1
 * changes nothing else (RFC-0004 §9), so it goes in the same edit.
 */
function versionPatch(spec: Record<string, unknown>): PatchOp[] {
  return isFirstVersion(spec)
    ? [
        { op: "test", path: "/specVersion", value: "0.1" },
        { op: "replace", path: "/specVersion", value: "0.2" },
      ]
    : [];
}

/** Turns `rule` off for `track`, or for the whole spec, with the reason the spec asks for. */
export function suppressPatch(
  text: string | null,
  rule: string,
  track: string | null,
  reason: string,
): PatchOp[] {
  const spec = parsed(text);
  const { lint } = spec;
  const one = { rule, ...(track === null ? {} : { track }), reason };
  const add: PatchOp = !isObject(lint)
    ? { op: "add", path: "/lint", value: { suppress: [one] } }
    : Array.isArray(lint.suppress)
      ? { op: "add", path: "/lint/suppress/-", value: one }
      : { op: "add", path: "/lint/suppress", value: [one] };
  return [...versionPatch(spec), add];
}

/** Turns the experimental rules on, or takes the key away for the default. */
export function experimentalPatch(text: string | null, on: boolean): PatchOp[] {
  const spec = parsed(text);
  const { lint } = spec;
  if (on) {
    return [
      ...versionPatch(spec),
      isObject(lint)
        ? { op: "add", path: "/lint/experimental", value: true }
        : { op: "add", path: "/lint", value: { experimental: true } },
    ];
  }
  if (!isObject(lint) || !Object.hasOwn(lint, "experimental")) return [];
  return [
    {
      op: "remove",
      path: Object.keys(lint).length === 1 ? "/lint" : "/lint/experimental",
    },
  ];
}
