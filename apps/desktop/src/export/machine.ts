// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { ExportResult, IpcError, JobInfo } from "@sonarithm/ipc";
import { assign, setup } from "xstate";

/** The audio formats the export writes (06 §7); MIDI joins with C04. */
export type ExportFormat = "wav" | "flac";

/** What the user set in the dialog. */
export interface ExportOptions {
  readonly format: ExportFormat;
  /** The sample rate in hertz, or `null` for the spec's. */
  readonly sampleRate: number | null;
  /** Whether to write the WebVTT cue sidecar (A11Y-24). */
  readonly cues: boolean;
  /** Whether to keep the rendered level instead of normalizing loudness. */
  readonly preserveLevel: boolean;
}

/** The file the user chose: the path for the app core, the name for everything shown. */
export interface ChosenFile {
  readonly path: string;
  readonly name: string;
  /**
   * Whether the UI added the extension: the save dialog then asked about another name, so
   * the app core is told not to replace an existing file (ADR-0033).
   */
  readonly appended: boolean;
}

/** The app core's code for an export file that exists and was not to be replaced. */
export const EXPORT_EXISTS = "SNR-APP-023";

export interface ExportContext {
  readonly options: ExportOptions;
  readonly file: ChosenFile | null;
  /** The running job's ID; events of other jobs are ignored. */
  readonly job: number | null;
  /** Done so far, 0 to 1. */
  readonly progress: number;
  readonly result: ExportResult | null;
  readonly error: IpcError | null;
}

export type ExportEvent =
  | { readonly type: "choose" }
  | { readonly type: "chosen"; readonly file: ChosenFile }
  | { readonly type: "dismissed" }
  | { readonly type: "options"; readonly options: Partial<ExportOptions> }
  | { readonly type: "export" }
  | { readonly type: "started"; readonly job: number }
  | { readonly type: "refused"; readonly error: IpcError }
  | {
      readonly type: "progress";
      readonly job: number;
      readonly progress: number;
    }
  | { readonly type: "done"; readonly job: JobInfo }
  | { readonly type: "cancel" }
  | { readonly type: "again" }
  /** The user confirmed replacing the existing file. */
  | { readonly type: "replace" }
  /** The user kept the existing file. */
  | { readonly type: "keep" };

export const DEFAULT_OPTIONS: ExportOptions = {
  format: "wav",
  sampleRate: null,
  cues: true,
  preserveLevel: false,
};

const own = ({
  context,
  event,
}: {
  context: ExportContext;
  event: ExportEvent;
}) =>
  (event.type === "progress" && event.job === context.job) ||
  (event.type === "done" && event.job.id === context.job);

/**
 * The `export` machine (09 §3, B05-T05): the dialog's state and a mirror of the export job,
 * which the app core owns. It moves past `starting` only on the app core's reply and on the
 * `jobs` channel's events for its own job, and it sends nothing itself: the dialog sends
 * `export_render` and `job_cancel` when the user asks.
 *
 * `idle` (no file) → `choosing` (the save dialog) → `ready` → `starting` → `running` →
 * `finished` | `failed` | `cancelling` → `cancelled`. A dismissed save dialog goes back to
 * where it was, with nothing lost. When the app core refuses to replace an existing file
 * (`SNR-APP-023`), `starting` → `confirming`, which asks: `replace` starts again, allowed to
 * replace it, and `keep` goes back to `ready`.
 */
export const exportMachine = setup({
  types: {
    context: {} as ExportContext,
    events: {} as ExportEvent,
  },
  guards: {
    own,
    hasFile: ({ context }) => context.file !== null,
    finishedJob: ({ event }) =>
      event.type === "done" && event.job.state === "finished",
    cancelledJob: ({ event }) =>
      event.type === "done" && event.job.state === "cancelled",
  },
  actions: {
    setOptions: assign(({ context, event }) => {
      if (event.type !== "options") return {};
      const options = { ...context.options, ...event.options };
      // A new format needs a file with its extension: choose again.
      const file =
        options.format === context.options.format ? context.file : null;
      return { options, file };
    }),
    progress: assign(({ event }) =>
      event.type === "progress" ? { progress: event.progress } : {},
    ),
    settle: assign(({ event }) =>
      event.type === "done"
        ? { result: event.job.export, error: event.job.error, progress: 1 }
        : {},
    ),
  },
}).createMachine({
  id: "export",
  context: {
    options: DEFAULT_OPTIONS,
    file: null,
    job: null,
    progress: 0,
    result: null,
    error: null,
  },
  initial: "idle",
  states: {
    idle: {
      on: {
        choose: "choosing",
        options: { actions: "setOptions" },
      },
    },
    choosing: {
      on: {
        chosen: {
          target: "ready",
          actions: assign({ file: ({ event }) => event.file }),
        },
        dismissed: [{ guard: "hasFile", target: "ready" }, { target: "idle" }],
      },
    },
    ready: {
      always: { guard: ({ context }) => context.file === null, target: "idle" },
      on: {
        choose: "choosing",
        options: { actions: "setOptions" },
        export: {
          target: "starting",
          actions: assign({
            result: null,
            error: null,
            progress: 0,
            job: null,
          }),
        },
      },
    },
    starting: {
      on: {
        started: {
          target: "running",
          actions: assign({ job: ({ event }) => event.job }),
        },
        refused: [
          {
            guard: ({ event }) => event.error.code === EXPORT_EXISTS,
            target: "confirming",
          },
          {
            target: "failed",
            actions: assign({ error: ({ event }) => event.error }),
          },
        ],
      },
    },
    confirming: {
      on: {
        replace: "starting",
        keep: "ready",
      },
    },
    running: {
      on: {
        progress: { guard: "own", actions: "progress" },
        done: [
          {
            guard: ({ context, event }) =>
              own({ context, event }) && event.job.state === "finished",
            target: "finished",
            actions: "settle",
          },
          {
            guard: ({ context, event }) =>
              own({ context, event }) && event.job.state === "cancelled",
            target: "cancelled",
            actions: "settle",
          },
          { guard: "own", target: "failed", actions: "settle" },
        ],
        cancel: "cancelling",
      },
    },
    cancelling: {
      on: {
        progress: { guard: "own", actions: "progress" },
        // A job can finish before the cancel reaches it: then its result stands.
        done: [
          {
            guard: ({ context, event }) =>
              own({ context, event }) && event.job.state === "finished",
            target: "finished",
            actions: "settle",
          },
          {
            guard: ({ context, event }) =>
              own({ context, event }) && event.job.state === "failed",
            target: "failed",
            actions: "settle",
          },
          { guard: "own", target: "cancelled", actions: "settle" },
        ],
      },
    },
    finished: { on: { again: "ready", choose: "choosing" } },
    failed: { on: { again: "ready", choose: "choosing" } },
    cancelled: { on: { again: "ready", choose: "choosing" } },
  },
});
