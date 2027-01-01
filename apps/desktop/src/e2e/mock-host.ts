// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type {
  Channel,
  CursorOrigin,
  CursorState,
  DatasetSummary,
  DiagnosticInfo,
  EffectiveSetting,
  Event,
  FunctionInfo,
  MeterFrame,
  MockHandlers,
  NavOutcome,
  Profile,
  Request,
  RequestFor,
  Settings,
  SettingsNotice,
  SettingsNoticeInfo,
  ToggleTarget,
  TransportState,
} from "@sonarithm/ipc";
import {
  createMockTransport,
  encodeView,
  EVENT_CHANNELS,
  IpcFailure,
} from "@sonarithm/ipc";
import { mockIPC } from "@tauri-apps/api/mocks";

import { mockExport } from "./mock-export.ts";
import { mockLive } from "./mock-live.ts";
import { METER_CHANNEL, meterBytes } from "./mock-meter.ts";
import { mockOutputs } from "./mock-outputs.ts";
import { mockProfiles } from "./mock-profiles.ts";
import { mockProject, practiceData } from "./mock-project.ts";
import { COMPILED_S, datasetOf, mockSpec, quickText } from "./mock-spec.ts";

/**
 * Tauri's `mockIPC` answering the host's commands from `@sonarithm/ipc`'s in-memory host,
 * so Playwright drives the real UI code, including `createTauriTransport`, in any browser
 * (testing-strategy §12). Flows add handlers here as they need them.
 *
 * Tests push app-core events with `window.__SONARITHM_MOCK__.emit(event)`: each goes to
 * the Tauri channels subscribed to its ADR-0017 channel, as the host's router does.
 */
/**
 * The mock transport: no Score until a spec is compiled, so nothing is playable at start,
 * as in the app. A test about something else says that it starts with one:
 * `window.__SONARITHM_MOCK_COMPILED__ = true` before the page loads stands for a session
 * whose user has already chosen what to hear (its spec is `__SONARITHM_MOCK_SPEC__`, else
 * Quick spec's over the start dataset).
 */
let transport: TransportState = {
  status: "stopped",
  positionS: 0,
  durationS: 0,
  speed: 1,
  loopRange: null,
  loaded: false,
  device: null,
  output: null,
  live: false,
  liveBand: null,
  liveStream: null,
  liveWaiting: false,
  xruns: 0,
  muted: false,
  excludedTracks: [],
};

function reply(next: TransportState) {
  // As the app core: a stream waits only while it is playing, for its first window.
  transport = {
    ...next,
    liveWaiting:
      next.live &&
      next.status === "playing" &&
      (next.liveWaiting || !next.loaded),
  };
  // Every change sends an anchor too (09, "Clock anchors").
  sendClock();
  return { reply: "transport" as const, ...transport };
}

/**
 * The notices about the settings, held until the page asks once (ADR-0017 "Settings
 * notices"); `null` after that, when each is an event. A test sets those of the start in
 * `window.__SONARITHM_MOCK_SETTINGS_NOTICES__`.
 */
const noticeInfo = (notice: SettingsNotice): SettingsNoticeInfo => ({
  // The message for a log, which the page never shows.
  error: {
    code: "SNR-APP-011",
    message: "SNR message for a log",
    hint: null,
    pointer: null,
  },
  notice,
});
let heldNotices: SettingsNoticeInfo[] | null = (
  (Reflect.get(window, "__SONARITHM_MOCK_SETTINGS_NOTICES__") as
    SettingsNotice[] | undefined) ?? []
).map(noticeInfo);

/** The mock settings (B01-T08): the app core's defaults. */
let settings: Settings = {
  settingsVersion: 1,
  audio: {
    device: null,
    bufferFrames: null,
    // `window.__SONARITHM_MOCK_FIRST_START__`: the quiet level of a new installation (HS-03).
    volumeDb:
      Reflect.get(window, "__SONARITHM_MOCK_FIRST_START__") === true ? -20 : 0,
    firstLevel: Reflect.get(window, "__SONARITHM_MOCK_FIRST_START__") === true,
    calibratedLatencyS: {},
  },
  // A test sets `window.__SONARITHM_MOCK_THEME__` for a theme saved before the start.
  theme:
    (Reflect.get(window, "__SONARITHM_MOCK_THEME__") as
      Settings["theme"] | undefined) ?? "system",
  verbosity: "terse",
  modalities: {
    sonification: true,
    speech: true,
    braille: false,
    visual: true,
  },
  keymap: {},
  keyboard: { singleKeyCommands: true },
  consent: { updateCheck: null },
  speech: {
    route: "screenReader",
    duckInsteadOfPause: false,
    rateWpm: 180,
    announcer:
      Reflect.get(window, "__SONARITHM_MOCK_NATIVE__") === true
        ? "native"
        : "liveRegion",
  },
  gpu: "default",
  choices: {},
  braille: { mode: "review" },
  editor: { autoComplete: false },
  // A test sets `window.__SONARITHM_MOCK_TUTORIAL__` to be offered the tutorial.
  tutorial: (Reflect.get(window, "__SONARITHM_MOCK_TUTORIAL__") as
    Settings["tutorial"] | undefined) ?? { state: "ended", step: null },
};

let announced = 0;
/** The `announce_native` calls, as JSON. */
const natives: string[] = [];

/** The effective settings: the toggles' choices over the project, the profile and the settings. */
const effective = (): EffectiveSetting[] => profiles.effective();
const modalityOn = (name: string): boolean =>
  effective().find((s) => s.key === `interaction.modalities.${name}`)?.value ===
  true;

/** The UI's texts that wait until nothing sounds. */
let afterSound: (() => void)[] = [];
/** Says them, once nothing sounds. */
function soundEnded(): void {
  const waiting = afterSound;
  afterSound = [];
  for (const send of waiting) send();
}

/** Says `text` as the app core would; `assertive` for an error. */
function say(
  text: string,
  assertive = false,
  kind: "status" | "stream" | "navigation" = "status",
  ticket: number | null = null,
): void {
  announced += 1;
  emit({
    event: "announcement",
    seq: announced,
    speech: text,
    display: text,
    class: kind,
    assertive,
    interrupt: kind === "navigation",
    selfVoiced: false,
    node: null,
    muted: false,
    ticket,
  });
}

/**
 * `modality_toggle` as the app core does it (B03-T09): flips the effective value, refuses
 * to leave no non-visual output (SNR-APP-094), and says what changed.
 */
function toggle(target: ToggleTarget) {
  const now = (key: string) =>
    effective().find((s) => s.key === `interaction.${key}`)?.value;
  if (target === "verbosity") {
    const next = now("verbosity") === "verbose" ? "terse" : "verbose";
    settings = {
      ...settings,
      choices: { ...settings.choices, verbosity: next },
    };
    say(next === "verbose" ? "Verbose announcements" : "Terse announcements");
    return { reply: "effective" as const, settings: effective() };
  }
  const on = now(`modalities.${target}`) !== true;
  // Speech that is on only because all else was off stays on when another output comes back.
  const kept =
    effective().find((s) => s.key === "interaction.modalities.speech")
      ?.layer === "default" &&
    (target === "sonification" || target === "braille");
  const after = {
    ...settings.choices,
    ...(kept ? { speech: true } : {}),
    [target]: on,
  };
  const audible = (["speech", "sonification", "braille"] as const).some(
    (m) => after[m] ?? modalityOn(m),
  );
  if (!audible) {
    say(
      "Speech, sonification and braille cannot all be off. Turn another one on first.",
      true,
    );
    throw new IpcFailure({
      code: "SNR-APP-094",
      message:
        "Speech, sonification and braille cannot all be off. Nothing was changed.",
      hint: null,
      pointer: null,
    });
  }
  settings = { ...settings, choices: after };
  if (target === "sonification") {
    transport = { ...transport, muted: !on };
  }
  // The braille line follows the modality at once, as the app core's does.
  if (cursor.row !== null) moveCursor(cursor.row, cursor.origin ?? "nav");
  const name = {
    speech: "Speech",
    sonification: "Sonification",
    braille: "Braille",
    visual: "Visual highlight",
  }[target];
  say(`${name} ${on ? "on" : "off"}`);
  return { reply: "effective" as const, settings: effective() };
}

let devices = [
  { id: "speakers", name: "Speakers", isDefault: true },
  { id: "headphones", name: "Headphones", isDefault: false },
];

/**
 * A dataset for the data table (B04-T05), when a test sets
 * `window.__SONARITHM_MOCK_DATASET__ = { rows }` before the page loads. Row `i` has time
 * `i / 10` s and a temperature; every tenth row is estimated from a chart image, with a
 * confidence. Sorting by any field reverses the order when descending, which is the order
 * these values have; the mock does not sort by value.
 */
function mockDataset(): DatasetSummary | null {
  const wanted: unknown = Reflect.get(window, "__SONARITHM_MOCK_DATASET__");
  const rows =
    typeof wanted === "object" && wanted !== null
      ? Number(Reflect.get(wanted, "rows"))
      : Number.NaN;
  if (!Number.isInteger(rows) || rows < 0) {
    return null;
  }
  const field = (name: string, unit: string) => ({
    name,
    dataType: "Float64",
    fieldType: name === "time" ? "temporal" : "quantitative",
    role: null,
    unit,
    concept: null,
  });
  // `{ rows, chart: true }`: the dataset was read from a chart, so it has points to correct
  // (C02-T11) and carries the extraction summary.
  const option = (name: string) =>
    typeof wanted === "object" &&
    wanted !== null &&
    Reflect.get(wanted, name) === true;
  const chart = option("chart");
  // `{ rows, wide: true }`: 40 fields, more than a window shows side by side.
  const sensors = option("wide")
    ? Array.from({ length: 38 }, (_, i) => field(`sensor ${String(i + 1)}`, ""))
    : [];
  return {
    id: "mock-1",
    name: "Readings",
    rows,
    chartSpec: null,
    fields: [field("time", "s"), field("temperature", "°C"), ...sensors],
    diagnostics: chart
      ? [
          {
            severity: "info",
            code: "SNR-ENG-385",
            rules: [],
            message:
              "6 points: 0 exact, 0 calibrated, 6 estimated, median confidence 0.58",
            pointer: null,
          },
        ]
      : [],
  };
}
// `let`: "Open…" and a drop replace it (C01-T13), and the table and list follow.
let dataset = mockDataset();
/** Every open dataset by its ID: opening another keeps the earlier ones, as Rust does. */
const datasets = new Map<string, DatasetSummary>();
if (dataset !== null) datasets.set(dataset.id, dataset);
/** The dataset `id` as it is now: a correction changes the shown one's rows. */
const openDataset = (id: string): DatasetSummary | null =>
  id === dataset?.id ? dataset : (datasets.get(id) ?? null);

