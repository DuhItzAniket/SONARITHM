// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type {
  AutosaveInfo,
  DatasetSummary,
  DiagnosticInfo,
  Event,
  MockHandlers,
  ProjectSummary,
  RelinkReason,
  Request,
} from "@sonarithm/ipc";
import { IpcFailure } from "@sonarithm/ipc";

/** The session the mock project keeps: the mock host's open datasets and its spec. */
export interface MockSession {
  /** The open datasets, in the order they were opened. */
  datasets(): readonly DatasetSummary[];
  /** Replaces the open datasets, as opening a project does. */
  setDatasets(next: readonly DatasetSummary[]): void;
  spec(): string | null;
  /** Replaces the spec and forgets the history, as opening a project does. */
  loadSpec(text: string | null): void;
  emit(event: Event): void;
  say(text: string): void;
}

export interface MockProject {
  readonly handlers: MockHandlers;
  /** Called after each command: marks changes and sends `project_changed`, as Rust does. */
  after(request: Request): void;
  /** Waits as long as the test asked before a reply about recovery is given. */
  settle(request: Request): Promise<void>;
}

/** Commands that change the project when they succeed. */
const CHANGES = new Set<string>([
  "spec_set",
  "spec_apply",
  "spec_live",
  "history_undo",
  "history_redo",
  "dataset_open",
  "dataset_close",
  "chart_calibration_apply",
  "function_open",
]);

/** Those that bring the person's own data, before which the tutorial's goes. */
const OWN_DATA = new Set<string>([
  "dataset_open",
  "chart_calibration_apply",
  "function_open",
]);

/** How the project's file holds a dataset. */
type Stored = "embedded" | "linked";

const fileName = (path: string) => path.split(/[\\/]/).pop() ?? path;
const stem = (name: string) => name.replace(/\.sonarithm$/i, "");

function refuse(code: string, message: string): never {
  throw new IpcFailure({ code, message, hint: null, pointer: null });
}

/** A list a test set on `window`. */
function list(name: string): readonly unknown[] {
  const value: unknown = Reflect.get(window, name);
  return Array.isArray(value) ? (value as unknown[]) : [];
}

const SPEC = JSON.stringify(
  {
    specVersion: "0.4",
    mode: "analysis",
    data: { source: { kind: "dataset", id: "d1" } },
    tracks: [
      {
        id: "t",
        mark: "tone",
        channels: { pitch: { field: "temperature" } },
      },
    ],
  },
  null,
  2,
);

/** Projects that play a live stream, by a word in the file's name. */
const STREAMS = [
  ["live-file", { transport: "tail", path: "sensor.csv" }],
  ["live", { transport: "websocket", url: "ws://localhost:8080" }],
] as const;
/** `pace`: without it new rows have no fixed place, so the app core refuses to play it live. */
const streamSpec = (source: object, pace: boolean, window: boolean) =>
  JSON.stringify(
    {
      specVersion: "0.4",
      name: "mine",
      mode: "monitoring",
      data: {
        source: {
          kind: "stream",
          ...source,
          ...(window ? { window: { s: 30 } } : {}),
        },
      },
      substrate: {
        time: { field: "t", ...(pace ? { pace: { secondsPerUnit: 1 } } : {}) },
      },
      tracks: [
        { id: "load", mark: "tone", channels: { pitch: { field: "load" } } },
      ],
    },
    null,
    2,
  );

/** The app core's warning for linked data it could not verify, by the reason. */
const UNAVAILABLE = {
  olderBuild:
    "The linked data `sensor.csv` was linked by an older SONARITHM build and cannot be verified against the project, so it is unavailable. Choose Check and relink this file to read it again.",
  changed:
    "The linked data `sensor.csv` has changed since the project was saved, so it is unavailable. Choose Check and relink this file to read it again.",
  readDifferently:
    "The linked data `sensor.csv` has not changed, but no longer matches the project, because this version of SONARITHM reads it differently, so it is unavailable. Choose Check and relink this file to read it again.",
  unchanged: "The linked data `sensor.csv` is missing, so it is unavailable.",
} as const satisfies Record<RelinkReason, string>;

