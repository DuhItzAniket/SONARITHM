// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type {
  CorrectionsState,
  CompileReport,
  DatasetSummary,
  DiagnosticInfo,
  MockHandlers,
  SpecPatchResult,
} from "@sonarithm/ipc";
import { IpcFailure } from "@sonarithm/ipc";

import type { Json, PatchOp } from "../inspector/model.ts";
import { applyPatch, at, setPatch } from "../inspector/model.ts";
import { mockFindings, mockFixes } from "./mock-checks.ts";
import { streamSource } from "./mock-live.ts";
import { mockInstruments, mockScales } from "./mock-music.ts";

/**
 * The spec commands of the mock host (B05-T03): the session's spec, its undo history, and a
 * small validator with the app core's codes and messages for the cases the E2E tests use
 * (JSON syntax, an unknown field). The app core's own tests cover the real validator.
 *
 * A test sets `window.__SONARITHM_MOCK_SPEC__ = "<text>"` before the page loads to start
 * with a spec. At any time it may set `window.__SONARITHM_MOCK_COMPILE_MS__` to delay each
 * compile, `window.__SONARITHM_MOCK_COMPILE_NOTES__` to add that many diagnostics to each
 * compile, the last a warning, `window.__SONARITHM_MOCK_COMPILE_ERROR__` to 1 to make each
 * compile fail on the data, though the spec is valid, `window.__SONARITHM_MOCK_SPEC_SET_MS__` to delay each `spec_set`, and `window.__SONARITHM_MOCK_VALIDATE_FAILURES__` to a count of `spec_validate`
 * calls that fail as a broken transport would. `window.__SONARITHM_MOCK_FIXES_MS__` delays each
 * `lint_fixes`, and `window.__SONARITHM_MOCK_NO_FIX__` set to 1 lets no edit settle a finding.
 */
export interface MockSpec {
  readonly handlers: MockHandlers;
  /** The session's spec text. */
  text(): string | null;
  /** Replaces the spec and forgets the history, as opening a project does (B05-T09). */
  load(next: string | null): void;
  /**
   * Records a chart-point correction in the one history, as the app core does (C02-T11),
   * so Undo and Redo step it like a spec edit and reply with `corrections`.
   */
  recordCorrection(correction: MockCorrection): void;
  /** Sets the spec as one undoable edit and says no mode change, as `spec_live` does. */
  set(next: string): { text: string | null; undoToken: number | null };
}

/** A correction the history can undo and redo, and the state it leaves. */
export interface MockCorrection {
  readonly label: string;
  readonly undo: () => void;
  readonly redo: () => void;
  readonly state: () => CorrectionsState;
}

/** What the mock spec session needs of the rest of the mock host. */
export interface MockSession {
  /** Hears what the app core announces: a mode change from any edit (ADR-0017). */
  readonly say: (text: string) => void;
  /** Called with the spec, and its length, when a compile has made a Score, which replaces the last one. */
  readonly compiled: (text: string, durationS: number) => void;
  /** How long dataset `id` lasts as an audification at `k`, as the calculator says. */
  readonly audified: (id: string, k: number | null) => number;
  /** An open dataset, and whether it is a function, for `spec_quick` and field checks. */
  readonly dataset: (id: string) => {
    readonly summary: DatasetSummary;
    readonly isFunction: boolean;
  } | null;
  /** Called when a compile of anything but a stream's spec fails: listening ends too. */
  readonly failed: () => void;
  /** The fields of the stream a spec plays; `null` while it has no rows, or is not open. */
  readonly streamFields: (text: string) => readonly string[] | null;
}

/**
 * The spec `spec_quick` makes: NUMISONA's `line-overview` template over an open dataset
 * (crates/sonarithm/src/quick.rs) without its rate, which the app core leaves to the listener's
 * profile, and with the critical-point analysis for a function.
 */
