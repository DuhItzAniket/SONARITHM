// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Client } from "@sonarithm/ipc";
import { invoke } from "@tauri-apps/api/core";

import type { ProjectPort } from "./flow.ts";

/** The project flow's port over the app core's commands (ADR-0017). */
export function projectPort(client: Client): ProjectPort {
  return {
    current: () => client.call({ command: "project_get" }),
    create: () => client.call({ command: "project_new" }),
    open: (path) => client.call({ command: "project_open", args: { path } }),
    openRecent: (index) =>
      client.call({ command: "project_open_recent", args: { index } }),
    tutorial: () =>
      client.call({ command: "tutorial_open", args: { data: "year" } }),
    recover: (id) => client.call({ command: "project_recover", args: { id } }),
    chooseData: (embed) =>
      client.call({
        command: "project_data_choice",
        args: { embedData: embed },
      }),
    save: () => client.call({ command: "project_save" }),
    saveAs: (path, { embed, overwrite }) =>
      client.call({
        command: "project_save_as",
        args: { path, embedData: embed, overwrite },
      }),
  };
}

/**
 * The host's answer to `close_requested` (`src-tauri/src/close.rs`): `asking` at once, so
 * the host knows that the page is alive and lets the user think, then `close` when the
 * window may close.
 */
export async function closeWindow(step: "asking" | "close"): Promise<void> {
  await invoke("close_window", { step });
}
