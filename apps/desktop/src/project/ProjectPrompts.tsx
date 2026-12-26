// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { ProjectDatasetInfo } from "@sonarithm/ipc";

import { useLocalizer } from "../i18n.ts";
import { streamName, streamRead } from "../streams/model.ts";
import { dataChoice, newData } from "./data.ts";
import { DataChoiceDialog } from "./DataChoice.tsx";
import type { FlowSnapshot, ProjectFlow } from "./flow.ts";
import { focusIfLost } from "./focus.ts";
import { projectName } from "./model.ts";
import { CloseDataDialog, UnusedData } from "./OpenData.tsx";
import { SaveAsDialog } from "./SaveAsDialog.tsx";
import { UnsavedDialog } from "./UnsavedDialog.tsx";
import type { OpenData } from "./useOpenData.ts";

/** In a save dialog: the next Close button, else the choice about the data, else a button. */
function nextControl(): HTMLElement | null {
  for (const wanted of ["[data-closes]", "input:checked", "button"]) {
    const found = document.querySelector<HTMLElement>(
      `[role="dialog"] ${wanted}`,
    );
    if (found !== null) return found;
  }
  return null;
}

/**
 * The questions of the project flow, one at a time (B05-T09). Those that save name the
 * data that goes into the file or is linked, and offer to close what the spec does not
 * read (F-300, F-301).
 */
export function ProjectPrompts({
  flow,
  project,
  prompt,
  saved,
  data,
}: FlowSnapshot & {
  readonly flow: ProjectFlow | null;
  readonly data: OpenData;
}) {
  const t = useLocalizer();
  if (flow === null) return null;
  const name = projectName(t, project);
  const all = project?.datasets ?? [];
  const added = newData(project, saved);
  const played = streamRead(data.specText);
  const stream = played === null ? null : streamName(t, played);
  const choose = (
    datasets: readonly ProjectDatasetInfo[],
    received: string | null = null,
  ) => dataChoice(t, data.labels, datasets, data.unused, received);
  const leaveOut = (unused: readonly ProjectDatasetInfo[]) => (
    <>
      <UnusedData
        unused={unused}
        labels={data.labels}
        onClose={(id) => {
          data.close(id, () => {
            focusIfLost(nextControl);
          });
        }}
      />
      {/* Within the dialog it covers, so that one stays open under it. */}
      <CloseDataDialog question={data.question} onAnswer={data.answer} />
    </>
  );
  return (
    <>
      <UnsavedDialog
        prompt={prompt?.kind === "unsaved" ? prompt : null}
        name={name}
        stream={stream}
        onAnswer={(answer) => {
          flow.answerUnsaved(answer);
        }}
      />
      <SaveAsDialog
        prompt={
          prompt?.kind === "saveAs" || prompt?.kind === "replace"
            ? prompt
            : null
        }
        suggested={name}
        choice={choose(all, stream)}
        startsEmbedded={project?.embedsData ?? true}
        onAnswer={(request) => {
          flow.answerSaveAs(request);
        }}
        onReplace={(replace) => {
          flow.answerReplace(replace);
        }}
      >
        {leaveOut(data.unused)}
      </SaveAsDialog>
      <DataChoiceDialog
        isOpen={prompt?.kind === "data"}
        name={project?.fileName ?? name}
        choice={choose(added)}
        startsEmbedded={project?.embedsData ?? true}
        onAnswer={(embed) => {
          flow.answerData(embed);
        }}
      >
        {leaveOut(data.unused.filter(({ id }) => !saved.has(id)))}
      </DataChoiceDialog>
    </>
  );
}