export function quickText(
  dataset: string,
  x: string,
  y: string,
  isFunction = false,
): string {
  return JSON.stringify(
    {
      specVersion: "0.1",
      name: "quick",
      description: "A line chart overview: time along x, pitch for y.",
      data: { source: { kind: "dataset", id: dataset } },
      substrate: { time: { field: x } },
      // A track ID has rules that a column's name need not follow, such as "Temp (°C)".
      tracks: [
        {
          id: TRACK_ID.test(y) ? y : "value",
          mark: "tone",
          channels: { pitch: { field: y } },
        },
      ],
      ...(isFunction
        ? { analysis: { detect: ["critical-points"], cue: "earcon" } }
        : {}),
    },
    null,
    2,
  );
}

/** What a track ID may be (`SNR-SPEC-012`). */
const TRACK_ID = /^[A-Za-z][\w-]{0,63}$/;

/** The ID of the open dataset a spec reads, or `null`. */
export function datasetOf(text: string): string | null {
  try {
    const spec: unknown = JSON.parse(text);
    const data = isObject(spec) && isObject(spec.data) ? spec.data : {};
    const source = isObject(data.source) ? data.source : {};
    return source.kind === "dataset" && typeof source.id === "string"
      ? source.id
      : null;
  } catch {
    return null;
  }
}

/** The fields the mock dataset has (mock-host.ts), besides those a spec declares. */
const DATA_FIELDS = ["time", "temperature"];

function diagnostic(
  code: string,
  message: string,
  pointer: string | null,
  severity = "error",
): DiagnosticInfo {
  return { severity, code, rules: [], message, pointer };
}

function counts(diagnostics: readonly DiagnosticInfo[]) {
  return {
    errors: diagnostics.filter((d) => d.severity === "error").length,
    warnings: diagnostics.filter((d) => d.severity === "warning").length,
    info: diagnostics.filter((d) => d.severity === "info").length,
  };
}

function syntaxError(text: string): DiagnosticInfo | null {
  try {
    JSON.parse(text);
    return null;
  } catch (error) {
    const detail = error instanceof Error ? error.message : "";
    return diagnostic("SNR-SPEC-001", `Invalid JSON: ${detail}.`, null);
  }
}

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

/**
 * The mock validator: syntax first, then fields named by channels. `fields` are those of
 * the dataset the spec reads, when it reads an open one.
 */