/** Every open dataset, in the order they were opened. */
const allOpen = (): DatasetSummary[] =>
  [...datasets.keys()].flatMap((id) => openDataset(id) ?? []);
/** Refuses a dataset that is not open, as the app core does. */
function requireOpen(id: string): DatasetSummary {
  const summary = openDataset(id);
  if (summary !== null) return summary;
  throw new IpcFailure({
    code: "SNR-APP-002",
    message: `No open dataset has the ID ${id}.`,
    hint: null,
    pointer: null,
  });
}
const isChart = (summary: DatasetSummary | null) =>
  summary?.diagnostics.some((d) => d.code === "SNR-ENG-385") === true;

/** The extraction summary the mock says for an opened chart file (C01-T13). */
const OPENED_CHART_SUMMARY =
  "36 points: 0 exact, 36 calibrated, 0 estimated, median confidence 0.99";

/** `days.csv` starts on 1 January 2026, day 20454 since 1970, with a row for each day. */
const FIRST_DAY = 20_454;
const hasDays = (id: string) => openDataset(id)?.name === "days.csv";
/** The x value on row `i` of dataset `id`: the day in `days.csv`, else `i / 10` s. */
const xOn = (id: string, i: number) => (hasDays(id) ? FIRST_DAY + i : i / 10);

/** The columns of `rooms.csv`; the data layer names a column without a name by its place. */
const ROOMS = [
  ["time", null],
  ["Temp (°C)", "°C"],
  ["co2 ppm", "ppm"],
  ["2nd", null],
  ["温度", null],
  ["column_6", null],
] as const;

/**
 * `dataset_open` as the app core does it (C01-T13): a chart file (`.svg`, `.pdf`, `.html`,
 * `.pptx`, `.docx`, or a `.json` whose name has "chart" in it) opens with the extraction
 * summary, said as an announcement, and its template spec, which reads the dataset by its
 * ID (rule 9); a data file opens with neither. A name with "missing" in it is refused as
 * the app core refuses a file it cannot read, naming the file alone. `names.csv` has no
 * field with numbers, `sales.csv` has one, beside a field of text, and `rooms.csv` has the
 * column names of real files: a unit, a space, a digit first, another script and none.
 * `days.csv` has a date and a temperature for each of 12 days. `hours.csv` has a time and a
 * level for each hour of ten years: too many for notes, and right for an audification (F-324).
 */
const ROWS: Readonly<Record<string, number>> = {
  "days.csv": 12,
  "hours.csv": 87_672,
};
function openFile(path: string) {
  const name = path.split(/[\\/]/).pop() ?? path;
  if (name.includes("missing")) {
    throw new IpcFailure({
      code: "SNR-APP-060",
      message: `\`${name}\` cannot be opened: it does not exist or cannot be read.`,
      hint: null,
      pointer: null,
    });
  }
  const extension = name.toLowerCase().split(".").pop() ?? "";
  const chart =
    ["svg", "pdf", "html", "htm", "pptx", "docx"].includes(extension) ||
    (extension === "json" && name.includes("chart"));
  opened += 1;
  const id = `d${String(opened)}`;
  const field = (fieldName: string, unit: string | null) => ({
    name: fieldName,
    dataType: "Float64",
    fieldType: fieldName === "time" ? "temporal" : "quantitative",
    role: null,
    unit,
    concept: null,
  });
  const text = {
    name: "name",
    dataType: "Utf8",
    fieldType: "nominal",
    role: null,
    unit: null,
    concept: null,
  };
  const summary: DatasetSummary = {
    id,
    name,
    rows: chart ? 36 : (ROWS[name] ?? 3),
    fields: {
      "days.csv": [
        { ...field("day", null), dataType: "Date32", fieldType: "temporal" },
        field("temperature", "°C"),
      ],
      "hours.csv": [
        {
          ...field("when", null),
          dataType: "Timestamp(ms)",
          fieldType: "temporal",
        },
        field("level", null),
      ],
      "names.csv": [text],
      "sales.csv": [text, field("sales", "€")],
      // A file whose columns have types: see `typedOf`.
      "orders.parquet": [
        field("time", "s"),
        field("temperature", "°C"),
        { ...field("price", "€"), dataType: "Decimal128(22, 2)" },
        { ...field("parts", null), dataType: "List(Utf8)" },
        { ...field("took", null), dataType: "Duration(ms)" },
      ],
      "rooms.csv": ROOMS.map(([name, unit]) => field(name, unit)),
    }[name] ?? [field("time", "s"), field("temperature", "°C")],
    diagnostics: chart
      ? [
          {
            severity: "info",
            code: "SNR-ENG-385",
            rules: [],
            message: OPENED_CHART_SUMMARY,
            pointer: null,
          },
        ]
      : [],
    chartSpec: null,
  };
  dataset = summary;
  datasets.set(id, summary);
  if (!chart) return { reply: "dataset" as const, ...summary };
  say(OPENED_CHART_SUMMARY);
  const template = {
    specVersion: "0.2",
    data: { source: { kind: "dataset", id } },
    substrate: { time: { field: "time" } },
    tracks: [
      {
        id: "line",
        mark: "glide",
        channels: { pitch: { field: "temperature" } },
      },
    ],
  };
  return {
    reply: "dataset" as const,
    ...summary,
    chartSpec: JSON.stringify(template, null, 2),
  };
}
let opened = 1;

/**
 * The correction view's points (C02-T11): six estimated points of one series on the mock
 * chart image, with a dip in confidence (rows 2 to 4, the lowest-confidence stretch).
 * Edits change them as the app core would: a moved point is edited with no confidence, a
 * deleted one goes, an added one is `+e<n>`.
 */
interface MockPoint {
  id: string;
  series: string;
  x: string;
  y: number | null;
  provenance: string;
  confidence: number | null;
  lowest: boolean;
}
const mockPoints: MockPoint[] = [0.9, 0.85, 0.3, 0.25, 0.35, 0.8].map(
  (confidence, i) => ({
    id: `Series 1#${String(i)}`,
    series: "Series 1",
    x: ["Jan", "Feb", "Mar", "Apr", "May", "Jun"][i] ?? "",
    y: [10, 30, 60, 45, 80, 70][i] ?? 0,
    provenance: "cv_estimate",
    confidence,
    lowest: i >= 2 && i <= 4,
  }),
);
// `{ rows, chart: true }` with more than six rows: more of them, all certain, so that the
// table scrolls and the lowest-confidence stretch stays where it is.
for (let i = mockPoints.length; i < (dataset?.rows ?? 0); i++) {
  mockPoints.push({
    id: `Series 1#${String(i)}`,
    series: "Series 1",
    x: String(i),
    y: i,
    provenance: "cv_estimate",
    confidence: 0.95,
    lowest: false,
  });
}
const mockEdits: { id: string }[] = [];
// Edit IDs are never reused in a session, as the app core numbers them (ADR-0017).
let mockNextEdit = 1;
// How many times a page carried the image: the view asks for it on the first load only.
let mockImageSends = 0;
// How to take back each edit, newest last, for an undo from elsewhere (the history).

/**
 * Changes the chart's points with `change` and keeps the cursor on its point, as the app
 * core does (ADR-0017 "Cursor", F-246): by the point's ID; else the next point that is left,
 * else the previous one, else no cursor. A `cursor` event with no origin says so.
 */
function changePoints(change: () => void): void {
  const before = mockPoints.map((p) => p.id);
  const old = cursor.dataset === dataset?.id ? cursor.row : null;
  change();
  if (dataset !== null) dataset = { ...dataset, rows: mockPoints.length };
  emit({ event: "corrections_changed", dataset: dataset?.id ?? "d1" });
  if (old === null || before[old] === undefined) return;
  const rowOf = (id: string) => mockPoints.findIndex((p) => p.id === id);
  const id = [...before.slice(old), ...before.slice(0, old).toReversed()].find(
    (other) => rowOf(other) >= 0,
  );
  const row = id === undefined ? null : rowOf(id);
  if (id === before[old] && row === old) return;
  cursor = {
    ...cursor,
    seq: cursor.seq + 1,
    dataset: row === null ? null : cursor.dataset,
    row,
    path: row === null ? [] : cursor.path,
    origin: null,
    braille: row === null ? null : brailleOf(row),
  };
  emit({ event: "cursor", ...cursor });
}

function correctionsReply() {
  return { reply: "corrections" as const, ...correctionsState() };
}

function correctionsState() {
  return {
    dataset: dataset?.id ?? "d1",
    text: JSON.stringify({ format: "sonarithm-corrections", edits: mockEdits }),
    edits: mockEdits.length,
    notApplied: [],
    editable: true,
    undoToken: mockEdits.length,
    summary: dataset ?? {
      id: "d1",
      name: "rain.png",
      rows: mockPoints.length,
      fields: [],
      diagnostics: [],
      chartSpec: null,
    },
  };
}

/** The value on row `i`: the point's for a chart, else a made-up temperature. */
function valueOn(id: string, i: number): number {
  const practice = id === "d1" ? practiceData.values?.[i] : undefined;
  if (practice !== undefined) return practice;
  const chart = isChart(openDataset(id));
  return (chart ? mockPoints[i]?.y : null) ?? 15 + (i % 7);
}

