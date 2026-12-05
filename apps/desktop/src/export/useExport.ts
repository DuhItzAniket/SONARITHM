// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Client, IpcError } from "@sonarithm/ipc";
import { IpcFailure } from "@sonarithm/ipc";
import { save } from "@tauri-apps/plugin-dialog";
import { useCallback, useEffect, useRef, useState } from "react";
import type { Actor, SnapshotFrom } from "xstate";
import { createActor } from "xstate";

import type { ChosenFile, ExportFormat, ExportOptions } from "./machine.ts";
import { exportMachine } from "./machine.ts";

export type ExportSnapshot = SnapshotFrom<typeof exportMachine>;

function ipcError(error: unknown): IpcError {
  if (error instanceof IpcFailure) {
    const { code, message, hint, pointer } = error;
    return { code, message, hint, pointer };
  }
  return {
    code: "SNR-APP-009",
    message: error instanceof Error ? error.message : String(error),
    hint: null,
    pointer: null,
  };
}

/** The file name of a path the save dialog returned; only this is shown (rule 9). */
export function fileName(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}

/**
 * Asks the OS save dialog for the export's file (ADR-0033: `dialog:allow-save` only). The
 * path goes straight to `export_render`, which checks it; a cancelled dialog gives `null`.
 */
export async function chooseFile(
  format: ExportFormat,
  title: string,
  suggested: string,
): Promise<ChosenFile | null> {
  const chosen = await save({
    title,
    defaultPath: `${suggested}.${format}`,
    filters: [{ name: format.toUpperCase(), extensions: [format] }],
  });
  if (chosen === null) return null;
  // A name typed without the extension gets it here; the save dialog then asked about the
  // name without it, so the app core must not replace a file of the full name unasked.
  const appended = !chosen.toLowerCase().endsWith(`.${format}`);
  const path = appended ? `${chosen}.${format}` : chosen;
  return { path, name: fileName(path), appended };
}

/**
 * The name the save dialog suggests for a dataset: its name without a file extension
 * (`rain.csv` → `rain`), so the export is `rain.wav`, not `rain.csv.wav`.
 */
export function suggestedStem(dataset: string): string {
  const stem = dataset.replace(/\.[A-Za-z0-9]{1,5}$/, "");
  return stem === "" ? dataset : stem;
}

/** What the export dialog reads and does. */
export interface ExportView {
  readonly snapshot: ExportSnapshot | null;
  /** Opens the save dialog. */
  readonly choose: (title: string, suggested: string) => void;
  readonly setOptions: (options: Partial<ExportOptions>) => void;
  /** Starts the export (`export_render`); after a finished one, the same file again. */
  readonly start: () => void;
  /** Replaces the existing file the app core refused to replace unasked. */
  readonly replace: () => void;
  /** Keeps the existing file: back to the form. */
  readonly keep: () => void;
  /** Asks the app core to cancel the job (`job_cancel`). */
  readonly cancel: () => void;
}

/**
 * The export machine for one connection (B05-T05): it follows the `jobs` channel for its own
 * job, and sends `export_render` and `job_cancel` only when the user asks.
 */
export function useExport(client: Client | null): ExportView {
  const actor = useRef<Actor<typeof exportMachine> | null>(null);
  const [snapshot, setSnapshot] = useState<ExportSnapshot | null>(null);

  useEffect(() => {
    if (client === null) return;
    const running = createActor(exportMachine);
    const subscription = running.subscribe(setSnapshot);
    running.start();
    actor.current = running;
    const stopJobs = client.subscribe("jobs", (event) => {
      if (event.event === "job_progress") {
        running.send({
          type: "progress",
          job: event.id,
          progress: event.progress,
        });
      } else if (event.event === "job_done") {
        running.send({ type: "done", job: event });
      }
    });
    return () => {
      stopJobs();
      subscription.unsubscribe();
      running.stop();
      actor.current = null;
    };
  }, [client]);

  const choose = useCallback((title: string, suggested: string) => {
    const running = actor.current;
    if (running === null) return;
    running.send({ type: "choose" });
    const { format } = running.getSnapshot().context.options;
    chooseFile(format, title, suggested).then(
      (file) => {
        running.send(
          file === null ? { type: "dismissed" } : { type: "chosen", file },
        );
      },
      () => {
        running.send({ type: "dismissed" });
      },
    );
  }, []);

  /** Sends `export_render` for the machine's file; it is in `starting`. */
  const render = useCallback(
    (overwrite: boolean) => {
      const running = actor.current;
      if (running === null || client === null) return;
      const { file, options } = running.getSnapshot().context;
      if (file === null) return;
      client
        .call({
          command: "export_render",
          args: {
            options: {
              path: file.path,
              ...(options.sampleRate === null
                ? {}
                : { sampleRate: options.sampleRate }),
              cues: options.cues,
              preserveLevel: options.preserveLevel,
              overwrite,
            },
          },
        })
        .then(
          (job) => {
            running.send({ type: "started", job: job.id });
            // A job that ended before its events reached us still settles the machine.
            if (job.state !== "queued" && job.state !== "running") {
              running.send({ type: "done", job });
            }
          },
          (error: unknown) => {
            running.send({ type: "refused", error: ipcError(error) });
          },
        );
    },
    [client],
  );

  const start = useCallback(() => {
    const running = actor.current;
    if (running === null) return;
    const snapshot = running.getSnapshot();
    const { file } = snapshot.context;
    if (file === null) return;
    // After a finished, failed or cancelled export, Export runs again with the same file.
    if (
      snapshot.matches("finished") ||
      snapshot.matches("failed") ||
      snapshot.matches("cancelled")
    ) {
      running.send({ type: "again" });
    }
    if (!running.getSnapshot().matches("ready")) return;
    running.send({ type: "export" });
    render(!file.appended);
  }, [render]);

  const replace = useCallback(() => {
    const running = actor.current;
    if (!running?.getSnapshot().matches("confirming")) return;
    running.send({ type: "replace" });
    render(true);
  }, [render]);

  const cancel = useCallback(() => {
    const running = actor.current;
    const id = running?.getSnapshot().context.job ?? null;
    if (running === null || id === null || client === null) return;
    running.send({ type: "cancel" });
    void client
      .call({ command: "job_cancel", args: { id } })
      .catch(() => undefined);
  }, [client]);

  return {
    snapshot,
    choose,
    setOptions: useCallback((options) => {
      actor.current?.send({ type: "options", options });
    }, []),
    start,
    replace,
    keep: useCallback(() => {
      actor.current?.send({ type: "keep" });
    }, []),
    cancel,
  };
}
