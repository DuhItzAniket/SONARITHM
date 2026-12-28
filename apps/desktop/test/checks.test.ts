// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The Checks tab's model (C05-T11): what it shows, and the edits it makes itself.
import assert from "node:assert/strict";
import { test } from "node:test";

import type { FindingInfo, PatchOp, ReplyFor } from "@sonarithm/ipc";
import { DESIGN_RULES } from "@sonarithm/ipc";

import {
  experimentalPatch,
  findingsOf,
  raisesVersion,
  suppressPatch,
  trackAt,
} from "../src/checks/model.ts";
import type { Json, PatchOp as Edit } from "../src/inspector/model.ts";
import { applyPatch } from "../src/inspector/model.ts";

const finding = (
  code: string,
  severity: string,
  pointer: string | null,
  fixable = false,
): FindingInfo => ({
  diagnostic: { code, severity, pointer, rules: ["SDR-27"], message: code },
  fixable,
  rule: "SDR-27",
  note: null,
});

const reply = (findings: FindingInfo[]): ReplyFor<"lint_list"> => ({
  reply: "lint",
  findings,
  experimental: false,
  generation: 7,
});

const EDIT = { label: "no pan for a", patch: [] };

test("c05_t11 notes about defaults are left to the Diagnostics tab", () => {
  const { list } = findingsOf(
    reply([
      finding("SNR-SPEC-080", "info", "/substrate/time/pace"),
      finding("SNR-LINT-002", "info", "/tracks/0/channels/pitch/field"),
      finding("SNR-ENG-021", "warning", "/tracks/0/channels/pitch"),
      finding("SNR-COMP-021", "error", null),
    ]),
    [],
  );
  assert.deepEqual(
    list.map(({ info }) => info.diagnostic.code),
    ["SNR-LINT-002", "SNR-ENG-021", "SNR-COMP-021"],
  );
});

test("c05_t11 a fix belongs to the finding at its place, also behind a hidden note", () => {
  const all = reply([
    finding("SNR-SPEC-080", "info", "/substrate/time/pace"),
    finding("SNR-LINT-005", "warning", "/tracks/0/channels/pan", true),
    finding("SNR-LINT-012", "warning", "/tracks/0", true),
    finding("SNR-LINT-003", "warning", "/tracks/0/channels/loudness"),
  ]);
  const kinds = (fixes: Parameters<typeof findingsOf>[1]) =>
    findingsOf(all, fixes).list.map(({ fix }) => fix.kind);
  assert.deepEqual(kinds(null), ["looking", "looking", "never"]);
  assert.deepEqual(kinds([{ finding: 1, edit: EDIT }]), [
    "edit",
    "none",
    "never",
  ]);
});

test("c05_t11 a finding keeps its ID when another goes, and two alike have two", () => {
  const pan = finding("SNR-LINT-005", "warning", "/tracks/0/channels/pan");
  const pace = finding("SNR-LINT-001", "warning", "/substrate/time/pace");
  const ids = (findings: FindingInfo[]) =>
    findingsOf(reply(findings), []).list.map(({ id }) => id);
  const before = ids([pan, pace, pace]);
  assert.equal(new Set(before).size, 3);
  assert.deepEqual(ids([pace, pace]), before.slice(1));
});

const SPEC = {
  specVersion: "0.4",
  tracks: [{ id: "a" }, { id: "b" }],
};
const after = (spec: Json, patch: readonly PatchOp[]): Json =>
  applyPatch(
    spec,
    patch.flatMap((op): Edit[] =>
      op.op === "add" || op.op === "replace"
        ? [{ op: "add", path: op.path, value: op.value as Json }]
        : op.op === "remove"
          ? [{ op: "remove", path: op.path }]
          : [],
    ),
  );

test("c05_t11 a pointer into a track names the track", () => {
  const text = JSON.stringify(SPEC);
  assert.equal(trackAt(text, "/tracks/1/channels/pan"), "b");
  assert.equal(trackAt(text, "/tracks/1"), "b");
  assert.equal(trackAt(text, "/tracks/9"), null);
  assert.equal(trackAt(text, "/substrate/time/pace"), null);
  assert.equal(trackAt(text, null), null);
  assert.equal(trackAt("{", "/tracks/0"), null);
});

test("c05_t11 a rule is turned off beside what the spec turned off already", () => {
  const off = (spec: Json, track: string | null) =>
    after(
      spec,
      suppressPatch(JSON.stringify(spec), "SDR-27", track, "Wanted."),
    );
  const one = off(SPEC, "a");
  assert.deepEqual(one, {
    ...SPEC,
    lint: { suppress: [{ rule: "SDR-27", track: "a", reason: "Wanted." }] },
  });
  assert.deepEqual(off(one, null), {
    ...SPEC,
    lint: {
      suppress: [
        { rule: "SDR-27", track: "a", reason: "Wanted." },
        { rule: "SDR-27", reason: "Wanted." },
      ],
    },
  });
  assert.deepEqual(off({ ...SPEC, lint: { experimental: true } }, "b"), {
    ...SPEC,
    lint: {
      experimental: true,
      suppress: [{ rule: "SDR-27", track: "b", reason: "Wanted." }],
    },
  });
});

// `lint` came with version 0.2, and "Choose what to hear" writes 0.1 (RFC-0004 §8, §9).
test("c05_t11 a spec of version 0.1 is raised in the same edit", () => {
  const old = { ...SPEC, specVersion: "0.1" };
  const text = JSON.stringify(old);
  // The tab says so, and only then.
  assert.equal(raisesVersion(text), true);
  assert.equal(raisesVersion(JSON.stringify(SPEC)), false);
  assert.equal(raisesVersion(null), false);
  for (const patch of [
    suppressPatch(text, "SDR-27", "a", "Wanted."),
    experimentalPatch(text, true),
  ]) {
    assert.deepEqual(patch[0], {
      op: "test",
      path: "/specVersion",
      value: "0.1",
    });
    const next = after(old, patch) as { specVersion: string; lint: unknown };
    assert.equal(next.specVersion, "0.2");
    assert.notEqual(next.lint, undefined);
  }
});

test("c05_t11 turning the experimental rules off leaves no trace of it", () => {
  const set = (spec: Json, on: boolean) =>
    after(spec, experimentalPatch(JSON.stringify(spec), on));
  const on = set(SPEC, true);
  assert.deepEqual(on, { ...SPEC, lint: { experimental: true } });
  assert.deepEqual(set(on, false), SPEC);
  const rules = { ...SPEC, lint: { rules: { "SDR-19": "off" } } };
  assert.deepEqual(set(set(rules, true), false), rules);
  assert.deepEqual(experimentalPatch(JSON.stringify(SPEC), false), []);
});

test("c05_t11 the app has the text of the rules, as the catalogue has them", () => {
  assert.equal(DESIGN_RULES["SDR-27"]?.strength, "SHOULD");
  assert.match(DESIGN_RULES["SDR-28"]?.text ?? "", /ERB/);
});
