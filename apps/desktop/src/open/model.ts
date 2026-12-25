// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

/**
 * Opening a project, data or chart file (C01-T13; ADR-0017 "Opening files", ADR-0033's amendment):
 * what the open dialog may offer, and what the UI may show of a path (its file name only,
 * rule 9).
 */

/** The data files the app core reads (A04's readers; `DATA_EXTENSIONS` in the app core). */
export const DATA_EXTENSIONS = [
  "csv",
  "tsv",
  "json",
  "ndjson",
  "parquet",
  "arrow",
  "xlsx",
  "ods",
] as const;

/** The chart files PLOTSONA reads (C01; `CHART_EXTENSIONS` in the app core). */
export const CHART_EXTENSIONS = [
  "svg",
  "pdf",
  "html",
  "htm",
  "pptx",
  "docx",
] as const;

/** The project file's extension (RFC-0002). */
export const PROJECT_EXTENSION = "sonarithm";

/** The names the dialog shows for its filters, from the catalogue. */
export interface FilterNames {
  /** Everything below at once, first, so no filter has to be changed to find a file. */
  readonly all: string;
  readonly data: string;
  readonly chart: string;
  readonly project: string;
}

/**
 * The options of the plugin's `open()`: one file, never a folder or several (ADR-0033's
 * amendment). The dialog only hands a path to `dataset_open` or `project_open`, which check
 * it.
 */
export function openOptions(title: string, names: FilterNames) {
  return {
    title,
    multiple: false as const,
    directory: false as const,
    filters: [
      {
        name: names.all,
        extensions: [
          PROJECT_EXTENSION,
          ...DATA_EXTENSIONS,
          ...CHART_EXTENSIONS,
        ],
      },
      {
        name: names.data,
        extensions: [...DATA_EXTENSIONS],
      },
      { name: names.chart, extensions: [...CHART_EXTENSIONS] },
      { name: names.project, extensions: [PROJECT_EXTENSION] },
    ],
  };
}

/** A path's file name, the only part the UI shows or says (rule 9). */
export function fileName(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}

/** Whether `path` names a project, which replaces the session (B05-T09) rather than adding data. */
export function isProject(path: string): boolean {
  return path.trim().toLowerCase().endsWith(`.${PROJECT_EXTENSION}`);
}

/** The chart images "Open chart image…" calibrates (C02-T10); `dataset_open` refuses them. */
const IMAGE_EXTENSIONS = ["png", "jpg", "jpeg"];

/** Whether `path` names a chart image, which needs a calibration before it can be read. */
export function isImage(path: string): boolean {
  const extension = path.trim().toLowerCase().split(".").pop() ?? "";
  return IMAGE_EXTENSIONS.includes(extension);
}

/**
 * What a drop opens: the first file, and whether others were left (said as "Only one file
 * opens at a time"). `null` for a drop with no files.
 */
export function dropped(
  paths: readonly string[],
): { readonly path: string; readonly more: boolean } | null {
  const [first] = paths;
  return first === undefined ? null : { path: first, more: paths.length > 1 };
}