export function validate(
  text: string,
  fields: readonly string[] = DATA_FIELDS,
): DiagnosticInfo[] {
  const syntax = syntaxError(text);
  if (syntax !== null) {
    return [syntax];
  }
  const spec: unknown = JSON.parse(text);
  if (!isObject(spec)) {
    return [diagnostic("SNR-SPEC-002", "The spec must be a JSON object.", "")];
  }
  const out: DiagnosticInfo[] = [];
  const data = isObject(spec.data) ? spec.data : {};
  const declared = isObject(data.fields) ? Object.keys(data.fields) : [];
  const known = new Set([...fields, ...declared]);
  const tracks = Array.isArray(spec.tracks) ? spec.tracks : [];
  if (!Array.isArray(spec.tracks)) {
    out.push(
      diagnostic("SNR-SPEC-003", "A required key is missing: `tracks`.", ""),
    );
  }
  tracks.forEach((track: unknown, index) => {
    const id = isObject(track) ? track.id : undefined;
    if (typeof id === "string" && !TRACK_ID.test(id)) {
      out.push(
        diagnostic(
          "SNR-SPEC-012",
          `Track ID "${id}" is invalid. Start with a letter and use only letters, digits, \`_\` and \`-\`, up to 64 characters.`,
          `/tracks/${String(index)}/id`,
        ),
      );
    }
    const channels =
      isObject(track) && isObject(track.channels) ? track.channels : {};
    // What a mark does not take, as the app core refuses it (F-324).
    const audified = isObject(track) && track.mark === "audify";
    for (const channel of Object.keys(channels)) {
      if (audified && channel !== "loudness") {
        out.push(
          diagnostic(
            "SNR-SPEC-022",
            `The \`audify\` mark does not take a \`${channel}\` channel (04 §5.3).`,
            `/tracks/${String(index)}/channels/${channel}`,
          ),
        );
      }
    }
    if (isObject(track) && track.audify !== undefined && !audified) {
      out.push(
        diagnostic(
          "SNR-SPEC-022",
          "`audify` settings apply only to tracks with the `audify` mark.",
          `/tracks/${String(index)}/audify`,
        ),
      );
    }
    for (const [channel, value] of Object.entries(channels)) {
      if (isObject(value) && typeof value.field === "string") {
        if (!known.has(value.field)) {
          out.push(
            diagnostic(
              "SNR-SPEC-070",
              `The data has no field "${value.field}". Name a field of the data, or declare it in \`data.fields\`.`,
              `/tracks/${String(index)}/channels/${channel}/field`,
            ),
          );
        }
      }
    }
  });
  tracks.forEach((track: unknown, index) => {
    const range =
      isObject(track) &&
      isObject(track.channels) &&
      isObject(track.channels.pitch)
        ? track.channels.pitch.range
        : undefined;
    const pair = isObject(range) && Array.isArray(range.hz) ? range.hz : null;
    if (pair !== null && Number(pair[0]) >= Number(pair[1])) {
      out.push(
        diagnostic(
          "SNR-SPEC-031",
          `Pitch range [${String(pair[0])}, ${String(pair[1])}] Hz is reversed. Use "polarity": "negative" to invert the mapping instead.`,
          `/tracks/${String(index)}/channels/pitch/range`,
        ),
      );
    }
  });
  // What a reset or a change of the mode must not leave behind (F-340, F-341).
  const empty = (path: string) => {
    const value = at(spec as Json, path);
    return isObject(value) && Object.keys(value).length === 0;
  };
  if (empty("/substrate/time/pace")) {
    out.push(
      diagnostic(
        "SNR-SPEC-002",
        "Expected a map with a single key.",
        "/substrate/time/pace",
      ),
    );
  }
  if (empty("/context/reference")) {
    out.push(
      diagnostic("SNR-SPEC-003", "Missing key `kind`.", "/context/reference"),
    );
  }
  if (spec.music !== undefined && spec.mode !== "presentation") {
    out.push(
      diagnostic(
        "SNR-SPEC-040",
        '`music` is allowed only in Presentation mode; Analysis keeps pitch unquantized (SDR-10). Set "mode": "presentation" or remove `music`.',
        "/music",
      ),
    );
  }
  if (spec.mode === undefined) {
    out.push(
      diagnostic(
        "SNR-SPEC-090",
        "The mode defaults to analysis (SDR-36).",
        "",
        "info",
      ),
    );
  }
  return out;
}

/**
 * The defaults the mock writes in for `spec_effective`, with their rules: a stand-in for the
 * app core's `apply_defaults` (whose own tests check the real values), at its pointers: the
 * pace and the reference tone are filled in whole.
 */
const DEFAULTS: readonly (readonly [string, Json, readonly string[]])[] = [
  ["/mode", "analysis", ["SDR-36"]],
  ["/context/ticks/enabled", "auto", ["SDR-16"]],
  ["/context/reference", { kind: "dynamic-extreme" }, ["SDR-17"]],
  ["/substrate/time/pace", { pointsPerSecond: 3 }, ["SDR-19"]],
];
const PITCH_DEFAULTS: readonly (readonly [string, Json, readonly string[]])[] =
  [
    ["range", { hz: [400, 1400] }, ["SDR-08"]],
    ["space", "log-frequency", ["SDR-09"]],
    ["polarity", "auto", ["SDR-12", "SDR-13", "SDR-14"]],
    ["scale/type", "linear", []],
  ];

/** A few rows of NUMISONA's concept table, as `spec_effective` lists it. */
const CONCEPTS = [
  {
    id: "depth",
    polarity: "negative",
    autoPolarity: "negative",
    flagged: false,
    rules: ["SDR-13"],
  },
  {
    id: "size",
    polarity: "avoid",
    autoPolarity: "positive",
    flagged: true,
    rules: ["SDR-14"],
  },
  {
    id: "temperature",
    polarity: "positive",
    autoPolarity: "positive",
    flagged: false,
    rules: ["SDR-12"],
  },
];