/**
 * The tutorial's data that is open. `values` are the temperatures of a round of practice.
 * `depth` is how far down the explorer is, from the dataset (0) to a month (3): only the
 * tutorial's data has levels here. Both are `null` for any other data.
 */
export const practiceData: {
  values: readonly number[] | null;
  depth: number | null;
} = { values: null, depth: null };

/**
 * A round of the tutorial's practice: warmest in month 10 for an even seed and in month 3 for
 * an odd one, with another height for each seed. The app core's own rounds are less regular.
 */
function practiceYear(seed: number): readonly number[] {
  const warmest = seed % 2 === 0 ? 10 : 3;
  return Array.from(
    { length: 12 },
    (_, i) => 20 + (seed % 10) - 2 * Math.abs(i + 1 - warmest),
  );
}

/**
 * The app core's project commands (ADR-0017 "Project state, saving and closing"), with the
 * rules the UI depends on: new data needs a choice before a plain Save, `overwrite: false`
 * never replaces a file, and `project_changed` is sent only when the summary differs.
 *
 * Tests set, before the page loads: `__SONARITHM_MOCK_RECENT__` (file names, newest
 * first), `__SONARITHM_MOCK_RECOVERY__` (autosaves) and `__SONARITHM_MOCK_EXISTING__`
 * (file names that exist). A project whose name has "missing" in it is refused, one with
 * "unavailable" has linked data that changed, one with "live" plays a stream, and `__SONARITHM_MOCK_SAVE_FAILS__` makes
 * every save fail. `__SONARITHM_MOCK_RECOVERY_DELAY__` delays the replies about recovery,
 * in milliseconds, and `__SONARITHM_MOCK_OPEN_DELAY__` the reply of `project_open`, whose
 * project is already the session's by then. `__SONARITHM_MOCK_RELINK_REASON__` is
 * why the "unavailable" data cannot be verified: "changed" (the default),
 * "readDifferently" or "unchanged" (the file was missing and is back).
 */