/** The fields after the first two of a wide dataset: sensor 3 has 3000 on row 0, then 3001. */
const sensorsOf = (id: string) =>
  (openDataset(id)?.fields ?? []).flatMap(({ name }) => {
    const number = /^sensor (\d+)$/.exec(name)?.[1];
    return number === undefined
      ? []
      : [{ name, at: (i: number) => Number(number) * 1000 + i }];
  });
/**
 * The columns after the first two of `orders.parquet`: numbers with more digits than a float
 * has, and lists, which a cell does not show. The second row has neither.
 */
const typedOf = (id: string, index: readonly number[]) => {
  if (openDataset(id)?.name !== "orders.parquet") return [];
  const validity = index.map((i) => i !== 1);
  return [
    {
      name: "price",
      dataType: "number" as const,
      values: index.map((i) => (i === 0 ? "12345678901234567890.50" : "0.05")),
      validity,
    },
    {
      name: "parts",
      dataType: "notShown" as const,
      values: index.map(() => 0),
      validity,
    },
    {
      name: "took",
      dataType: "number" as const,
      values: index.map((i) => String(90 + i)),
    },
  ];
};
const dayOn = (id: string, i: number) =>
  new Date(xOn(id, i) * 86_400_000).toISOString().slice(0, 10);

/**
 * `table_find` over what {@link tablePage} shows, by the app core's rules (ADR-0017 "Finding
 * a cell"). The mock has no booleans and no missing values.
 */
function findCell({
  dataset: id,
  query,
  field,
  sort,
  from,
  backward,
}: RequestFor<"table_find">["args"]) {
  const total = requireOpen(id).rows;
  const wanted = query.text.toLowerCase();
  const number = query.number === null ? null : Number(query.number);
  const same = (value: number) =>
    number !== null && Math.abs(value - number) <= 5e-7;
  const fields = [
    hasDays(id)
      ? { name: "day", has: (i: number) => dayOn(id, i).includes(wanted) }
      : { name: "time", has: (i: number) => same(xOn(id, i)) },
    { name: "temperature", has: (i: number) => same(valueOn(id, i)) },
    ...sensorsOf(id).map(({ name, at }) => ({
      name,
      has: (i: number) => same(at(i)),
    })),
  ].map((each, i) => ({ ...each, column: i + 1 }));
  const searched = fields.filter(({ name }) => (field ?? name) === name);
  if (searched.length === 0) {
    throw new IpcFailure({
      code: "SNR-DATA-050",
      message: "The table has no such field.",
      hint: null,
      pointer: null,
    });
  }
  // A row's place in the order shown, and the row at a place, are each other's inverse.
  const flip = (row: number) =>
    sort?.descending === true ? total - 1 - row : row;
  const cells: { position: number; column: number; field: string }[] = [];
  for (let position = 0; position < total; position += 1) {
    for (const { name, has, column } of searched) {
      if (has(flip(position))) cells.push({ position, column, field: name });
    }
  }
  const start = from === null ? null : flip(from.row);
  const after = (cell: { position: number; column: number }) =>
    start === null || from === null
      ? 1
      : cell.position - start || cell.column - from.column;
  const next = backward
    ? cells.findLastIndex((cell) => start === null || after(cell) < 0)
    : cells.findIndex((cell) => after(cell) > 0);
  const at = next >= 0 ? next : backward ? cells.length - 1 : 0;
  const cell = wanted.trim() === "" ? undefined : cells[at];
  return {
    reply: "table_match" as const,
    found:
      cell === undefined
        ? null
        : {
            position: cell.position,
            field: cell.field,
            index: at + 1,
            wrapped: next < 0,
          },
    matches: cell === undefined ? 0 : cells.length,
  };
}

/** A table page of the mock dataset, encoded as the app core does (ADR-0017 §6). */
function tablePage(args: {
  readonly dataset: string;
  readonly offset: number;
  readonly limit: number;
  readonly sort: { readonly descending: boolean } | null;
}): ArrayBuffer {
  const total = openDataset(args.dataset)?.rows ?? 0;
  const count = Math.max(0, Math.min(args.limit, total - args.offset));
  const index = Array.from({ length: count }, (_, i) =>
    args.sort?.descending === true
      ? total - 1 - (args.offset + i)
      : args.offset + i,
  );
  return encodeView({
    kind: 3,
    generation: 1,
    columns: [
      {
        name: "__snr_row",
        dataType: "i64",
        values: index.map((i) => BigInt(i)),
      },
      hasDays(args.dataset)
        ? {
            name: "day",
            dataType: "utf8",
            values: index.map((i) => dayOn(args.dataset, i)),
          }
        : {
            name: "time",
            dataType: "f64",
            values: index.map((i) => xOn(args.dataset, i)),
          },
      {
        name: "temperature",
        dataType: "f64",
        values: index.map((i) => valueOn(args.dataset, i)),
      },
      ...sensorsOf(args.dataset).map(({ name, at }) => ({
        name,
        dataType: "f64" as const,
        values: index.map(at),
      })),
      ...typedOf(args.dataset, index),
      {
        name: "__snr_prov",
        dataType: "provenance",
        values: index.map((i) => (i % 10 === 9 ? 2 : 0)),
      },
      {
        name: "__snr_conf",
        dataType: "confidence",
        values: index.map(() => 0.82),
        validity: index.map((i) => i % 10 === 9),
      },
    ],
  });
}

/**
 * The one cursor as Rust would hold it (B04-T06), without a compiled Score: the path is the
 * dataset alone. Every change goes out as a `cursor` event.
 */
let cursor: CursorState = {
  seq: 0,
  dataset: null,
  row: null,
  x: null,
  node: null,
  path: [],
  excluded: [],
  origin: null,
  braille: null,
};

/**
 * The braille line as the app core would send it (B03-T10), simplified: a fake line of
 * ten cells around the row while braille is on, the caret on the row's cell.
 */
function brailleOf(row: number): CursorState["braille"] {
  // The effective modality: the toggles' choice (B) over the base setting.
  const on = settings.choices.braille ?? settings.modalities.braille;
  if (!on || dataset === null) return null;
  const sparkline = settings.braille.mode === "sparkline";
  return {
    mode: sparkline ? "sparkline" : "review",
    text: sparkline
      ? "⣀⣠⣤⣴⣶⣾⣿⣷⣦⣄"
      : `15.${String(row % 10)} °C day ${String(row + 1)}`,
    caret: sparkline ? row % 10 : 0,
    cells: settings.braille.cells ?? null,
  };
}

function moveCursor(
  row: number,
  origin: CursorOrigin,
  datasetId: string | null = dataset?.id ?? null,
): CursorState {
  cursor = {
    seq: cursor.seq + 1,
    dataset: datasetId,
    row,
    x: null,
    node: null,
    path:
      dataset === null
        ? []
        : [
            { level: "dataset", label: dataset.name },
            ...TUTORIAL_LEVELS.slice(0, practiceData.depth ?? 0).map(
              (level) => ({ level, label: "" }),
            ),
          ],
    excluded: [],
    origin,
    braille: brailleOf(row),
  };
  emit({ event: "cursor", ...cursor });
  return cursor;
}

/**
 * A plot tile of the mock dataset (B04-T06): `pxWidth` rows spread evenly over the table,
 * with the columns `row`, `x` (time) and `y` (temperature), as `view_get` sends them. It
 * thins the rows rather than computing M4, which is enough for the cursor's tests.
 */
function viewTile(
  id: string,
  pxWidth: number,
  range: { readonly start: number; readonly end: number } | null,
): ArrayBuffer {
  const total = openDataset(id)?.rows ?? 0;
  // x is row / 10, so a range of x is a range of rows (B04-T07).
  const rowAt = (x: number, round: (row: number) => number) =>
    round(hasDays(id) ? x - FIRST_DAY : x * 10);
  const first = range === null ? 0 : Math.max(0, rowAt(range.start, Math.ceil));
  const last =
    range === null
      ? total - 1
      : Math.min(total - 1, rowAt(range.end, Math.floor));
  const span = Math.max(0, last - first);
  const count = Math.min(span + 1, Math.max(1, pxWidth));
  const rows = Array.from({ length: count }, (_, i) =>
    count === 1 ? first : first + Math.round((i * span) / (count - 1)),
  );
  return encodeView({
    kind: 1,
    generation: 1,
    columns: [
      { name: "row", dataType: "i64", values: rows.map((r) => BigInt(r)) },
      { name: "x", dataType: "f64", values: rows.map((r) => xOn(id, r)) },
      { name: "y", dataType: "f64", values: rows.map((r) => valueOn(id, r)) },
    ],
  });
}

/** The dataset shown when a test gave the transport a Score without a compile (`loadScore`). */
let loadedFor: string | null = null;
let path: { readonly t: number[]; readonly x: number[] } | null = null;
/**
 * `playhead_map` for the mock's one Score: every row of its dataset in turn over the whole
 * Score, or the path a test set. No rows for another dataset than the Score's, when nothing
 * is loaded or when a stream is heard, and refused for one that is not open, as the app core
 * answers.
 */
function playheadMap(id: string): ArrayBuffer {
  const total = requireOpen(id).rows;
  const plays = id === (score === null ? loadedFor : score.dataset);
  const heard = plays && transport.loaded && !transport.live && total > 0;
  const { t, x } = heard
    ? (path ?? {
        t: [0, transport.durationS],
        x: [xOn(id, 0), xOn(id, total - 1)],
      })
    : { t: [], x: [] };
  return encodeView({
    kind: 4,
    generation: 1,
    columns: [
      { name: "t", dataType: "f64", values: t },
      { name: "x", dataType: "f64", values: x },
    ],
  });
}

/**
 * The explorer's verbs (B03-T09), simplified: the steps along a level move the row and stop
 * at the ends with a boundary; every other verb keeps the row. The app core's own tests
 * cover what each verb does; the E2E checks which verb each key sends.
 */
function navMove(verb: string): {
  row: number;
  outcome: NavOutcome;
  edge: string | null;
} {
  if (practiceData.depth !== null)
    return tutorialMove(verb, practiceData.depth);
  const total = explored().rows;
  const at = cursor.row ?? 0;
  const jump = Math.max(1, Math.round(total / 10));
  const target =
    {
      next: at + 1,
      previous: at - 1,
      jumpForward: at + jump,
      jumpBack: at - jump,
      first: 0,
      last: total - 1,
    }[verb] ?? at;
  if (target < 0 || target >= total) {
    return {
      row: at,
      outcome: "boundary",
      edge: target < 0 ? "first" : "last",
    };
  }
  return { row: target, outcome: "moved", edge: null };
}

