// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

/**
 * What the project UI (B05-T09) works out from what the app core says. Rust owns the
 * project: its name, file, unsaved flag and datasets (09 §3).
 */
import type { Localizer } from "@sonarithm/i18n";
import type {
  DiagnosticInfo,
  ProjectDatasetInfo,
  ProjectSummary,
  RecentProject,
} from "@sonarithm/ipc";

import { PROJECT_EXTENSION, fileName, isProject } from "../open/model.ts";

/** The name the app core gives a project that has none yet; it is shown translated. */
const UNTITLED = "Untitled";

/**
 * The project's name as shown and said: its file's, so that two files never sound the same,
 * as after copying one in the system's file manager. The name kept in the file is for a
 * project that has none, such as recovered work.
 */
export function projectName(
  t: Localizer,
  project: Pick<ProjectSummary, "name" | "fileName"> | null,
): string {
  if (
    project === null ||
    (project.fileName === null && project.name === UNTITLED)
  ) {
    return t.format("ui-project-untitled");
  }
  return project.fileName === null
    ? project.name
    : project.fileName.replace(/\.sonarithm$/i, "");
}

/**
 * The unsaved state in words, never by colour alone (DL-X08). It says "unsaved" exactly
 * when closing would ask, so a file that was only opened is no change.
 */
export function unsavedText(t: Localizer, project: ProjectSummary): string {
  if (project.unsavedWork) return t.format("ui-project-unsaved");
  return t.format(
    project.fileName === null ? "ui-project-unchanged" : "ui-project-saved",
  );
}

/** The window's title: the project's name and whether it has unsaved changes. */
export function windowTitle(
  t: Localizer,
  project: ProjectSummary | null,
): string {
  return t.format(
    project?.unsavedWork === true
      ? "ui-project-window-title-unsaved"
      : "ui-project-window-title",
    { name: projectName(t, project) },
  );
}

/** A place to save to: the path for the app core, and its name to show. */
export interface SaveTarget {
  readonly path: string;
  /** The file's name, the only part shown or said (rule 9). */
  readonly name: string;
  /**
   * Whether the app core may replace an existing file. Only the OS save dialog asks about
   * one, and only about the exact name it returned: not for a typed path, and not for a
   * name the extension was added to (ADR-0033's amendment).
   */
  readonly overwrite: boolean;
}

/** Where to save, from a path typed or chosen in the OS save dialog; `null` when empty. */
export function saveTarget(
  path: string,
  from: "typed" | "dialog",
): SaveTarget | null {
  const trimmed = path.trim();
  if (trimmed === "") return null;
  const complete = isProject(trimmed);
  const full = complete ? trimmed : `${trimmed}.${PROJECT_EXTENSION}`;
  return {
    path: full,
    name: fileName(full),
    overwrite: from === "dialog" && complete,
  };
}

/** An entry of the Open recent menu. */
export interface RecentEntry {
  /** The position `project_open_recent` takes. */
  readonly index: number;
  readonly label: string;
}

/**
 * The recent projects as the menu shows them. The app core sends file names only, so two
 * files of one name are numbered, newest first, rather than looking identical.
 */
export function recentEntries(
  t: Localizer,
  projects: readonly RecentProject[],
): readonly RecentEntry[] {
  const totals = new Map<string, number>();
  for (const { name } of projects) {
    totals.set(name, (totals.get(name) ?? 0) + 1);
  }
  const seen = new Map<string, number>();
  return projects.map(({ index, name }) => {
    const total = totals.get(name) ?? 1;
    const position = (seen.get(name) ?? 0) + 1;
    seen.set(name, position);
    return {
      index,
      label:
        total === 1
          ? name
          : t.format("ui-file-recent-same", {
              name,
              index: { number: position },
              total: { number: total },
            }),
    };
  });
}

/** The project's linked data files that are unavailable. */
export function unavailable(
  project: ProjectSummary,
): readonly ProjectDatasetInfo[] {
  return project.datasets.filter((d) => d.linked && !d.available);
}

/** Linked data is unavailable (RFC-0002 §4), named in the message. */
const LINKED_DATA = "SNR-APP-034";

/**
 * What the project's diagnostics still have to say. One about unavailable data goes once
 * that data is relinked; the app core keeps it until the next save.
 */
export function projectNotes(
  project: ProjectSummary,
): readonly DiagnosticInfo[] {
  const missing = unavailable(project);
  return project.diagnostics.filter(
    ({ code, message }) =>
      code !== LINKED_DATA ||
      missing.some(({ name }) => message.includes(`\`${name}\``)),
  );
}

/** A message without the backticks the app core marks names with, which only code needs. */
export function plainMessage(message: string): string {
  return message.replace(/`([^`]*)`/g, "$1");
}

/** What Save as and Save may ask about the project's data. */
export interface DataChoice {
  /** Whether there is a choice: some of the data came from a file. */
  readonly offered: boolean;
  /** How many datasets came from no file, so they are saved with the project anyway. */
  readonly always: number;
}

export function dataChoice(project: ProjectSummary | null): DataChoice {
  const datasets = project?.datasets ?? [];
  return {
    offered: datasets.some((d) => d.canLink),
    always: datasets.filter((d) => !d.canLink).length,
  };
}