/** The validator's channel limits for the channels the tests use. */
const CHANNELS = [
  {
    channel: "pitch",
    units: ["hz", "midi", "cents"],
    plain: false,
    min: 20,
    max: 20000,
    minExclusive: false,
    integer: false,
  },
  {
    channel: "pan",
    units: [],
    plain: true,
    min: -1,
    max: 1,
    minExclusive: false,
    integer: false,
  },
];

function effective(text: string | null) {
  const base = {
    migrated: false,
    diagnostics: [],
    concepts: CONCEPTS,
    channels: CHANNELS,
    instruments: mockInstruments({}),
  };
  if (text === null) return { ...base, text: null, defaults: [] };
  let spec: Json;
  try {
    spec = JSON.parse(text) as Json;
  } catch {
    return {
      ...base,
      text: null,
      defaults: [],
      diagnostics: [
        validate(text)[0] ?? diagnostic("SNR-SPEC-001", "Invalid JSON.", null),
      ],
    };
  }
  const defaults: { pointer: string; rules: string[] }[] = [];
  const fill = (path: string, value: Json, rules: readonly string[]) => {
    if (at(spec, path) === undefined) {
      spec = applyPatch(spec, setPatch(spec, path, value));
      defaults.push({ pointer: path, rules: [...rules] });
    }
  };
  for (const [path, value, rules] of DEFAULTS) fill(path, value, rules);
  const tracks = at(spec, "/tracks");
  (Array.isArray(tracks) ? tracks : []).forEach((_, index) => {
    const pitch = `/tracks/${String(index)}/channels/pitch`;
    if (at(spec, `${pitch}/field`) === undefined) return;
    for (const [key, value, rules] of PITCH_DEFAULTS)
      fill(`${pitch}/${key}`, value, rules);
  });
  // The app core reports a spec it migrated in memory (ADR-0017); a test sets
  // `window.__SONARITHM_MOCK_MIGRATED__` to see the inspector's read-only state.
  const migrated = Reflect.get(window, "__SONARITHM_MOCK_MIGRATED__") === true;
  return {
    ...base,
    text: JSON.stringify(spec),
    defaults,
    migrated,
    instruments: mockInstruments(spec),
  };
}

/** A number a test set on `window`, or 0. */
function knob(name: string): number {
  const value: unknown = Reflect.get(window, name);
  return typeof value === "number" ? value : 0;
}

interface Edit {
  readonly label: string;
  readonly before: string | null;
  readonly after: string | null;
  /** Set for a chart-point correction: the spec text stays as it is. */
  readonly correction?: MockCorrection;
}

/** How long every Score the mock compiles is, in seconds, but an audification's. */
export const COMPILED_S = 12.5;

/** The longest Score the app core makes, in seconds: 6 hours (`SNR-COMP-021`). */
const LONGEST_S = 6 * 3600;

/** The `audify.k` of the spec's audification, `null` for its default; undefined without one. */
function audifiedAt(text: string): number | null | undefined {
  const tracks = at(JSON.parse(text) as Json, "/tracks");
  const track = (Array.isArray(tracks) ? (tracks as readonly Json[]) : []).find(
    (one) => isObject(one) && one.mark === "audify",
  );
  if (track === undefined) return undefined;
  const k = at(track, "/audify/k");
  return typeof k === "number" ? k : null;
}

/**
 * Why notes at the spec's pace, or the default 3 a second (SDR-19), one for each of `rows`,
 * are too long, as the app core says it.
 */
function tooLong(text: string, rows: number): DiagnosticInfo | null {
  const pace = at(
    JSON.parse(text) as Json,
    "/substrate/time/pace/pointsPerSecond",
  );
  // Another kind of pace, a length or seconds per unit, is not looked at here.
  const other = at(JSON.parse(text) as Json, "/substrate/time/pace");
  const rate =
    typeof pace === "number" ? pace : other === undefined ? 3 : Infinity;
  const seconds = rows / rate;
  return seconds <= LONGEST_S
    ? null
    : diagnostic(
        "SNR-COMP-021",
        `The sound would last ${(seconds / 3600).toFixed(1)} hours; the longest is 6 hours.`,
        "/substrate/time",
      );
}

