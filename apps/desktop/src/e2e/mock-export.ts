// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Event, JobInfo, MockHandlers } from "@sonarithm/ipc";
import { IpcFailure } from "@sonarithm/ipc";

/**
 * The export of the mock host (B05-T05): `export_render` checks the extension as the app
 * core does (`SNR-APP-021`), then the job reports progress and finishes on the `jobs`
 * channel. A test controls it before the page loads:
 * - `__SONARITHM_MOCK_SAVE__`: the path the save dialog returns, or unset for a cancel;
 * - `__SONARITHM_MOCK_EXPORT__`: `"hold"` keeps the job running until cancelled, `"fail"`
 *   ends it with an error;
 * - `__SONARITHM_MOCK_EXPORT_WARNINGS__`: the messages the render warns with, none when unset;
 * - `__SONARITHM_MOCK_EXISTING__`: file names that exist, which an export with
 *   `overwrite: false` may not replace (`SNR-APP-023`, as the app core).
 */
export interface MockExport {
  readonly handlers: MockHandlers;
  /** The answer to the dialog plugin's `save`. */
  savePath(): string | null;
}

const fileName = (path: string) => path.split(/[\\/]/).pop() ?? path;

export function mockExport(
  emit: (event: Event) => void,
  /** Whether a Score is compiled: without one there is nothing to export. */
  loaded: () => boolean,
): MockExport {
  let nextId = 1;
  const cancelled = new Set<number>();
  const mode = (): unknown => Reflect.get(window, "__SONARITHM_MOCK_EXPORT__");

  const warned = (): string[] => {
    const messages: unknown = Reflect.get(
      window,
      "__SONARITHM_MOCK_EXPORT_WARNINGS__",
    );
    return Array.isArray(messages) ? messages.map(String) : [];
  };

  const info = (id: number, state: JobInfo["state"], path: string): JobInfo => {
    const name = fileName(path);
    const stem = name.replace(/\.(wav|flac)$/i, "");
    return {
      id,
      kind: "export",
      state,
      progress: state === "finished" ? 1 : 0,
      export:
        state === "finished"
          ? {
              audio: name,
              manifest: `${stem}.render.json`,
              cues: `${stem}.cues.vtt`,
              durationS: 91.2,
              sampleRate: 48000,
              integratedLufs: -16.1,
              truePeakDbtp: -1.2,
              diagnostics: warned().map((message) => ({
                severity: "warning",
                code: "SNR-ENG-525",
                rules: [],
                message,
                pointer: "/instruments/piano",
              })),
            }
          : null,
      error:
        state === "failed"
          ? {
              code: "SNR-APP-022",
              message:
                "Could not write temps.wav: the disk is full. Free some space and export again.",
              hint: null,
              pointer: null,
            }
          : null,
    };
  };

  return {
    savePath: () => {
      const path: unknown = Reflect.get(window, "__SONARITHM_MOCK_SAVE__");
      return typeof path === "string" ? path : null;
    },
    handlers: {
      export_render: (request) => {
        const { path } = request.args.options;
        if (!loaded()) {
          throw new IpcFailure({
            code: "SNR-APP-004",
            message: "There is no compiled Score to export.",
            hint: null,
            pointer: null,
          });
        }
        if (!/\.(wav|flac)$/i.test(path)) {
          throw new IpcFailure({
            code: "SNR-APP-021",
            message: `Cannot export to ${fileName(path)}: the file must end in .wav or .flac.`,
            hint: null,
            pointer: null,
          });
        }
        const existing: unknown = Reflect.get(
          window,
          "__SONARITHM_MOCK_EXISTING__",
        );
        if (
          !request.args.options.overwrite &&
          Array.isArray(existing) &&
          existing.includes(fileName(path))
        ) {
          throw new IpcFailure({
            code: "SNR-APP-023",
            message: `${fileName(path)} already exists.`,
            hint: null,
            pointer: null,
          });
        }
        const id = nextId++;
        setTimeout(() => {
          emit({ event: "job_progress", id, progress: 0.4 });
        }, 150);
        if (mode() !== "hold") {
          setTimeout(() => {
            if (cancelled.has(id)) return;
            const state = mode() === "fail" ? "failed" : "finished";
            emit({ event: "job_done", ...info(id, state, path) });
          }, 400);
        }
        return { reply: "job" as const, ...info(id, "queued", path) };
      },
      job_cancel: (request) => {
        const { id } = request.args;
        cancelled.add(id);
        setTimeout(() => {
          emit({ event: "job_done", ...info(id, "cancelled", "temps.wav") });
        }, 50);
        return { reply: "job" as const, ...info(id, "running", "temps.wav") };
      },
    },
  };
}