/**
 * A verb in the tutorial's data, which has the app core's levels: the dataset, its series,
 * the one segment and the months. The other data of this host is only its rows.
 */
function tutorialMove(
  verb: string,
  depth: number,
): { row: number; outcome: NavOutcome; edge: string | null } {
  const { id, rows: total } = explored();
  const at = cursor.row ?? 0;
  const stay = (outcome: NavOutcome, edge: string | null) => ({
    row: at,
    outcome,
    edge,
  });
  if (verb === "into" || verb === "out") {
    const next = depth + (verb === "into" ? 1 : -1);
    if (next < 0) return stay("boundary", "top");
    if (next > 3) return stay("boundary", "bottom");
    practiceData.depth = next;
    return stay("moved", null);
  }
  if (verb === "maximum") {
    if (depth === 0) return stay("invalid", null);
    const values = Array.from({ length: total }, (_, i) =>
      valueOn(id ?? "", i),
    );
    practiceData.depth = 3;
    return {
      row: values.indexOf(Math.max(...values)),
      outcome: "moved",
      edge: null,
    };
  }
  if (depth < 3) return stay("boundary", "last");
  practiceData.depth = null;
  const step = navMove(verb);
  practiceData.depth = depth;
  return step;
}

/** "Go to an x value" in the tutorial's data: the nearest month. */
function tutorialMonth(x: number) {
  practiceData.depth = 3;
  const month = Math.min(12, Math.max(1, Math.round(x)));
  return { row: month - 1, outcome: "moved" as const, edge: null };
}

/** The explorer's levels in the tutorial's data, below the dataset. */
const TUTORIAL_LEVELS = ["series", "segment", "point"] as const;

/**
 * N and Shift+N on a function (C03-T08c, T-18), as the app core answers them once a
 * compiled spec asks for its critical points: the next or previous critical point with a row,
 * said as the point's text, the cursor on it at the insight level. Off the ends it stays
 * and plays E-BOUNDARY; without that analysis it is invalid ("no insights").
 */
function insightMove(direction: 1 | -1) {
  // The explored function: the data of the compiled Score, never one that is only open.
  const datasetId = score?.dataset ?? null;
  const points = (
    score?.insights === true
      ? (functions.get(datasetId ?? "")?.criticalPoints ?? [])
      : []
  )
    .flatMap((point) =>
      point.row === null ? [] : [{ row: point.row, text: point.text }],
    )
    .sort((a, b) => a.row - b.row);
  const at = cursor.row ?? -1;
  const target =
    direction === 1
      ? points.find((point) => point.row > at)
      : points.findLast((point) => point.row < at);
  const outcome: NavOutcome =
    points.length === 0
      ? "invalid"
      : target === undefined
        ? "boundary"
        : "moved";
  if (target !== undefined) say(target.text, false, "navigation");
  const moved =
    target === undefined ? cursor : moveCursor(target.row, "nav", datasetId);
  return {
    reply: "nav" as const,
    cursor:
      target === undefined
        ? moved
        : {
            ...moved,
            path: [
              ...moved.path,
              { level: "insight" as const, label: target.text },
            ],
          },
    outcome,
    edge: outcome === "boundary" ? (direction === 1 ? "last" : "first") : null,
    reason: outcome === "invalid" ? "noInsights" : null,
    included: null,
    earcon:
      outcome === "boundary"
        ? "E-BOUNDARY"
        : outcome === "invalid"
          ? "E-INVALID"
          : null,
    highlight: null,
    cue: outcome === "moved" && !transport.muted,
    announced: true,
  };
}

/** The spec commands (B05-T03). */
/** The points' values as the last compile read them, and as the last Play played them. */
let scored: (number | null)[] = [];
let played: (number | null)[] | null = null;
/**
 * What the last successful compile made, or `null`: the dataset it reads and whether it has
 * a function's critical points. Without it there is nothing to play, explore or export.
 */
let score: {
  readonly dataset: string | null;
  /** The spec's source as text: which data the sound is of. */
  readonly source: string;
  readonly insights: boolean;
} | null = null;
/** A Score of `text`, as a successful compile makes one. */
function scoreOf(text: string): NonNullable<typeof score> {
  const { analysis, data } = JSON.parse(text) as {
    analysis?: unknown;
    data?: { source?: unknown };
  };
  return {
    dataset: datasetOf(text),
    source: JSON.stringify(data?.source ?? null),
    insights: analysis !== undefined,
  };
}
const spec = mockSpec({
  say,
  streamFields: (text) => live.fieldsOf(text),
  failed: () => {
    live.end();
  },
  audified: (id, k) => audifyReadout(id, k).durationS,
  compiled: (text, durationS) => {
    live.end();
    scored = mockPoints.map((p) => p.y);
    const next = scoreOf(text);
    const sameData = score?.source === next.source;
    score = next;
    loadTransport(durationS, sameData);
  },
  dataset: (id) => {
    const summary = openDataset(id);
    return summary === null ? null : { summary, isFunction: functions.has(id) };
  },
});
/** The loop after an edit that makes the sound last `durationS`, as in the app core. */
function loopIn(durationS: number): TransportState["loopRange"] {
  const { loopRange, durationS: before } = transport;
  if (loopRange === null) return null;
  if (loopRange.startS <= 0 && loopRange.endS >= before) {
    return { startS: 0, endS: durationS };
  }
  return loopRange.endS <= durationS ? loopRange : null;
}
/**
 * As the app core: a new Score, or none (`null`), pauses playback and ends live monitoring;
 * without one the playhead goes back to the start. The sound of other data starts there too,
 * without a loop; an edit on the same data keeps both (F-327).
 */
function loadTransport(durationS: number | null, sameData = false): void {
  const loaded = durationS !== null;
  const keeps = loaded && sameData;
  transport = {
    ...transport,
    loaded,
    durationS: durationS ?? 0,
    positionS: keeps ? Math.min(transport.positionS, durationS) : 0,
    loopRange: keeps ? loopIn(durationS) : null,
    status: !keeps
      ? "stopped"
      : transport.status === "playing"
        ? "paused"
        : transport.status,
    live: false,
    liveBand: null,
    liveStream: null,
    liveWaiting: false,
  };
  sendClock();
}
/** The profiles: presets, the user's, the project's, and the layers (B05-T10). */
const profiles = mockProfiles({
  settings: () => settings,
  setSettings: (next) => {
    settings = next;
  },
  spec: () => spec.text(),
  say,
  changed: () => {
    transport = { ...transport, muted: !modalityOn("sonification") };
    if (cursor.row !== null) moveCursor(cursor.row, cursor.origin ?? "nav");
  },
  compile: () => {
    const { compile } = spec.handlers;
    if (compile === undefined) throw new Error("the mock has no compile");
    return compile({ command: "compile" });
  },
});
/** The outputs to other programs (C04-T09). */
const outputs = mockOutputs(emit);
/** The live streams, and listening to one ("Listen live"). */
const live = mockLive({
  transport: () => transport,
  change: (next) => {
    transport = { ...transport, ...next };
    sendClock();
  },
  unload: () => {
    score = null;
  },
  spec: () => spec.text(),
  setSpec: (text) => spec.set(text),
  say,
  notice: (code, message) => {
    emit({
      event: "live_notice",
      error: { code, message, hint: null, pointer: null },
    });
  },
});
/**
 * Refuses as the app core does while no Score is compiled (SNR-APP-004). While a stream is
 * listened to, Play and Stop work before its first window.
 */
function requireScore(orLive = false): void {
  if (transport.loaded || (orLive && transport.live)) return;
  throw new IpcFailure({
    code: "SNR-APP-004",
    message: "There is no compiled Score to play.",
    hint: null,
    pointer: null,
  });
}
/** Refuses what a live stream does not have (SNR-APP-102), as the app core words it. */
function refuseWhileLive(what: string): void {
  if (!transport.live) return;
  throw new IpcFailure({
    code: "SNR-APP-102",
    message: `${what} Stop listening live first.`,
    hint: null,
    pointer: null,
  });
}
const ONE_SPEED = "A live stream plays at its own speed and has no loop.";
/** Says that the explorer reads nothing while a live stream is heard; `false` when none is. */
function saysNotWhileLive(): boolean {
  if (transport.live) {
    say(
      "The explorer is not available while you listen live. Stop listening first.",
      false,
      "navigation",
    );
  }
  return transport.live;
}
/** The data of the compiled Score, which the explorer moves in (SNR-APP-090 without). */
function explored(): { readonly id: string | null; readonly rows: number } {
  if (score === null) {
    throw new IpcFailure({
      code: "SNR-APP-090",
      message: "There is nothing to explore yet. Compile the spec first.",
      hint: null,
      pointer: null,
    });
  }
  const summary =
    (score.dataset === null ? null : openDataset(score.dataset)) ?? dataset;
  return { id: summary?.id ?? null, rows: summary?.rows ?? 0 };
}
function sendClock(): void {
  emit({
    event: "clock",
    transport,
    hostTimeS: null,
    outputLatencyS: null,
    seq: 1,
  });
}
/** The export job and the save dialog (B05-T05). */
const exporting = mockExport(emit, () => {
  refuseWhileLive("The sound of a live stream cannot be exported.");
  return transport.loaded;
});
/** The project commands and their events (B05-T09). */
const project = mockProject({
  datasets: allOpen,
  setDatasets: (next) => {
    dataset = next.at(-1) ?? null;
    datasets.clear();
    for (const summary of next) datasets.set(summary.id, summary);
  },
  spec: () => spec.text(),
  loadSpec: (text) => {
    // The Score goes with the project it was made from, before the UI has the reply that
    // names the other one; its own spec is compiled when the UI asks.
    live.end();
    score = null;
    loadTransport(null);
    spec.load(text);
  },
  emit,
  say,
});
/** The steps the UI sent to the host's `close_window`, in order. */
const closing: string[] = [];

