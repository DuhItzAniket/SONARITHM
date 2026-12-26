// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

/**
 * What the project UI says about the open data: which of two files of one name is meant,
 * what a save puts into the project file, and what closing a dataset loses (F-300). Only
 * file names, never paths (rule 9).
 */
import type { Localizer } from "@sonarithm/i18n";
import type { ProjectDatasetInfo, ProjectSummary } from "@sonarithm/ipc";

import { readsDataset } from "../spec/recompile.ts";

/** Each dataset's name as shown and said, by its ID. */
export type DataLabels = ReadonlyMap<string, string>;

/**
 * The names of the datasets. The app core sends no folders, so files of one name are
 * numbered in the order they were opened, rather than looking identical.
 */
export function dataLabels(
  t: Localizer,
  datasets: readonly { readonly id: string; readonly name: string }[],
): DataLabels {
  const labels = new Map<string, string>();
  for (const { id, name } of datasets) {
    const same = datasets.filter((other) => other.name === name);
    labels.set(
      id,
      same.length === 1
        ? name
        : t.format("ui-data-same", {
            name,
            index: { number: same.findIndex((other) => other.id === id) + 1 },
            total: { number: same.length },
          }),
    );
  }
  return labels;
}

/** `datasets` as one list of names: "a.csv, b.csv". */
export function namesOf(
  t: Localizer,
  labels: DataLabels,
  datasets: readonly ProjectDatasetInfo[],
): string {
  return new Intl.ListFormat(t.locale, { type: "unit", style: "short" }).format(
    datasets.map(({ id, name }) => labels.get(id) ?? name),
  );
}

/**
 * The open datasets that the project's file does not hold yet; `saved` has the IDs of the
 * ones it holds.
 */
export function newData(
  project: ProjectSummary | null,
  saved: ReadonlySet<string>,
): readonly ProjectDatasetInfo[] {
  return (project?.datasets ?? []).filter(
    ({ id, available }) => available && !saved.has(id),
  );
}

/**
 * The open datasets the spec does not read, which a save would include all the same. Only
 * the spec the session edits can be read here, so nothing is claimed for a project that
 * has others, nor while there is no spec.
 */
export function unusedData(
  project: ProjectSummary | null,
  specText: string | null,
): readonly ProjectDatasetInfo[] {
  if (project === null || specText === null || project.specs.length > 1) {
    return [];
  }
  return project.datasets.filter(
    ({ id, available }) => available && !readsDataset(specText, id),
  );
}

/** What a save offers and says about the data. */
export interface DataChoice {
  /** Whether there is a choice: some of the data came from a file. */
  readonly offered: boolean;
  /** What "Include the data" does, naming what is copied. */
  readonly embed: string;
  /** What "Link to the data files" does, naming what is linked and what cannot be. */
  readonly link: string;
}

/**
 * What saving does with `datasets`, for each choice, by name (F-300). `unused` are those
 * the spec does not read: they are saved too, and that is said.
 */
export function dataChoice(
  t: Localizer,
  labels: DataLabels,
  datasets: readonly ProjectDatasetInfo[],
  unused: readonly ProjectDatasetInfo[],
  /** The live stream the spec plays: what came from it is not saved, whatever is chosen. */
  stream: string | null = null,
): DataChoice {
  const names = (list: readonly ProjectDatasetInfo[]) =>
    namesOf(t, labels, list);
  const open = datasets.filter((d) => d.available);
  const files = datasets.filter((d) => d.canLink);
  // The app core never copies data it could not verify (RFC-0002 §4).
  const missing = datasets.filter((d) => !d.available && d.canLink);
  const always = open.filter((d) => !d.canLink);
  const ids = new Set(datasets.map((d) => d.id));
  const rest = unused.filter((d) => ids.has(d.id));
  const text = (...parts: readonly (string | null)[]) =>
    parts.filter((part) => part !== null).join(" ");
  const notUsed =
    rest.length === 0
      ? null
      : t.format("ui-project-unused", { names: names(rest) });
  const received =
    stream === null ? null : t.format("ui-project-stream", { name: stream });
  return {
    offered: files.length > 0,
    embed: text(
      open.length === 0
        ? null
        : t.format("ui-project-embed-note", { names: names(open) }),
      missing.length === 0
        ? null
        : t.format("ui-project-embed-missing", { names: names(missing) }),
      notUsed,
      received,
    ),
    link: text(
      files.length === 0
        ? null
        : t.format("ui-project-link-note", { names: names(files) }),
      always.length === 0
        ? null
        : t.format("ui-project-link-always", { names: names(always) }),
      notUsed,
      received,
    ),
  };
}

/** What a chart dataset's corrections hold (RFC-0005). */
export interface ChartWork {
  readonly edits: number;
  readonly calibration: boolean;
}

/** Something that closing a dataset loses. */
export type Loss =
  /** The spec plays it. */
  | { readonly kind: "spec" }
  | { readonly kind: "corrections"; readonly count: number }
  | { readonly kind: "calibration" }
  /** There is no file to open it from again. */
  | { readonly kind: "only-copy" };

/** What closing `dataset` loses: nothing for a file that can just be opened again. */
export function losses(
  dataset: ProjectDatasetInfo,
  specText: string | null,
  chart: ChartWork | null,
): readonly Loss[] {
  const found: Loss[] = [];
  if (readsDataset(specText, dataset.id)) found.push({ kind: "spec" });
  if (chart !== null && chart.edits > 0) {
    found.push({ kind: "corrections", count: chart.edits });
  }
  if (chart?.calibration === true) found.push({ kind: "calibration" });
  if (!dataset.canLink) found.push({ kind: "only-copy" });
  return found;
}

/** A loss in words. */
export function lossText(t: Localizer, loss: Loss): string {
  return loss.kind === "corrections"
    ? t.format("ui-data-loss-corrections", { count: { number: loss.count } })
    : t.format(`ui-data-loss-${loss.kind}`);
}

/** The item that takes the place of `id` in `items` once it is gone: the next, else the last. */
export function neighbour<T extends { readonly id: string }>(
  items: readonly T[],
  id: string,
): T | null {
  const at = items.findIndex((item) => item.id === id);
  const left = items.filter((item) => item.id !== id);
  return left[at] ?? left.at(-1) ?? null;
}
