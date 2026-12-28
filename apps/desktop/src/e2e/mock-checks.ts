// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { FindingInfo, FixInfo, PatchOp } from "@sonarithm/ipc";

import type { Json } from "../inspector/model.ts";
import { at } from "../inspector/model.ts";

/**
 * A small lint for the mock host (C05-T11), with the app core's codes, rules and words for
 * three rules: pan that repeats the pitch (SDR-27) and pitches outside the expanded range
 * (A11Y-14), which have a fix, and loudness that carries data (SDR-23), which has none. As in
 * the app core, a note about a default is among the findings, and a rule that the spec turns
 * off gives a note in place of its finding. The app core's own tests cover the real rules.
 */

const isRecord = (value: unknown): value is Record<string, Json> =>
  typeof value === "object" && value !== null && !Array.isArray(value);
const listOf = (value: Json | undefined): readonly Json[] =>
  Array.isArray(value) ? (value as readonly Json[]) : [];

/** The text at `path`, or "" for anything else. */
const textAt = (value: Json, path: string): string => {
  const found = at(value, path);
  return typeof found === "string" ? found : "";
};

interface Rule {
  readonly code: string;
  readonly rules: string[];
  readonly rule: string;
  readonly channel: string;
  readonly fixable: boolean;
  readonly message: (track: string) => string;
}

const RULES: readonly Rule[] = [
  {
    code: "SNR-LINT-012",
    rules: ["A11Y-14", "SDR-08"],
    rule: "A11Y-14",
    channel: "",
    fixable: true,
    message: (track) =>
      `Track \`${track}\` plays 40 to 3000 Hz, outside 65 to 1480 Hz (SDR-08); pitches out there are lost with high-frequency hearing loss or small speakers (A11Y-14).`,
  },
  {
    code: "SNR-LINT-003",
    rules: ["SDR-23"],
    rule: "SDR-23",
    channel: "/channels/loudness",
    fixable: false,
    message: (track) =>
      `Track \`${track}\`: loudness carries data. Loudness distorts pitch judgments and must never be the primary channel for precise values (SDR-23).`,
  },
  {
    code: "SNR-LINT-005",
    rules: ["SDR-27"],
    rule: "SDR-27",
    channel: "/channels/pan",
    fixable: true,
    message: (track) =>
      `Track \`${track}\`: one field drives both pitch and pan. Analysis mode avoids redundant spatial encodings, which hurt the reproduction of simple functions (SDR-27).`,
  },
];

function breaks(track: Json, code: string): boolean {
  if (code === "SNR-LINT-012") {
    const [low, high] = listOf(at(track, "/channels/pitch/range/hz"));
    return Number(low ?? 400) < 65 || Number(high ?? 1400) > 1480;
  }
  if (code === "SNR-LINT-003") {
    return at(track, "/channels/loudness/field") !== undefined;
  }
  const pan = at(track, "/channels/pan/field");
  return pan !== undefined && pan === at(track, "/channels/pitch/field");
}

/** The findings of a compile of `text`, as `lint_list` gives them. */
export function mockFindings(text: string): FindingInfo[] {
  const spec = JSON.parse(text) as Json;
  const suppressed = listOf(at(spec, "/lint/suppress")).filter(isRecord);
  const found: FindingInfo[] = [
    {
      diagnostic: {
        severity: "info",
        code: "SNR-SPEC-080",
        rules: ["SDR-19"],
        message: "Assumed a pace of 3 points per second.",
        pointer: "/substrate/time/pace",
      },
      fixable: false,
      rule: null,
      note: null,
    },
  ];
  listOf(at(spec, "/tracks")).forEach((track, index) => {
    const id = textAt(track, "/id");
    for (const one of RULES) {
      if (!breaks(track, one.code)) continue;
      const off = suppressed.find(
        (s) => s.rule === one.rule && (s.track ?? id) === id,
      );
      found.push({
        diagnostic:
          off === undefined
            ? {
                severity: "warning",
                code: one.code,
                rules: one.rules,
                message: one.message(id),
                pointer: `/tracks/${String(index)}${one.channel}`,
              }
            : {
                severity: "info",
                code: "SNR-LINT-007",
                rules: [one.rule],
                message: `Lint rule ${one.rule} is suppressed (${textAt(off, "/reason")}) for ${off.track === undefined ? "the spec" : `track \`${id}\``}.`,
                pointer: null,
              },
        fixable: off === undefined && one.fixable,
        rule: off === undefined ? one.rule : null,
        note: null,
      });
    }
  });
  return found;
}

/** The fixes of `findings` for `text`, as `lint_fixes` gives them. */
export function mockFixes(
  text: string,
  findings: readonly FindingInfo[],
): FixInfo[] {
  const spec = JSON.parse(text) as Json;
  return findings.flatMap(({ fixable, diagnostic }, finding): FixInfo[] => {
    const index = /^\/tracks\/(\d+)/.exec(diagnostic.pointer ?? "")?.[1];
    if (!fixable || index === undefined) return [];
    const pan = diagnostic.code === "SNR-LINT-005";
    const path = `/tracks/${index}/channels/${pan ? "pan" : "pitch/range"}`;
    const value = at(spec, path);
    if (value === undefined) return [];
    const track = textAt(spec, `/tracks/${index}/id`);
    return [
      {
        finding,
        edit: {
          label: pan
            ? `no pan for ${track}, because it repeats the pitch`
            : "pitch range back to the default (400 to 1,400 hertz)",
          patch: [
            { op: "test", path: `/tracks/${index}/id`, value: track },
            // The inspector's JSON is read-only, the protocol's is not.
            { op: "test", path, value } as PatchOp,
            { op: "remove", path },
          ],
        },
      },
    ];
  });
}