export function mockProject(session: MockSession): MockProject {
  const relinkReason = (): RelinkReason => {
    const reason: unknown = Reflect.get(
      window,
      "__SONARITHM_MOCK_RELINK_REASON__",
    );
    return reason === "readDifferently" || reason === "unchanged"
      ? reason
      : "changed";
  };
  const relinkRows = () => (relinkReason() === "changed" ? 4 : 3);
  let name = "Untitled";
  let file: string | null = null;
  let unsaved = false;
  /** The session is the tutorial's project as it was opened. */
  let tutorial = false;
  let embeds: boolean | null = null;
  /** How the file holds each dataset, by its ID; data new to the project has no entry. */
  const stored = new Map<string, Stored>();
  /** Data that came with the project's file: no file of its own is known for it. */
  const own = new Set<string>();
  let unavailable: { id: string; name: string } | null = null;
  let diagnostics: DiagnosticInfo[] = [];
  let recent = list("__SONARITHM_MOCK_RECENT__") as string[];
  let offers = list("__SONARITHM_MOCK_RECOVERY__") as AutosaveInfo[];

  // As the app core: a function or a chart image has no file to link to, nor has data that
  // was read from the project's own file.
  const fromFile = ({ id, name: dataName }: DatasetSummary) =>
    /\.\w+$/.test(dataName) && !dataName.endsWith(".png") && !own.has(id);
  const chosen = (dataset: DatasetSummary, embed: boolean): Stored =>
    embed || !fromFile(dataset) ? "embedded" : "linked";
  const isFunction = ({ name: dataName }: DatasetSummary) =>
    dataName.startsWith("f(x)");
  /** How the next save stores `dataset`; `null` when the user has not chosen. */
  const storage = (dataset: DatasetSummary): Stored | null =>
    isFunction(dataset)
      ? "embedded"
      : (stored.get(dataset.id) ??
        (embeds === null ? null : chosen(dataset, embeds)));

  const summary = (): ProjectSummary => {
    const datasets = session.datasets();
    return {
      name,
      fileName: file,
      unsaved,
      unsavedWork: unsaved && (file !== null || session.spec() !== null),
      embedsData: embeds,
      needsDataChoice: datasets.some((dataset) => storage(dataset) === null),
      tutorial,
      specs: ["main"],
      activeSpec: session.spec() === null ? null : "main",
      datasets: [
        ...datasets.map((dataset) => ({
          id: dataset.id,
          name: dataset.name,
          linked: storage(dataset) === "linked",
          canLink: fromFile(dataset),
          available: true,
        })),
        ...(unavailable === null
          ? []
          : [
              { ...unavailable, linked: true, canLink: true, available: false },
            ]),
      ],
      diagnostics,
    };
  };
  let sent = JSON.stringify(summary());

  const reply = () => ({ reply: "project" as const, ...summary() });

  const remember = (opened: string) => {
    recent = [opened, ...recent.filter((other) => other !== opened)];
  };

  const load = (next: {
    readonly name: string;
    readonly file: string | null;
    readonly spec: string | null;
    readonly data: DatasetSummary | null;
  }) => {
    name = next.name;
    file = next.file;
    unsaved = false;
    tutorial = false;
    practiceData.values = null;
    practiceData.depth = null;
    diagnostics = [];
    unavailable = null;
    stored.clear();
    own.clear();
    if (next.data !== null) {
      own.add(next.data.id);
      if (next.file !== null) stored.set(next.data.id, "embedded");
    }
    embeds = next.data === null || next.file === null ? null : true;
    session.setDatasets(next.data === null ? [] : [next.data]);
    session.loadSpec(next.spec);
  };

  const data = (dataName: string): DatasetSummary => ({
    id: "d1",
    name: dataName,
    rows: 3,
    fields: ["time", "temperature"].map((fieldName) => ({
      name: fieldName,
      dataType: "Float64",
      fieldType: fieldName === "time" ? "temporal" : "quantitative",
      role: null,
      unit: null,
      concept: null,
    })),
    diagnostics: [],
    chartSpec: null,
  });

  const open = (opened: string) => {
    if (opened.includes("missing")) {
      refuse(
        "SNR-APP-060",
        `\`${opened}\` cannot be opened: it does not exist or cannot be read.`,
      );
    }
    const lost = opened.includes("unavailable");
    const plays = STREAMS.find(([word]) => opened.includes(word))?.[1];
    load({
      name: stem(opened),
      file: opened,
      spec:
        plays === undefined
          ? SPEC
          : streamSpec(
              plays,
              !opened.includes("no-pace"),
              !opened.includes("no-window"),
            ),
      data: lost || plays !== undefined ? null : data("temps.csv"),
    });
    if (lost) {
      unavailable = { id: "d1", name: "sensor.csv" };
      embeds = false;
      diagnostics = [
        {
          severity: "warning",
          code: "SNR-APP-034",
          rules: [],
          message: UNAVAILABLE[relinkReason()],
          pointer: null,
        },
      ];
    }
    remember(opened);
  };

  const save = (
    target: string,
    how: (dataset: DatasetSummary) => Stored | null,
  ) => {
    if (Reflect.get(window, "__SONARITHM_MOCK_SAVE_FAILS__") === true) {
      refuse(
        "SNR-APP-022",
        "The project could not be saved: there is not enough space on the disk.",
      );
    }
    if (name === "Untitled" || (file !== null && name === stem(file))) {
      name = stem(target);
    }
    file = target;
    unsaved = false;
    tutorial = false;
    diagnostics = [];
    const next = session
      .datasets()
      .map((dataset) => [dataset.id, how(dataset) ?? "embedded"] as const);
    stored.clear();
    for (const [id, kind] of next) stored.set(id, kind);
    remember(target);
  };

  const handlers: MockHandlers = {
    project_get: reply,
    project_new: () => {
      load({ name: "Untitled", file: null, spec: null, data: null });
      return reply();
    },
    tutorial_open: ({ args }) => {
      load({
        name: "Untitled",
        file: null,
        spec: SPEC,
        data: { ...data("Made-up temperatures"), rows: 12 },
      });
      if (args.data !== "year") {
        practiceData.values = practiceYear(args.data.practice.seed);
      }
      practiceData.depth = 0;
      tutorial = true;
      return reply();
    },
    project_open: ({ args }) => {
      open(fileName(args.path));
      return reply();
    },
    project_open_recent: ({ args }) => {
      open(recent[args.index] ?? "missing.sonarithm");
      return reply();
    },
    project_recover: ({ args }) => {
      if (!offers.some(({ id }) => id === args.id)) {
        refuse("SNR-APP-060", `No autosave has the ID ${String(args.id)}.`);
      }
      load({
        name: "Untitled",
        file: null,
        spec: SPEC,
        data: data("recovered.csv"),
      });
      unsaved = true;
      offers = offers.filter(({ id }) => id !== args.id);
      return reply();
    },
    project_data_choice: ({ args }) => {
      embeds = args.embedData;
      return reply();
    },
    project_save: () => {
      if (file === null) {
        refuse("SNR-APP-030", "The project has not been saved to a file yet.");
      }
      if (summary().needsDataChoice) {
        refuse(
          "SNR-APP-101",
          "The project has data that was never saved with it: choose whether to include the data or to link to the files.",
        );
      }
      save(file, storage);
      return reply();
    },
    project_save_as: ({ args }) => {
      const target = fileName(args.path);
      if (
        !args.overwrite &&
        (target === file ||
          list("__SONARITHM_MOCK_EXISTING__").includes(target))
      ) {
        refuse("SNR-APP-023", `${target} already exists.`);
      }
      save(target, (dataset) => chosen(dataset, args.embedData));
      if (
        session.datasets().some((dataset) => !isFunction(dataset)) ||
        unavailable !== null
      ) {
        embeds = args.embedData;
      }
      return reply();
    },
    project_recent: () => ({
      reply: "recent" as const,
      projects: recent.map((recentName, index) => ({
        index,
        name: recentName,
      })),
    }),
    project_recovery: () => ({
      reply: "recovery" as const,
      autosaves: offers,
    }),
    project_discard_recovery: () => {
      offers = [];
      return { reply: "recovery" as const, autosaves: offers };
    },
    dataset_relink_check: ({ args }) => {
      if (Reflect.get(window, "__SONARITHM_MOCK_RELINK_MISSING__") === true) {
        refuse(
          "SNR-APP-034",
          "The linked data `sensor.csv` is missing, so it is unavailable.",
        );
      }
      if (unavailable?.id !== args.id) {
        refuse("SNR-APP-095", `\`${args.id}\` is available.`);
      }
      return {
        reply: "relink_check" as const,
        name: unavailable.name,
        rows: relinkRows(),
        recordedRows: 3,
        reason: relinkReason(),
      };
    },
    dataset_relink: ({ args }) => {
      if (unavailable?.id !== args.id) {
        refuse("SNR-APP-095", `\`${args.id}\` is available.`);
      }
      const dataset = {
        ...data(unavailable.name),
        id: args.id,
        rows: relinkRows(),
      };
      unavailable = null;
      stored.set(dataset.id, "linked");
      unsaved = true;
      session.setDatasets([...session.datasets(), dataset]);
      session.say(
        `${dataset.name} is relinked. Save the project to keep it, or close without saving to undo.`,
      );
      return { reply: "relinked" as const, dataset, project: summary() };
    },
  };

  return {
    handlers,
    settle: ({ command }) => {
      const delay: unknown = Reflect.get(
        window,
        "__SONARITHM_MOCK_RECOVERY_DELAY__",
      );
      const slow: unknown = Reflect.get(
        window,
        "__SONARITHM_MOCK_OPEN_DELAY__",
      );
      const wait = command.includes("recovery")
        ? delay
        : command === "project_open"
          ? slow
          : null;
      return typeof wait === "number"
        ? new Promise((resolve) => setTimeout(resolve, wait))
        : Promise.resolve();
    },
    after: ({ command }) => {
      if (CHANGES.has(command)) {
        unsaved = true;
        if (tutorial) {
          // As the app core: ADR-0017 "The tutorial".
          tutorial = false;
          if (OWN_DATA.has(command)) {
            session.setDatasets(session.datasets().slice(-1));
            session.loadSpec(null);
          } else if (command === "dataset_close") {
            session.setDatasets([]);
            session.loadSpec(null);
            unsaved = false;
          } else {
            session.say(
              "This is now a project of your own, with the tutorial's data in it. Save it to keep it.",
            );
          }
        }
      }
      const project = summary();
      const text = JSON.stringify(project);
      if (text === sent) return;
      sent = text;
      session.emit({ event: "project_changed", project });
    },
  };
}
