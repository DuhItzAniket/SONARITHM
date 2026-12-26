// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type {
  Client,
  DatasetSummary,
  ProjectDatasetInfo,
  ProjectSummary,
} from "@sonarithm/ipc";
import { IpcFailure } from "@sonarithm/ipc";
import { useEffect, useMemo, useRef, useState } from "react";

import type { Announcer } from "../announcer/announcer.ts";
import { useLocalizer } from "../i18n.ts";
import type { ChartWork, DataLabels, Loss } from "./data.ts";
import { dataLabels, losses, neighbour, unusedData } from "./data.ts";

/** The app core's code for a dataset that was not opened from a chart. */
const NO_CHART = "SNR-APP-086";

/** What closing one dataset would lose, for the user to answer. */
export interface CloseQuestion {
  readonly name: string;
  readonly losses: readonly Loss[];
  /** Whether the project's file holds the data, which it keeps until the next save. */
  readonly saved: boolean;
}

/** Where the focus goes once a dataset is closed: `next` took its place in the list. */
export type AfterClose = (next: DatasetSummary | null) => void;

/** The open data, and closing it (F-300). */
export interface OpenData {
  /** Every open dataset, in the order they were opened. */
  readonly datasets: readonly DatasetSummary[];
  readonly labels: DataLabels;
  /** The applied spec. */
  readonly specText: string | null;
  /** The open datasets the spec does not read. */
  readonly unused: readonly ProjectDatasetInfo[];
  /** The question before a close that loses something; `null` when nothing is asked. */
  readonly question: CloseQuestion | null;
  /** Closes the dataset `id`, asking first when that loses something. */
  readonly close: (id: string, after: AfterClose) => void;
  readonly answer: (close: boolean) => void;
}

/** The chart work of dataset `id`; `null` for data that is not from a chart. */
async function chartWork(
  client: Client,
  id: string,
): Promise<ChartWork | null> {
  try {
    const { edits, text } = await client.call({
      command: "corrections_get",
      args: { dataset: id },
    });
    const { calibration } = JSON.parse(text) as { calibration?: unknown };
    return {
      edits,
      calibration: calibration !== undefined && calibration !== null,
    };
  } catch (error) {
    if (error instanceof IpcFailure && error.code === NO_CHART) return null;
    // Unknown is not "nothing to lose": the failure is said and the data stays open.
    throw error;
  }
}

/**
 * The open datasets, read from the app core whenever the project's data or a chart's
 * corrections change, and closing one. Closing is not on the undo history (OD-32), so it
 * asks first, but only when something would be lost, and then says what.
 */
export function useOpenData({
  client,
  announcer,
  project,
  session,
  saved,
  specText,
  shown,
  onClosed,
}: {
  readonly client: Client | null;
  readonly announcer: Announcer;
  readonly project: ProjectSummary | null;
  /** Counts the projects the session has held: two can have data with the same IDs. */
  readonly session: number;
  /** The IDs of the datasets the project's file holds. */
  readonly saved: ReadonlySet<string>;
  /** The applied spec. */
  readonly specText: string | null;
  /** The dataset the workspace shows. */
  readonly shown: DatasetSummary | null;
  /** `id` is closed; `next` took its place, for the workspace to show if it showed `id`. */
  readonly onClosed: (id: string, next: DatasetSummary | null) => void;
}): OpenData {
  const t = useLocalizer();
  const [datasets, setDatasets] = useState<readonly DatasetSummary[]>([]);
  const [asked, setAsked] = useState<
    (CloseQuestion & { readonly id: string; readonly after: AfterClose }) | null
  >(null);
  // One close at a time: a second press while the first is asked about does nothing.
  const busy = useRef(false);

  const infos = project?.datasets;
  const open = JSON.stringify(
    (infos ?? []).flatMap((d) => (d.available ? [d.id] : [])),
  );
  useEffect(() => {
    if (client === null) return;
    let live = true;
    const read = () => {
      client.call({ command: "dataset_list" }).then(
        (reply) => {
          if (live) setDatasets(reply.datasets);
        },
        () => undefined,
      );
    };
    read();
    const stop = client.subscribe("app", (event) => {
      // A correction changes a chart's rows.
      if (event.event === "corrections_changed") read();
    });
    return () => {
      live = false;
      stop();
    };
  }, [client, open, session]);

  const labels = useMemo(() => dataLabels(t, infos ?? []), [t, infos]);
  const unused = useMemo(
    () => unusedData(project, specText),
    [project, specText],
  );

  const run = async (id: string, name: string, after: AfterClose) => {
    if (client === null) return;
    const next = neighbour(datasets, id);
    const reply = await client.call({ command: "dataset_close", args: { id } });
    setDatasets(reply.datasets);
    onClosed(id, next);
    announcer.announce({
      text:
        shown?.id === id && next !== null
          ? t.format("ui-data-closed-shows", {
              name,
              other: labels.get(next.id) ?? next.name,
            })
          : t.format("ui-data-closed", { name }),
      assertive: false,
    });
    after(next);
  };
  const failed = (error: unknown) => {
    announcer.announce({
      text: error instanceof Error ? error.message : String(error),
      assertive: true,
    });
  };

  const close = (id: string, after: AfterClose) => {
    const dataset = infos?.find((d) => d.id === id && d.available);
    if (client === null || dataset === undefined || busy.current) return;
    busy.current = true;
    const name = labels.get(id) ?? dataset.name;
    chartWork(client, id)
      .then(async (chart) => {
        const found = losses(dataset, specText, chart);
        if (found.length === 0) {
          await run(id, name, after);
          busy.current = false;
          return;
        }
        setAsked({ id, name, losses: found, saved: saved.has(id), after });
      })
      .catch((error: unknown) => {
        busy.current = false;
        failed(error);
      });
  };
  const answer = (yes: boolean) => {
    if (asked === null) return;
    setAsked(null);
    if (!yes) {
      busy.current = false;
      return;
    }
    void run(asked.id, asked.name, asked.after)
      .catch(failed)
      .finally(() => {
        busy.current = false;
      });
  };

  return {
    datasets,
    labels,
    specText,
    unused,
    question: asked,
    close,
    answer,
  };
}
