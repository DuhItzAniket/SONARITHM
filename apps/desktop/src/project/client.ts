// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Client } from "@sonarithm/ipc";
import { invoke } from "@tauri-apps/api/core";

import type { ProjectPort } from "./flow.ts";
import { callProject } from "./wire.ts";

/** The project flow's port over the app core's commands (ADR-0017). */
export function projectPort(client: Client): ProjectPort {
  return {
    current: () => callProject(client, { command: "project_get" }),
    create: () => callProject(client, { command: "project_new" }),
    open: (path) =>
      callProject(client, { command: "project_open", args: { path } }),
    openRecent: (index) =>
      callProject(client, { command: "project_open_recent", args: { index } }),
    recover: (id) =>
      callProject(client, { command: "project_recover", args: { id } }),
    chooseData: (embed) =>
      callProject(client, {
        command: "project_data_choice",
        args: { embedData: embed },
      }),
    save: () => callProject(client, { command: "project_save" }),
    saveAs: (path, { embed, overwrite }) =>
      callProject(client, {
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
