// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

/**
 * The part of the protocol that `cargo xtask codegen` has not generated yet: ADR-0017
 * "Project state, saving and closing". **Temporary.** Once `protocol.ts` has
 * `project_get`, `test/project-wire.test.ts` fails: delete this file then and import these
 * names from `@sonarithm/ipc`.
 */
import type {
  Client,
  Event,
  ProjectDatasetInfo,
  ProjectSummary as Generated,
} from "@sonarithm/ipc";
import { EVENT_CHANNELS, REPLY_KINDS } from "@sonarithm/ipc";

/** A dataset of the project, with what the amendment adds. */
export type ProjectDataset = ProjectDatasetInfo & {
  /** Whether it came from a file a project can link. */
  readonly canLink: boolean;
};

/** The project as the app core describes it, with what the amendment adds. */
export type ProjectSummary = Omit<Generated, "datasets"> & {
  readonly datasets: ProjectDataset[];
  /** Whether closing or replacing the project now loses something the user made. */
  readonly unsavedWork: boolean;
  /** What a save does with new data: copy it, link it, or nothing chosen yet. */
  readonly embedsData: boolean | null;
  /** Whether a save must ask first: there is new data and no choice. */
  readonly needsDataChoice: boolean;
};

/** The commands that reply with the project. */
export type ProjectRequest =
  | { readonly command: "project_get" | "project_new" | "project_save" }
  | {
      readonly command: "project_open";
      readonly args: { readonly path: string };
    }
  | {
      readonly command: "project_open_recent";
      readonly args: { readonly index: number };
    }
  | {
      readonly command: "project_recover";
      readonly args: { readonly id: number };
    }
  | {
      readonly command: "project_save_as";
      readonly args: {
        readonly path: string;
        readonly embedData: boolean;
        readonly overwrite: boolean;
      };
    }
  | {
      readonly command: "project_data_choice";
      readonly args: { readonly embedData: boolean };
    };

// The client checks each reply's kind against this table.
Object.assign(REPLY_KINDS, {
  project_get: "project",
  project_data_choice: "project",
});
Object.assign(EVENT_CHANNELS, {
  project_changed: "app",
  close_requested: "app",
});

/** Sends a command that replies with the project. */
export async function callProject(
  client: Client,
  request: ProjectRequest,
): Promise<ProjectSummary> {
  const call = client.call.bind(client) as unknown as (
    request: ProjectRequest,
  ) => Promise<ProjectSummary>;
  return call(request);
}

/** The events of the `app` channel that the project UI follows. */
export type ProjectEvent =
  | { readonly event: "project_changed"; readonly project: ProjectSummary }
  | { readonly event: "close_requested" };

/** `event` as one of the project UI's, or `null` for any other. */
export function projectEvent(event: Event): ProjectEvent | null {
  const { event: name }: { readonly event: string } = event;
  return name === "project_changed" || name === "close_requested"
    ? (event as unknown as ProjectEvent)
    : null;
}