/**
 * The chart image of the calibration flow (C02-T10): a 200 by 120 line chart, axes at
 * x = 20 and y = 100. The mock fits numeric anchors with a straight line and refuses ticks
 * that do not change in one direction, as the app core does; it reads no dates or labels
 * (the app core's tests cover those).
 */
const CHART_IMAGE = `data:image/svg+xml;utf8,${encodeURIComponent(
  '<svg xmlns="http://www.w3.org/2000/svg" width="200" height="120">' +
    '<rect width="200" height="120" fill="white"/>' +
    '<path d="M20 10V100H190" fill="none" stroke="black"/>' +
    '<polyline points="20,90 60,70 100,40 140,55 180,20" fill="none" stroke="steelblue" stroke-width="2"/>' +
    "</svg>",
)}`;

interface MockAnchor {
  readonly at: readonly number[];
  readonly value: unknown;
}

/** A least-squares line through numeric anchors along `coordinate`, or a refusal. */
function mockFit(
  anchors: readonly MockAnchor[],
  coordinate: 0 | 1,
):
  | { readonly fit: (p: number) => number }
  | { readonly refused: string }
  | null {
  const points = anchors.flatMap((a) =>
    typeof a.value === "number"
      ? [[a.at[coordinate] ?? 0, a.value] as const]
      : [],
  );
  if (points.length < 2) return null;
  const sorted = [...points].sort((p, q) => p[0] - q[0]);
  const rising = sorted.every(
    (p, i) => i === 0 || p[1] >= (sorted[i - 1]?.[1] ?? 0),
  );
  const falling = sorted.every(
    (p, i) => i === 0 || p[1] <= (sorted[i - 1]?.[1] ?? 0),
  );
  if (!rising && !falling) {
    return {
      refused: "The tick values do not change in one direction along the axis.",
    };
  }
  const n = points.length;
  const mp = points.reduce((s, p) => s + p[0], 0) / n;
  const mv = points.reduce((s, p) => s + p[1], 0) / n;
  const spp = points.reduce((s, p) => s + (p[0] - mp) ** 2, 0);
  const spv = points.reduce((s, p) => s + (p[0] - mp) * (p[1] - mv), 0);
  const slope = spp === 0 ? 0 : spv / spp;
  return { fit: (p) => mv + slope * (p - mp) };
}

/**
 * The function commands (C03-T08b), simplified: an expression reads unless its brackets
 * do not balance, it ends with an operator or it has a name that is neither known nor one of
 * the variables, and every function opens with the same four critical points. The app core's own tests cover reading and sampling; the E2E checks
 * what the UI does with the replies.
 */
function checkExpression(
  expr: string,
  variables: Readonly<Record<string, number | undefined>> = {},
): {
  ok: boolean;
  canonical: string | null;
  diagnostics: {
    severity: string;
    code: string;
    rules: string[];
    message: string;
    pointer: string | null;
  }[];
  span: [number, number] | null;
} {
  const text = expr.trim().replace(/\s+/g, " ");
  // `@` stands for an error with no place (a budget or a variable count), `#` for a reply
  // with no diagnostic at all.
  if (text.includes("@")) {
    return {
      ok: false,
      canonical: null,
      diagnostics: [
        {
          severity: "error",
          code: "SNR-ENG-404",
          rules: [],
          message: "Too many variables.",
          pointer: null,
        },
      ],
      span: null,
    };
  }
  if (text.includes("#")) {
    return { ok: false, canonical: null, diagnostics: [], span: [1, 1] };
  }
  let depth = 0;
  let stop: number | null = null;
  for (let at = 0; at < expr.length; at++) {
    const char = expr.charAt(at);
    depth += char === "(" ? 1 : char === ")" ? -1 : 0;
    if (depth < 0) {
      stop = at;
      break;
    }
  }
  if (stop === null && (depth > 0 || /[-+*/^]$/.test(text))) {
    stop = expr.length;
  }
  const unknown = [...expr.matchAll(/[A-Za-z][A-Za-z0-9_]*/g)].find(
    ([name]) => !KNOWN_NAMES.has(name) && variables[name] === undefined,
  );
  if (unknown !== undefined && (stop === null || unknown.index < stop)) {
    const [name] = unknown;
    const called = expr
      .slice(unknown.index + name.length)
      .trim()
      .startsWith("(");
    return {
      ok: false,
      canonical: null,
      diagnostics: [
        {
          severity: "error",
          code: "SNR-ENG-401",
          rules: [],
          message: called
            ? `\`${name}\` is not a known function; the functions are listed in 07 CURVASONA (at character ${String(unknown.index + 1)})`
            : `\`${name}\` is not \`x\`, a constant or a declared variable; declare it in \`variables\` (at character ${String(unknown.index + 1)})`,
          pointer: null,
        },
      ],
      span: [unknown.index + 1, name.length],
    };
  }
  if (stop === null) {
    return { ok: true, canonical: text, diagnostics: [], span: null };
  }
  return {
    ok: false,
    canonical: null,
    diagnostics: [
      {
        severity: "error",
        code: "SNR-ENG-400",
        rules: [],
        // As the host words it: the place is part of the message, counted from 1.
        message: `The expression does not read here (at character ${String(stop + 1)}).`,
        pointer: null,
      },
    ],
    // Like the host's span: in characters as the message counts them, from 1.
    span: [stop + 1, 1],
  };
}

/** The names that the app core knows, as far as the tests use them. */
const KNOWN_NAMES = new Set(
  "x pi tau e sin cos tan exp ln log10 sqrt abs floor".split(" "),
);

/** The functions opened so far, by dataset ID, for `function_info`. */
const functions = new Map<string, FunctionInfo>();

/**
 * `window.__SONARITHM_MOCK_POINTS__`: how many zeros a function has besides, for a list that
 * is longer than its region.
 */
function morePoints(): FunctionInfo["criticalPoints"] {
  const more: unknown = Reflect.get(window, "__SONARITHM_MOCK_POINTS__");
  return Array.from(
    { length: typeof more === "number" ? more : 0 },
    (_, i) => ({
      kind: "zero",
      x: i + 2,
      end: null,
      y: 0,
      row: 31 + i,
      text: `zero at x = ${String(i + 2)}`,
    }),
  );
}

function openFunction(args: {
  readonly expr: string;
  readonly domain: readonly [number, number];
  readonly samples: number | null;
  readonly step: number | null;
  readonly variables: Readonly<Record<string, number | undefined>>;
}) {
  // As the app core: an expression that does not read opens nothing.
  const check = checkExpression(args.expr, args.variables);
  if (check.canonical === null) {
    throw new IpcFailure({
      code: check.diagnostics[0]?.code ?? "SNR-ENG-400",
      message: check.diagnostics[0]?.message ?? "",
      hint: null,
      pointer: null,
    });
  }
  const values = Object.entries(args.variables)
    .map(([name, value]) => `${name} = ${String(value)}`)
    .join(", ");
  const canonical =
    values === "" ? check.canonical : `${check.canonical} with ${values}`;
  const width = args.domain[1] - args.domain[0];
  const rows =
    args.step === null
      ? (args.samples ?? 1000)
      : Math.floor(width / args.step + 1e-9) + 1;
  const grid =
    args.step === null
      ? `${String(rows)} samples`
      : `a step of ${String(args.step)}`;
  const field = (name: string) => ({
    name,
    dataType: "Float64",
    fieldType: "quantitative",
    role: name === "x" ? "x" : null,
    unit: null,
    concept: null,
  });
  const [min, max] = args.domain;
  const opened = {
    reply: "function" as const,
    dataset: {
      // f1, f2, …: each function is its own dataset, as on the host.
      id: `f${String(functions.size + 1)}`,
      name: `f(x) = ${canonical}`,
      rows,
      fields: [field("x"), field("y"), field("dy")],
      diagnostics: [],
      chartSpec: null,
    },
    function: {
      canonical: check.canonical,
      summary: `f(x) = ${canonical} from x = ${String(min)} to ${String(max)}, ${grid}: 2 zeros, 1 local maximum and 1 horizontal asymptote.`,
      spoken: `2 zeros, 1 local maximum and 1 horizontal asymptote. f(x) = ${canonical} from x = ${String(min)} to ${String(max)}, ${grid}`,
      criticalPoints: [
        {
          kind: "zero",
          x: -1,
          end: null,
          y: 0,
          row: 10,
          text: "zero at x = -1",
        },
        {
          kind: "local maximum",
          x: 0,
          end: null,
          y: 1,
          row: 20,
          text: "local maximum at x = 0, y = 1",
        },
        { kind: "zero", x: 1, end: null, y: 0, row: 30, text: "zero at x = 1" },
        {
          kind: "horizontal asymptote",
          x: max,
          end: null,
          y: 0,
          row: null,
          text: "horizontal asymptote y = 0",
        },
        ...morePoints(),
      ],
    },
  };
  functions.set(opened.dataset.id, opened.function);
  datasets.set(opened.dataset.id, opened.dataset);
  return opened;
}

/**
 * The SDR-31 calculator over a series of 1000 samples at 100 Hz (10 s of data): T/k seconds
 * in the band [k/T, k·fs/2], with 461 or 462 when part or all of it is outside hearing.
 * The default k is 400, whose band, 40 Hz to 20 kHz, is all audible. `hours.csv` has a sample
 * an hour, and its default k puts the top of the band at 4 kHz, as the app core's does.
 */