/** What the app core says (terse) when an edit changes the spec's mode (B05-T06). */
const MODE_SPEECH: Readonly<Record<string, string>> = {
  analysis: "Analysis mode.",
  presentation: "Presentation mode.",
  monitoring: "Monitoring mode.",
};

/** A spec text's mode: analysis when absent; `null` without a spec object. */
function modeName(text: string | null): string | null {
  if (text === null) return null;
  try {
    const spec: unknown = JSON.parse(text);
    if (!isObject(spec)) return null;
    return typeof spec.mode === "string" ? spec.mode : "analysis";
  } catch {
    return null;
  }
}

/** The mock spec session. */
export function mockSpec({
  say,
  compiled,
  audified,
  dataset,
  failed,
  streamFields,
}: MockSession): MockSpec {
  /** `validate` against the fields of the data the spec reads. */
  const check = (checked: string): DiagnosticInfo[] => {
    if (streamSource(checked) !== null) {
      // Without rows there are no fields to miss.
      const fields = streamFields(checked);
      return validate(checked, fields ?? []).filter(
        (d) => fields !== null || d.code !== "SNR-SPEC-070",
      );
    }
    const id = datasetOf(checked);
    const open = id === null ? null : dataset(id);
    return validate(
      checked,
      open?.summary.fields.map((f) => f.name),
    );
  };
  /** The instrument warning last said. */
  let instrumentNotice = "";
  const start: unknown = Reflect.get(window, "__SONARITHM_MOCK_SPEC__");
  let text: string | null = typeof start === "string" ? start : null;
  /** Counts the changes of the spec and its compiles, as the app core does (C05-T11). */
  let generation = 0;
  /** The text of the last compile, whose findings `lint_list` gives. */
  let linted: string | null = null;
  const findings = () => {
    if (linted === null || text === null) {
      throw new IpcFailure({
        code: "SNR-APP-004",
        message:
          "There is nothing to check yet. Compile the spec first; a live stream also needs its first rows.",
        hint: null,
        pointer: null,
      });
    }
    return mockFindings(linted);
  };
  /** Every change of the session's text, so a changed mode is said as the app core does. */
  const change = (next: string | null) => {
    generation += 1;
    const before = modeName(text);
    text = next;
    const after = modeName(text);
    if (before !== null && after !== null && before !== after) {
      say(MODE_SPEECH[after] ?? after);
    }
  };
  const done: Edit[] = [];
  const undone: Edit[] = [];
  let token = 0;

  const record = (label: string, next: string): number => {
    done.push({ label, before: text, after: next });
    undone.length = 0;
    change(next);
    return ++token;
  };

  const handlers: MockHandlers = {
    spec_get: () => ({ reply: "spec" as const, text, undoToken: null }),
    spec_set: async (request) => {
      const delay = knob("__SONARITHM_MOCK_SPEC_SET_MS__");
      if (delay > 0) {
        await new Promise((resolve) => setTimeout(resolve, delay));
      }
      const syntax = syntaxError(request.args.text);
      if (syntax !== null) {
        throw new IpcFailure({
          code: syntax.code,
          message: syntax.message,
          hint: null,
          pointer: null,
        });
      }
      // As the app core: the same text again records nothing.
      if (request.args.text === text) {
        return { reply: "spec" as const, text, undoToken: null };
      }
      const undoToken = record("Set spec", request.args.text);
      return { reply: "spec" as const, text, undoToken };
    },
    // As the app core and its template (`line-overview`): two different fields the data
    // has, with numbers or dates. The refusals are the app core's own words.
    spec_quick: (request) => {
      const { dataset: id, x, y } = request.args;
      const refuse = (code: string, message: string): never => {
        throw new IpcFailure({ code, message, hint: null, pointer: null });
      };
      const open =
        dataset(id) ??
        refuse("SNR-APP-002", `No open dataset has the ID ${id}.`);
      const numeric = (name: string) =>
        ["quantitative", "temporal"].includes(
          open.summary.fields.find((f) => f.name === name)?.fieldType ?? "",
        );
      const along =
        x ??
        open.summary.fields.find((f) => f.name !== y && numeric(f.name))
          ?.name ??
        refuse(
          "SNR-APP-008",
          "template `line-overview` needs a numeric field for slot `y`, and none is left",
        );
      for (const [slot, name] of [
        ["x", along],
        ["y", y],
      ] as const) {
        if (!numeric(name) || along === y) {
          refuse(
            "SNR-APP-008",
            `slot \`${slot}\` of template \`line-overview\` cannot take field \`${name}\`: the field is of the wrong kind`,
          );
        }
      }
      const next = quickText(id, along, y, open.isFunction);
      if (next === text) {
        return { reply: "spec" as const, text, undoToken: null };
      }
      const undoToken = record("Set spec", next);
      return { reply: "spec" as const, text, undoToken };
    },
    spec_validate: (request) => {
      const failures = knob("__SONARITHM_MOCK_VALIDATE_FAILURES__");
      if (failures > 0) {
        Reflect.set(
          window,
          "__SONARITHM_MOCK_VALIDATE_FAILURES__",
          failures - 1,
        );
        throw new Error("The mock transport is down.");
      }
      const diagnostics = check(request.args.text);
      return {
        reply: "validation" as const,
        diagnostics,
        counts: counts(diagnostics),
      };
    },
    spec_apply: (request): SpecPatchResult & { reply: "spec_patch" } => {
      const document = JSON.parse(text ?? "{}") as Json;
      const refuse = (message: string) =>
        new IpcFailure({
          code: "SNR-APP-040",
          message,
          hint: null,
          pointer: null,
        });
      const { generation: wanted } = request.args;
      if (typeof wanted === "number" && wanted !== generation) {
        throw refuse(
          "The spec or its Score has changed since this edit was worked out.",
        );
      }
      for (const op of request.args.patch) {
        if (
          op.op === "test" &&
          JSON.stringify(at(document, op.path)) !== JSON.stringify(op.value)
        ) {
          throw refuse(
            `The patch does not apply: the value at ${op.path} is not the expected one.`,
          );
        }
      }
      const ops: PatchOp[] = request.args.patch.flatMap((op): PatchOp[] =>
        op.op === "add" || op.op === "replace"
          ? [{ op: "add", path: op.path, value: op.value as Json }]
          : op.op === "remove"
            ? [{ op: "remove", path: op.path }]
            : [],
      );
      const next = JSON.stringify(applyPatch(document, ops), null, 2);
      const undoToken = record(request.args.label ?? "Edit spec", next);
      const diagnostics = check(next);
      return {
        reply: "spec_patch" as const,
        undoToken,
        text: next,
        diagnostics,
        counts: counts(diagnostics),
      };
    },
    spec_effective: () => ({
      reply: "spec_effective" as const,
      ...effective(text),
    }),
    music_scales: (request) =>
      mockScales(
        JSON.parse(effective(text).text ?? "{}") as Json,
        request.args.track,
        request.args.tonic,
      ),
    compile: async (): Promise<CompileReport & { reply: "compile" }> => {
      const delay = knob("__SONARITHM_MOCK_COMPILE_MS__");
      if (delay > 0) {
        await new Promise((resolve) => setTimeout(resolve, delay));
      }
      if (text === null) {
        throw new IpcFailure({
          code: "SNR-APP-003",
          message: "The session has no spec to compile.",
          hint: null,
          pointer: null,
        });
      }
      generation += 1;
      linted = syntaxError(text) === null ? text : null;
      const diagnostics = check(text);
      if (knob("__SONARITHM_MOCK_COMPILE_ERROR__") > 0) {
        diagnostics.push(
          diagnostic(
            "SNR-SPEC-032",
            "The log scale has a value that is not above zero.",
            "/tracks/0/channels/pitch/scale",
          ),
        );
      }
      const read = datasetOf(text);
      const open = read === null ? null : dataset(read);
      const k = audifiedAt(text);
      const long =
        open === null || k !== undefined
          ? null
          : tooLong(text, open.summary.rows);
      if (long !== null) diagnostics.push(long);
      const durationS =
        read === null || k === undefined ? COMPILED_S : audified(read, k);
      // What only a compile finds, among as many notes as a real spec gets.
      const notes = knob("__SONARITHM_MOCK_COMPILE_NOTES__");
      for (let i = 1; i <= notes; i++) {
        diagnostics.push({
          severity: i === notes ? "warning" : "info",
          code: i === notes ? "SNR-APP-099" : "SNR-SPEC-080",
          rules: [],
          message:
            i === notes
              ? "Save the project to play its SoundFonts: track t plays the mallet until then."
              : `Assumed default ${String(i)}.`,
          pointer: null,
        });
      }
      // The app core says its instrument warnings itself, and again only when they change.
      const notice =
        diagnostics.find((d) => d.code === "SNR-APP-099")?.message ?? "";
      if (notice !== instrumentNotice) {
        instrumentNotice = notice;
        if (notice !== "") say(notice);
      }
      const ok = !diagnostics.some((d) => d.severity === "error");
      // A stream spec is checked against the rows received; it loads nothing, ends no
      // listening, and has no Score before the first row ("Listen live").
      const stream = streamSource(text) !== null;
      const checkedOnly = stream && streamFields(text) === null;
      if (ok && !stream) compiled(text, durationS);
      if (!ok && !stream) failed();
      return {
        reply: "compile" as const,
        ok,
        diagnostics,
        counts: counts(diagnostics),
        score:
          ok && !checkedOnly
            ? {
                durationS,
                mode: "analysis",
                specHash: "mock",
                scoreHash: "mock",
                tracks: [
                  {
                    id: "temperature",
                    instrument: "sine",
                    events: 125,
                    estimated: 0,
                  },
                ],
                engines: {},
              }
            : null,
      };
    },
    lint_list: () => ({
      reply: "lint" as const,
      findings: findings(),
      experimental:
        at(JSON.parse(text ?? "{}") as Json, "/lint/experimental") === true,
      generation,
    }),
    lint_fixes: async () => {
      const found = findings();
      const asked = generation;
      const delay = knob("__SONARITHM_MOCK_FIXES_MS__");
      if (delay > 0) {
        await new Promise((resolve) => setTimeout(resolve, delay));
      }
      if (asked !== generation) {
        throw new IpcFailure({
          code: "SNR-APP-109",
          message:
            "The spec or its Score has changed, or the fixes were asked for again.",
          hint: null,
          pointer: null,
        });
      }
      return {
        reply: "lint_fixes" as const,
        fixes:
          knob("__SONARITHM_MOCK_NO_FIX__") > 0
            ? []
            : mockFixes(text ?? "{}", found),
        generation,
      };
    },
    history_undo: () => {
      const edit = done.pop();
      if (edit !== undefined) {
        undone.push(edit);
        if (edit.correction === undefined) change(edit.before);
        else edit.correction.undo();
      }
      return {
        reply: "history" as const,
        token: edit === undefined ? null : ++token,
        label: edit?.label ?? null,
        canUndo: done.length > 0,
        canRedo: undone.length > 0,
        spec: { text, undoToken: null },
        corrections: edit?.correction?.state() ?? null,
      };
    },
    history_redo: () => {
      const edit = undone.pop();
      if (edit !== undefined) {
        done.push(edit);
        if (edit.correction === undefined) change(edit.after);
        else edit.correction.redo();
      }
      return {
        reply: "history" as const,
        token: edit === undefined ? null : ++token,
        label: edit?.label ?? null,
        canUndo: done.length > 0,
        canRedo: undone.length > 0,
        spec: { text, undoToken: null },
        corrections: edit?.correction?.state() ?? null,
      };
    },
  };
  return {
    handlers,
    text: () => text,
    set: (next) => {
      if (next === text) return { text, undoToken: null };
      done.push({ label: "Set spec", before: text, after: next });
      undone.length = 0;
      generation += 1;
      text = next;
      return { text, undoToken: ++token };
    },
    load: (next) => {
      generation += 1;
      linted = null;
      text = next;
      done.length = 0;
      undone.length = 0;
    },
    recordCorrection: (correction) => {
      done.push({
        label: correction.label,
        before: text,
        after: text,
        correction,
      });
      undone.length = 0;
      token += 1;
    },
  };
}
