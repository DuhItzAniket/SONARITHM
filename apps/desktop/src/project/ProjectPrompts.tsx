// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { ProjectFlow } from "./flow.ts";
import type { FlowSnapshot } from "./flow.ts";
import { DataChoiceDialog } from "./DataChoice.tsx";
import { useLocalizer } from "../i18n.ts";
import { dataChoice, projectName } from "./model.ts";
import { SaveAsDialog } from "./SaveAsDialog.tsx";
import { UnsavedDialog } from "./UnsavedDialog.tsx";

/** The questions of the project flow, one at a time (B05-T09). */
export function ProjectPrompts({
  flow,
  project,
  prompt,
}: FlowSnapshot & { readonly flow: ProjectFlow | null }) {
  const t = useLocalizer();
  if (flow === null) return null;
  const name = projectName(t, project);
  const choice = dataChoice(project);
  return (
    <>
      <UnsavedDialog
        prompt={prompt?.kind === "unsaved" ? prompt : null}
        name={name}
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
        choice={choice}
        startsEmbedded={project?.embedsData ?? true}
        onAnswer={(request) => {
          flow.answerSaveAs(request);
        }}
        onReplace={(replace) => {
          flow.answerReplace(replace);
        }}
      />
      <DataChoiceDialog
        isOpen={prompt?.kind === "data"}
        name={project?.fileName ?? name}
        choice={choice}
        onAnswer={(embed) => {
          flow.answerData(embed);
        }}
      />
    </>
  );
}