function audifyReadout(id: string, wanted: number | null) {
  // Data whose rows are too far apart for a speed-up of the app's own (F-258).
  const slow: unknown = Reflect.get(window, "__SONARITHM_MOCK_SLOW_ROWS__");
  if (wanted === null && typeof slow === "string") {
    throw new IpcFailure({
      code: "SNR-ENG-463",
      message: slow,
      hint: null,
      pointer: null,
    });
  }
  const hourly = openDataset(id)?.name === "hours.csv";
  const fsHz = hourly ? 1 / 3600 : 100;
  const samples = hourly ? 87_672 : 1000;
  const seconds = samples / fsHz;
  const k = wanted ?? (hourly ? 28_800_000 : 400);
  const band: [number, number] = [k / seconds, (k * fsHz) / 2];
  const low = Math.max(band[0], 20);
  const high = Math.min(band[1], 20_000);
  const audibleHz: [number, number] | null = low < high ? [low, high] : null;
  const codes =
    audibleHz === null
      ? ["SNR-ENG-462"]
      : band[0] < 20 || band[1] > 20_000
        ? ["SNR-ENG-461"]
        : [];
  // As on the host: below 0.2 s it may be heard as a click (RFC-0007 amendment 4).
  if (audibleHz !== null && seconds / k < 0.2) codes.push("SNR-ENG-467");
  return {
    reply: "audify_readout" as const,
    k,
    fsHz,
    samples,
    series: hourly ? "level" : "y",
    durationS: seconds / k,
    bandHz: band,
    audibleHz,
    codes,
  };
}

/** The charts read from a calibrated image: closing one loses its calibration. */
const calibrated = new Set<string>();

/** The dataset a calibrated chart image opens as (C02-T10): a new one, as on the host. */
function applied() {
  opened += 1;
  const summary: DatasetSummary = {
    id: `d${String(opened)}`,
    name: "rain.png",
    rows: 36,
    fields: ["time", "temperature"].map((name) => ({
      name,
      dataType: "Float64",
      fieldType: name === "time" ? "temporal" : "quantitative",
      role: null,
      unit: null,
      concept: null,
    })),
    chartSpec: null,
    diagnostics: [
      {
        severity: "info",
        code: "SNR-ENG-385",
        rules: [],
        message:
          "36 points: 0 exact, 0 calibrated, 36 estimated, median confidence 0.82",
        pointer: null,
      },
    ],
  };
  dataset = summary;
  datasets.set(summary.id, summary);
  calibrated.add(summary.id);
  return { reply: "dataset" as const, ...summary };
}

