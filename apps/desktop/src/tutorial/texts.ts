// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Localizer } from "@sonarithm/i18n";
import type { TutorialStep } from "@sonarithm/ipc";

import type { CommandRegistry } from "../commands/registry.ts";
import { keyOf } from "../commands/keys.ts";
import type { TutorialSpeech } from "./flow.ts";
import { placeOf, STEPS } from "./flow.ts";

/** The messages of the steps this version has. */
const MESSAGES: Readonly<Partial<Record<TutorialStep, string>>> = {
  level: "tutorial-level",
  startStop: "tutorial-start-stop",
  yourData: "tutorial-your-data",
};
const messageOf = (step: TutorialStep) => MESSAGES[step] ?? "tutorial-title";

/** "Step 1 of 3: A comfortable level". */
export function stepTitle(t: Localizer, step: TutorialStep): string {
  return t.format("tutorial-step", {
    step: { number: placeOf(step) },
    total: { number: STEPS.length },
    name: t.format(messageOf(step)),
  });
}

/** What to do in the step, with the person's own keys. */
export function stepTask(
  t: Localizer,
  registry: CommandRegistry,
  step: TutorialStep,
): string {
  const key = (id: string) => keyOf(registry, id) ?? "none";
  const play = key("transport.playPause");
  const stop = key("transport.stopAll");
  return t.format(`${messageOf(step)}-say`, {
    play,
    stop,
    keys: play === "none" || stop === "none" ? "none" : "both",
    key: key("file.open"),
  });
}

/** The step's text in the tab, which is read at one's own pace. */
export function stepText(
  t: Localizer,
  registry: CommandRegistry,
  step: TutorialStep,
): readonly string[] {
  return [
    t.format(`${messageOf(step)}-text`),
    ...(step === "yourData"
      ? [
          t.format("tutorial-your-data-help", {
            key: keyOf(registry, "help.context") ?? "none",
          }),
        ]
      : []),
  ];
}

/** What is said. `project` says that a saved project was open before the tutorial. */
export function speechText(
  t: Localizer,
  registry: CommandRegistry,
  speech: TutorialSpeech,
  project: boolean,
): string {
  switch (speech.kind) {
    case "step":
      return [
        ...(speech.after === "startStop"
          ? [t.format("tutorial-start-stop-after")]
          : []),
        `${stepTitle(t, speech.step)}.`,
        stepTask(t, registry, speech.step),
      ].join(" ");
    case "levelHint":
      return t.format("tutorial-level-after");
    case "waiting":
      return t.format("tutorial-waiting");
    case "ended":
      return t.format("tutorial-ended", { project: project ? "yes" : "no" });
    case "refused":
      return t.format("tutorial-refused");
    case "finished":
      return t.format("tutorial-finished");
  }
}