const handlers: MockHandlers = {
  chart_points: (request) => {
    const { offset, limit } = request.args;
    const withImage = offset === 0 && request.args.image;
    if (withImage) mockImageSends += 1;
    const points = mockPoints
      .slice(offset, offset + (limit ?? 500))
      .map((p, i) => ({
        ...p,
        row: offset + i,
        // On the mock image: x from 20 to 180, y from 100 (0) up to 10 (100).
        at:
          p.y === null
            ? null
            : ([20.5 + (offset + i) * 32, 100.5 - p.y * 0.9] as [
                number,
                number,
              ]),
      }));
    return {
      reply: "chart_points" as const,
      dataset: request.args.dataset,
      total: mockPoints.length,
      offset,
      points,
      image: withImage
        ? { image: CHART_IMAGE, widthPx: 200, heightPx: 120 }
        : null,
      editable: true,
    };
  },
  // A name with "existing" in it is a file that exists: without `overwrite` it is refused
  // as the app core refuses it (SNR-APP-023, the name only).
  corrections_export: (request) => {
    const name = request.args.path.split(/[\\/]/).pop() ?? "";
    if (!request.args.overwrite && name.includes("existing")) {
      throw new IpcFailure({
        code: "SNR-APP-023",
        message: `${name} already exists.`,
        hint: null,
        pointer: null,
      });
    }
    return correctionsReply();
  },
  corrections_import: (request) => {
    return {
      reply: "corrections_import" as const,
      dataset: request.args.dataset,
      applies: ["e1", "e2"],
      conflicts: ["e3"],
      duplicates: [],
      calibrationDiffers: false,
      applied: request.args.confirm,
      state: request.args.confirm ? correctionsState() : null,
    };
  },
  chart_point_edit: (request) => {
    const { edit } = request.args;
    const id = `e${String(mockNextEdit)}`;
    // The edit's undo and redo, recorded in the one history as the app core does (C02-T11).
    let undo: () => void;
    let redo: () => void;
    if (edit.op === "add") {
      const added = {
        id: `+${id}`,
        series: edit.series,
        x: String(edit.x),
        y: edit.y,
        provenance: "user_edited",
        confidence: null,
        lowest: false,
      };
      undo = () => {
        const at = mockPoints.findIndex((p) => p.id === added.id);
        if (at >= 0) mockPoints.splice(at, 1);
      };
      redo = () => {
        mockPoints.push({ ...added });
      };
    } else {
      const at = mockPoints.findIndex((p) => p.id === edit.point);
      const found = mockPoints[at];
      if (found === undefined) {
        throw new IpcFailure({
          code: "SNR-APP-097",
          message: `The dataset has no point \`${edit.point}\`; ask for its points again.`,
          hint: null,
          pointer: null,
        });
      }
      // The value the view showed must still be the point's value (SNR-APP-098).
      if (edit.was !== found.y) {
        throw new IpcFailure({
          code: "SNR-APP-098",
          message: `Point \`${edit.point}\` has changed since it was shown; ask for its points again.`,
          hint: null,
          pointer: null,
        });
      }
      const before = { ...found };
      const after =
        edit.op === "move"
          ? {
              ...found,
              y: edit.y,
              provenance: "user_edited",
              confidence: null,
              lowest: false,
            }
          : null;
      undo = () => {
        const now = mockPoints.findIndex((p) => p.id === before.id);
        if (now >= 0) mockPoints[now] = { ...before };
        else mockPoints.splice(at, 0, { ...before });
      };
      redo = () => {
        const now = mockPoints.findIndex((p) => p.id === before.id);
        if (now < 0) return;
        if (after === null) mockPoints.splice(now, 1);
        else mockPoints[now] = { ...after };
      };
    }
    mockEdits.push({ id });
    mockNextEdit += 1;
    spec.recordCorrection({
      label: request.args.label ?? "Correct chart",
      undo: () => {
        mockEdits.pop();
        changePoints(undo);
      },
      redo: () => {
        mockEdits.push({ id });
        changePoints(redo);
      },
      state: correctionsState,
    });
    changePoints(redo);
    return correctionsReply();
  },
  chart_raster_open: (request) => {
    const name = request.args.path.split(/[\\/]/).pop() ?? "chart.png";
    return {
      reply: "raster_chart" as const,
      id: 1,
      name,
      widthPx: 200,
      heightPx: 120,
      image: CHART_IMAGE,
      plotArea: { min: [20, 10], max: [190, 100] },
    };
  },
  chart_calibration_check: (request) => {
    const { calibration, at } = request.args;
    const diagnostics: DiagnosticInfo[] = [];
    const axes = [calibration.x, calibration.y].map((axis, index) => {
      const fitted = mockFit(axis.anchors, index === 0 ? 0 : 1);
      if (fitted !== null && "refused" in fitted) {
        diagnostics.push({
          severity: "error",
          code: "SNR-ENG-322",
          rules: [],
          message: `The ${index === 0 ? "x" : "y"} axis cannot be calibrated: ${fitted.refused}`,
          pointer: null,
        });
        return null;
      }
      return fitted;
    });
    const info = (index: 0 | 1) =>
      axes[index] === null || axes[index] === undefined
        ? null
        : {
            anchors: (index === 0 ? calibration.x : calibration.y).anchors
              .length,
            residual: 0,
            confidence: 1,
          };
    const read = (index: 0 | 1) => {
      const fitted = axes[index];
      return at === null ||
        fitted === null ||
        fitted === undefined ||
        !("fit" in fitted)
        ? null
        : Math.round(fitted.fit(at[index]) * 1000) / 1000;
    };
    // Every pixel's value along each fitted axis (the mock image is 200 by 120), sent
    // with every check: the real host sends them once per fit, which the dialog handles.
    const table = (values: number[] | null) =>
      values === null ? null : { fit: values.join(","), values };
    // Every pixel's value along each fitted axis (the mock image is 200 by 120).
    const along = (index: 0 | 1, length: number) => {
      const fitted = axes[index];
      return fitted === null || fitted === undefined || !("fit" in fitted)
        ? null
        : Array.from(
            { length },
            (_, i) => Math.round(fitted.fit(i + 0.5) * 1000) / 1000,
          );
    };
    return {
      reply: "calibration_check" as const,
      diagnostics,
      x: info(0),
      y: info(1),
      valueAt: at === null ? null : { x: read(0), y: read(1) },
      values: { x: table(along(0, 200)), y: table(along(1, 120)) },
    };
  },
  // `window.__SONARITHM_MOCK_SLOW_READ__ = <ms>` delays the read, so a test can cancel it.
  chart_calibration_apply: async () => {
    const slow: unknown = Reflect.get(window, "__SONARITHM_MOCK_SLOW_READ__");
    if (typeof slow === "number") {
      await new Promise((resolve) => setTimeout(resolve, slow));
    }
    const reply = applied();
    // The app core says the summary, so the announcement history keeps it (C01-T13).
    const summary = reply.diagnostics.find((d) => d.code === "SNR-ENG-385");
    if (summary !== undefined) say(summary.message);
    return reply;
  },
  dataset_open: (request) => openFile(request.args.path),
  chart_raster_close: (request) => ({
    reply: "raster_closed" as const,
    id: request.args.id,
  }),
  ...spec.handlers,
  ...exporting.handlers,
  ...project.handlers,
  ...live.handlers,
  ...outputs.handlers,
  ...profiles.handlers,
  nav_move: (request) => {
    const verb = request.args.verb.verb;
    if (saysNotWhileLive()) {
      return {
        reply: "nav" as const,
        cursor,
        outcome: "invalid" as const,
        edge: null,
        reason: "liveMonitoring" as const,
        included: null,
        earcon: "E-INVALID",
        highlight: null,
        cue: false,
        announced: true,
      };
    }
    const { id } = explored();
    if (verb === "nextInsight" || verb === "previousInsight") {
      return insightMove(verb === "nextInsight" ? 1 : -1);
    }
    const { verb: asked } = request.args;
    const step =
      asked.verb === "goTo" &&
      "number" in asked.x &&
      practiceData.depth !== null
        ? tutorialMonth(asked.x.number)
        : navMove(verb);
    return {
      reply: "nav" as const,
      cursor: moveCursor(step.row, "nav", id),
      outcome: step.outcome,
      edge: step.edge,
      reason: null,
      included: null,
      earcon: step.outcome === "boundary" ? "E-BOUNDARY" : null,
      highlight: null,
      // Every mock move lands on a point, so it plays the cue unless sonification is off.
      cue: step.outcome === "moved" && !transport.muted,
      announced: true,
    };
  },
  nav_where: () => {
    if (!saysNotWhileLive()) explored();
    return { reply: "announce" as const, queued: true };
  },
  instrument_preview: () => ({
    reply: "instrument_preview" as const,
    ...(!modalityOn("sonification")
      ? { played: false, reason: "sonification_off" as const }
      : transport.live
        ? { played: false, reason: "live" as const }
        : transport.status === "playing"
          ? { played: false, reason: "playing" as const }
          : { played: true, reason: null }),
    diagnostics: [],
  }),
  modality_toggle: (request) => toggle(request.args.modality),
  choices_reset: () => {
    profiles.refuseSilence({ ...settings, choices: {} }, "reset");
    settings = { ...settings, choices: {} };
    transport = { ...transport, muted: !modalityOn("sonification") };
    say("Toggles reset to your profile's defaults.");
    return { reply: "effective" as const, settings: effective() };
  },
  settings_effective: () => ({
    reply: "effective" as const,
    settings: effective(),
  }),
  // A sparkline cell moves the cursor to its point, silently; the review line does not.
  braille_route: (request) => {
    const line = cursor.braille;
    if (line?.mode !== "sparkline" || cursor.row === null) {
      return { reply: "cursor" as const, ...cursor };
    }
    const row = cursor.row - line.caret + request.args.cell;
    return { reply: "cursor" as const, ...moveCursor(row, "braille") };
  },
  nav_query: () => {
    if (!saysNotWhileLive()) explored();
    return { reply: "announce" as const, queued: true };
  },
  table_find: ({ args }) => findCell(args),
  announce_repeat: () => ({ reply: "announce" as const, queued: true }),
  // A text of the UI comes back at once, except one for after the sound while data plays.
  announce: ({ args }) => {
    const send = () => {
      say(args.text, args.kind === "alert", "status", args.ticket);
    };
    if (args.kind === "afterSound" && transport.status === "playing") {
      afterSound.push(send);
    } else {
      send();
    }
    return { reply: "announce" as const, queued: true };
  },
  cursor_set: (request) => ({
    reply: "cursor" as const,
    ...moveCursor(request.args.row, request.args.origin, request.args.dataset),
  }),
  function_check: (request) => ({
    reply: "function_check" as const,
    ...checkExpression(request.args.expr, request.args.variables),
  }),
  function_open: (request) => openFunction(request.args),
  function_info: (request) => ({
    reply: "function_details" as const,
    dataset: request.args.dataset,
    function: functions.get(request.args.dataset) ?? null,
  }),
  audify_calculate: (request) =>
    audifyReadout(request.args.dataset, request.args.k),
  cursor_get: () => ({ reply: "cursor" as const, ...cursor }),
  dataset_list: () => ({
    reply: "datasets" as const,
    datasets: allOpen(),
  }),
  // As the app core: the compiled Score stays, and a cursor on the data goes.
  dataset_close: ({ args }) => {
    requireOpen(args.id);
    datasets.delete(args.id);
    functions.delete(args.id);
    if (dataset?.id === args.id) dataset = allOpen().at(-1) ?? null;
    if (cursor.dataset === args.id) {
      cursor = {
        ...cursor,
        seq: cursor.seq + 1,
        dataset: null,
        row: null,
        path: [],
        origin: null,
        braille: null,
      };
      emit({ event: "cursor", ...cursor });
    }
    return { reply: "datasets" as const, datasets: allOpen() };
  },
  corrections_get: ({ args }) => {
    const summary = requireOpen(args.dataset);
    if (isChart(summary)) {
      // The mock's corrections are the shown chart's; an image has its calibration too.
      const calibration = calibrated.has(args.dataset) ? { axes: [] } : null;
      return {
        ...correctionsReply(),
        dataset: args.dataset,
        edits: args.dataset === dataset?.id ? mockEdits.length : 0,
        text: JSON.stringify({ format: "sonarithm-corrections", calibration }),
      };
    }
    throw new IpcFailure({
      code: "SNR-APP-086",
      message: `\`${summary.name}\` was not opened from a chart.`,
      hint: null,
      pointer: null,
    });
  },
  stop_all: () => {
    // What waits is dropped, unsaid (ADR-0017 "Announcements from the UI").
    afterSound = [];
    return reply(
      transport.status === "playing"
        ? { ...transport, status: "paused" }
        : transport,
    );
  },
  settings_get: () => ({ reply: "settings" as const, ...settings }),
  settings_notices: () => {
    const notices = heldNotices ?? [];
    heldNotices = null;
    return { reply: "settings_notices" as const, notices };
  },
  settings_set: (request) => {
    profiles.refuseSilence(request.args.settings, "settings");
    // A change of the volume ends the first level, as in the app core (HS-03).
    const { audio } = request.args.settings;
    settings = {
      ...request.args.settings,
      audio: {
        ...audio,
        firstLevel:
          audio.firstLevel && audio.volumeDb === settings.audio.volumeDb,
      },
    };
    // The cursor's braille line follows the modality and mode, as the app core's does.
    if (cursor.row !== null) moveCursor(cursor.row, "nav");
    return { reply: "settings" as const, ...settings };
  },
  devices_list: () => ({
    reply: "devices" as const,
    devices: devices.map((device) => ({
      ...device,
      selected: device.id === (settings.audio.device ?? "speakers"),
    })),
  }),
  // An output that is gone is refused before anything changes, as the app core does it.
  device_select: (request) => {
    const { id } = request.args;
    if (id !== null && !devices.some((device) => device.id === id)) {
      throw new IpcFailure({
        code: "SNR-APP-006",
        message: `No output device has the ID ${id}.`,
        hint: null,
        pointer: null,
      });
    }
    settings = {
      ...settings,
      audio: { ...settings.audio, device: request.args.id },
    };
    return reply({ ...transport, device: request.args.id ?? "Speakers" });
  },
  transport_state: () => reply(transport),
  transport_play: () => {
    requireScore(true);
    played = scored;
    live.played();
    return reply({ ...transport, status: "playing", device: "Mock output" });
  },
  transport_pause: () => {
    const paused = reply(
      transport.status === "playing"
        ? { ...transport, status: "paused" }
        : transport,
    );
    soundEnded();
    return paused;
  },
  // While a stream is listened to, Stop ends that ("Listen live").
  transport_stop: (request) =>
    transport.liveStream === null
      ? reply({ ...transport, status: "stopped", positionS: 0 })
      : (live.handlers.live_stop?.({
          ...request,
          command: "live_stop",
        }) as ReturnType<typeof reply>),
  transport_set_speed: ({ args }) => {
    refuseWhileLive(ONE_SPEED);
    if (args.speed < 0.25 || args.speed > 4) {
      throw new IpcFailure({
        code: "SNR-APP-012",
        message: "The speed cannot be set.",
        hint: null,
        pointer: null,
      });
    }
    return reply({ ...transport, speed: args.speed });
  },
  transport_set_loop: (request) => {
    if (request.args.range !== null) {
      refuseWhileLive(ONE_SPEED);
      requireScore();
    }
    return reply({ ...transport, loopRange: request.args.range });
  },
  // As the app core: from the true position (which `setPosition` may have moved without
  // telling the UI), clamped to the Score.
  transport_seek_by: (request) => {
    requireScore();
    const positionS = Math.min(
      transport.durationS,
      Math.max(0, transport.positionS + request.args.deltaS),
    );
    return reply({
      ...transport,
      positionS,
      status:
        transport.status === "stopped" && positionS > 0
          ? "paused"
          : transport.status,
    });
  },
  // As the app core: at most the Score's end, and a stopped transport becomes paused.
  transport_seek: (request) => {
    requireScore();
    const positionS = Math.min(request.args.seconds, transport.durationS);
    return reply({
      ...transport,
      positionS,
      status:
        transport.status === "stopped" && positionS > 0
          ? "paused"
          : transport.status,
    });
  },
};
// The session that starts with its sound made (see `transport` above).
if (Reflect.get(window, "__SONARITHM_MOCK_COMPILED__") === true) {
  if (spec.text() === null) {
    spec.load(quickText(dataset?.id ?? "mock-1", "time", "temperature"));
  }
  score = scoreOf(spec.text() ?? "{}");
  transport = { ...transport, loaded: true, durationS: COMPILED_S };
}
const host = createMockTransport(handlers, {
  binary: {
    table_page: (request) =>
      request.command === "table_page"
        ? tablePage(request.args)
        : new ArrayBuffer(0),
    view_get: (request) =>
      request.command === "view_get"
        ? viewTile(
            request.args.dataset,
            request.args.pxWidth,
            request.args.range,
          )
        : new ArrayBuffer(0),
    playhead_map: (request) =>
      request.command === "playhead_map"
        ? playheadMap(request.args.dataset)
        : new ArrayBuffer(0),
  },
});

/** A Tauri channel as the mock receives it: its handler is readable. */
interface MockChannel {
  readonly onmessage: (event: Event | ArrayBuffer) => void;
}

const subscribers = new Map<number, { channel: Channel; to: MockChannel }>();
let nextId = 1;

// Commands a test holds back (`hold`): each request waits until the test releases it, as an
// app core that is busy answers late. Held requests are answered in the order they came.
const held = new Map<
  string,
  { until: Promise<void>; open: () => void; waiting: number }
>();
/** Waits while a test holds `command` back. */
async function whileHeld(command: string): Promise<void> {
  const hold = held.get(command);
  if (hold === undefined) return;
  hold.waiting += 1;
  await hold.until;
}
// Commands whose next requests fail (`fail`), with the error's code.
const failing = new Map<string, { code: string; times: number }>();
function failNow(command: string, message: string): void {
  const fault = failing.get(command);
  if (fault === undefined || fault.times === 0) return;
  fault.times -= 1;
  throw new IpcFailure({
    code: fault.code,
    message,
    hint: null,
    pointer: null,
  });
}

mockIPC(async (command, payload) => {
  const args = (payload ?? {}) as {
    request?: Request;
    channel?: Channel;
    onEvent?: MockChannel;
    id?: number;
  };
  switch (command) {
    case "ipc_dispatch": {
      const { request } = args;
      if (request === undefined) return null;
      await whileHeld(request.command);
      failNow(request.command, "The request failed.");
      const answer = await host.invoke(request);
      // A slow answer to `settings_get`: what it holds can be old when it arrives.
      const slow: unknown = Reflect.get(window, "__SONARITHM_MOCK_SLOW_GET__");
      if (request.command === "settings_get" && typeof slow === "number") {
        await new Promise((resolve) => setTimeout(resolve, slow));
      }
      await project.settle(request);
      project.after(request);
      return answer;
    }
    case "close_window":
      closing.push(String(Reflect.get(args, "step")));
      return null;
    case "ipc_binary": {
      if (args.request === undefined) return null;
      await whileHeld(args.request.command);
      failNow(
        args.request.command,
        // What a system's message can hold, and the UI must never show (AGENTS rule 9).
        "C:/private/readings.csv cannot be read.",
      );
      return host.binary(args.request);
    }
    case "ipc_subscribe": {
      const id = nextId++;
      if (args.channel !== undefined && args.onEvent !== undefined) {
        subscribers.set(id, { channel: args.channel, to: args.onEvent });
      }
      return id;
    }
    case "ipc_unsubscribe":
      if (args.id !== undefined) {
        subscribers.delete(args.id);
      }
      return null;
    case "plugin:dialog|open": {
      // The OS open dialog (ADR-0033's amendment): one file, never a folder or several. A
      // test sets `window.__SONARITHM_MOCK_OPEN_PATH__`, or leaves it unset to cancel.
      const options = Reflect.get(args, "options") as
        { multiple?: boolean; directory?: boolean } | undefined;
      if (options?.multiple === true || options?.directory === true) {
        throw new Error("The open dialog is for one file (ADR-0033).");
      }
      const chosen: unknown = Reflect.get(
        window,
        "__SONARITHM_MOCK_OPEN_PATH__",
      );
      return typeof chosen === "string" ? chosen : null;
    }
    case "plugin:dialog|save":
      // The OS save dialog (ADR-0033): a test sets the path, or leaves it unset to cancel.
      return exporting.savePath();
    case "announce_native": {
      // As Tauri does, an argument that is missing is refused.
      for (const name of ["assertive", "passing"]) {
        if (typeof Reflect.get(args, name) !== "boolean") {
          throw new Error(`announce_native: missing required key ${name}`);
        }
      }
      // No native route in the browser, so the announcer falls back to live regions,
      // unless a test turns the setting on to see what the host is sent.
      if (Reflect.get(window, "__SONARITHM_MOCK_NATIVE__") !== true) {
        throw new Error("No native announcer in the mock host.");
      }
      natives.push(JSON.stringify(args));
      return null;
    }
    default:
      return null;
  }
});

/** Sends an event to the Tauri channels subscribed to its channel, as the host's router does. */
function emit(event: Event): void {
  const channel = EVENT_CHANNELS[event.event];
  for (const { channel: wanted, to } of subscribers.values()) {
    if (wanted === channel) {
      to.onmessage(event);
    }
  }
}

Reflect.set(window, "__SONARITHM_MOCK__", {
  /**
   * Gives the transport a Score of `durationS` seconds, for tests of the transport alone.
   * It compiles nothing, so there is still nothing to explore. The plot's playhead takes it
   * for a Score of the dataset opened last.
   */
  loadScore(durationS: number) {
    loadedFor = dataset?.id ?? null;
    transport = { ...transport, loaded: true, durationS };
    sendClock();
  },
  emit,
  /** What was opened of the outputs to other programs, which nothing else could reach. */
  sentTo: () => outputs.opened,
  plugMidi: outputs.plug,
  blockOutput: outputs.block,
  endOutput: outputs.end,
  /** Sends a meter frame to the channel's subscribers, as the host does while it plays. */
  meter(frame: Partial<MeterFrame>) {
    const bytes = meterBytes(frame);
    for (const { channel, to } of subscribers.values()) {
      if (channel === METER_CHANNEL) to.onmessage(bytes);
    }
  },
  /** Holds back every `command` from now on, until `release` (F-246). */
  hold(command: string) {
    let open: () => void = () => undefined;
    const until = new Promise<void>((resolve) => {
      open = resolve;
    });
    held.set(command, { until, open, waiting: 0 });
  },
  /** How many `command` requests wait for `release`. */
  waiting(command: string): number {
    return held.get(command)?.waiting ?? 0;
  },
  /** Answers the held `command` requests, and later ones at once. */
  release(command: string) {
    held.get(command)?.open();
    held.delete(command);
  },
  /** Makes the next `times` requests of `command` fail with `code`. */
  fail(command: string, times = 1, code = "SNR-DATA-001") {
    failing.set(command, { code, times });
  },
  /** Takes an output device away, as pulling its cable does. */
  unplug(id: string) {
    devices = devices.filter((device) => device.id !== id);
  },
  /** Closes all data behind the UI's back, so its next close is refused. */
  forgetData() {
    datasets.clear();
    dataset = null;
  },
  /** Drops files on the window, as the host forwards a native drop (C01-T13). */
  drop(paths: string[]) {
    emit({ event: "files_dropped", paths });
  },
  /**
   * Undoes the newest history entry from outside the view, as another window's Undo would
   * (`history_undo` on the one history; a correction says so with `corrections_changed`).
   */
  undoCorrection() {
    void spec.handlers.history_undo?.({ command: "history_undo" });
  },
  /** Compiles the spec behind the UI's back, so edits worked out before are too old (C05-T11). */
  compileElsewhere() {
    void spec.handlers.compile?.({ command: "compile" });
  },
  /** Which x value plays when, from the next `playhead_map` on; `null` for an even one. */
  setPath(next: { t: number[]; x: number[] } | null) {
    path = next;
  },
  /** Something happened to the settings: an event, or held while the page has not asked. */
  settingsNotice(notice: SettingsNotice) {
    const info = noticeInfo(notice);
    if (heldNotices === null) emit({ event: "settings_notice", ...info });
    else heldNotices.push(info);
  },
  /** The points' values the last Play had: those of the last compile (F-246). */
  playedValues(): (number | null)[] | null {
    return played;
  },
  /** How many `chart_points` pages carried the image. */
  imageSends(): number {
    return mockImageSends;
  },
  /** Moves the cursor as another view would, such as the plot (B04-T06). */
  moveCursor,
  /** The cursor as the mock host holds it. */
  cursor(): CursorState {
    return cursor;
  },
  /** The x ranges of the plot's `view_get` requests, oldest first (`null` for all of x). */
  viewRanges(): ({ start: number; end: number } | null)[] {
    return host.requests.flatMap((request) =>
      request.command === "view_get" ? [request.args.range] : [],
    );
  },
  /** The commands the UI sent through `ipc_dispatch`, oldest first. */
  commands(): string[] {
    return host.requests.map((request) => request.command);
  },
  /** The table's searches, oldest first, as JSON. */
  finds(): string[] {
    return host.requests.flatMap((request) =>
      request.command === "table_find" ? [JSON.stringify(request.args)] : [],
    );
  },
  /** The questions of the explorer's `nav_query` requests, oldest first, as JSON. */
  navQueries(): string[] {
    return host.requests.flatMap((request) =>
      request.command === "nav_query"
        ? [JSON.stringify(request.args.query)]
        : [],
    );
  },
  /** The verbs of the explorer's `nav_move` requests, oldest first, as JSON. */
  navVerbs(): string[] {
    return host.requests.flatMap((request) =>
      request.command === "nav_move" ? [JSON.stringify(request.args.verb)] : [],
    );
  },
  /** The args of the UI's `cursor_set` requests, oldest first, as JSON. */
  cursorSets(): string[] {
    return host.requests.flatMap((request) =>
      request.command === "cursor_set" ? [JSON.stringify(request.args)] : [],
    );
  },
  /** What the explorer's `modality_toggle` requests flipped, oldest first. */
  toggles(): string[] {
    return host.requests.flatMap((request) =>
      request.command === "modality_toggle" ? [request.args.modality] : [],
    );
  },
  /** The user's profile `id`, a preset, or the project's; `null` if there is none. */
  profile(id: string): Profile | null {
    return profiles.get(id);
  },
  /** What was exported to `path`; `null` if nothing was. */
  exportedProfile(path: string): Profile | null {
    return profiles.exported.get(path) ?? null;
  },
  /** The transport as the mock host holds it. */
  transport(): TransportState {
    return transport;
  },
  /**
   * Moves the playhead without telling the UI, as playback does between clock anchors
   * (B06-T06 review).
   */
  setPosition(positionS: number) {
    transport = { ...transport, positionS };
  },
  /** Makes every stream control fail (`true`) or work again (B06-T06 review). */
  failStreams(on: boolean) {
    live.fail(on);
  },
  /** What happens to the streams outside the app (`LiveWorld`). */
  arrive: live.arrive,
  silence: live.silence,
  lose: live.lose,
  breakWindow: live.breakWindow,
  leaveRange: live.leaveRange,
  fallBehind: live.fallBehind,
  /** The settings as the UI last saved them. */
  settings(): Settings {
    return settings;
  },
  /** Changes settings as another part of the app would, without the UI's dialog. */
  changeSettings(part: Partial<Settings>) {
    settings = { ...settings, ...part };
  },
  /** Asks the UI to close the window, as the close button does (B05-T09). */
  requestClose() {
    emit({ event: "close_requested" });
  },
  /** The `announce_native` calls, oldest first, as JSON. */
  natives(): string[] {
    return [...natives];
  },
  /** What the UI answered: `asking`, then `close` when the window may close. */
  closing(): string[] {
    return [...closing];
  },
  /** The session's spec text (B05-T03). */
  specText(): string | null {
    return spec.text();
  },
});
