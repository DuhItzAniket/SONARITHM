// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Localizer } from "@sonarithm/i18n";
import type { TutorialStep } from "@sonarithm/ipc";

import type { CommandRegistry } from "../commands/registry.ts";
import { keyOf } from "../commands/keys.ts";
import type { TutorialSpeech } from "./flow.ts";
import { GO_TO_MONTH, placeOf, STEPS } from "./flow.ts";
import type { Practice, PracticeStep } from "./practice.ts";
import { isPractice, monthOf, ROUNDS, truth, warmest } from "./practice.ts";

/** The warmest month of the year in the first steps (`tutorial/year.json` in the app core). */
export const YEAR_WARMEST = 7;

const MESSAGES: Readonly<Record<TutorialStep, string>> = {
  level: "tutorial-level",
  startStop: "tutorial-start-stop",
  highIsMore: "tutorial-high-is-more",
  readValue: "tutorial-read-value",
  move: "tutorial-move",
  ask: "tutorial-ask",
  yourData: "tutorial-your-data",
};
const messageOf = (step: TutorialStep) => MESSAGES[step];

/** The command that each part of a step in the chart explorer is about. */
const PART_COMMANDS: Readonly<
  Partial<Record<TutorialStep, readonly string[]>>
> = {
  move: ["nav.into", "nav.next"],
  ask: ["nav.maximum", "nav.whereAmI", "nav.goTo"],
};

/** The person's own key for a command, with an arrow in words: "Ctrl+Up arrow". */
function spokenKey(
  t: Localizer,
  registry: CommandRegistry,
  id: string,
): string {
  const key = keyOf(registry, id) ?? "none";
  return key.replace(/Arrow(?:Up|Down|Left|Right)$/u, (arrow) =>
    t.format("tutorial-arrow", { key: arrow }),
  );
}

/** "Step 1 of 3: A comfortable level". */
export function stepTitle(t: Localizer, step: TutorialStep): string {
  return t.format("tutorial-step", {
    step: { number: placeOf(step) },
    total: { number: STEPS.length },
    name: t.format(messageOf(step)),
  });
}

/** The question of a round. */
export function question(
  t: Localizer,
  step: PracticeStep,
  practice: Practice,
): string {
  return t.format(`${messageOf(step)}-question`, {
    month: { number: monthOf(practice.seed) },
  });
}

/** The question and what to type or choose, after an answer that could not be read. */
export function questionAgain(
  t: Localizer,
  step: PracticeStep,
  practice: Practice,
): string {
  return `${question(t, step, practice)} ${t.format(`${messageOf(step)}-again`)}`;
}

/**
 * What it was and what the person said, as two facts: no score, no praise and no "wrong"
 * (design language §12). The same answer is said to be the same.
 */
export function feedback(
  t: Localizer,
  step: PracticeStep,
  practice: Practice,
): string {
  const { said } = practice;
  if (said === null) return "";
  const was = truth(step, practice);
  const message = `${messageOf(step)}-${said === was ? "same" : "was"}`;
  return t.format(message, {
    was: typeof was === "number" ? { number: was } : was,
    said:
      typeof said === "number"
        ? { number: said, maximumFractionDigits: 2 }
        : said,
  });
}

/** How the data sounds, for someone who cannot hear it. */
export function soundInWords(
  t: Localizer,
  step: TutorialStep,
  practice: Practice | null,
): string | null {
  if (step === "yourData") return null;
  return t.format("tutorial-sound", {
    month: {
      number: practice === null ? YEAR_WARMEST : warmest(practice.values),
    },
  });
}

/** What to do in the step, or in a part of it, with the person's own keys. */
export function stepTask(
  t: Localizer,
  registry: CommandRegistry,
  step: TutorialStep,
  part = 0,
): string {
  const key = (id: string) => spokenKey(t, registry, id);
  const command = PART_COMMANDS[step]?.[part];
  if (command !== undefined) {
    const own = key(command);
    const explorer = key("view.focusExplorer");
    const first = step === "move" && part === 0;
    return t.format(
      `${messageOf(step)}-say${part === 0 ? "" : `-${String(part)}`}`,
      {
        key: own,
        explorer,
        keys:
          own === "none" || (first && explorer === "none") ? "none" : "both",
        month: { number: GO_TO_MONTH },
      },
    );
  }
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
    t.format(`${messageOf(step)}-text`, {
      rounds: { number: ROUNDS.readValue },
      explorer: spokenKey(t, registry, "view.focusExplorer"),
    }),
    // Without its focus mode a screen reader keeps the arrow keys (keyboard §2).
    ...(step === "move" ? [t.format("ui-help-reading-mode")] : []),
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
      // Its data is away: nothing can be asked before "Continue".
      if (isPractice(speech.step) && speech.practice === null) {
        return `${stepTitle(t, speech.step)}. ${t.format("tutorial-waiting")}`;
      }
      return [
        ...(speech.after === "startStop"
          ? [t.format("tutorial-start-stop-after")]
          : []),
        `${stepTitle(t, speech.step)}.`,
        ...(isPractice(speech.step) && speech.practice !== null
          ? [question(t, speech.step, speech.practice)]
          : []),
        stepTask(t, registry, speech.step, speech.part),
      ].join(" ");
    case "part":
      return stepTask(t, registry, speech.step, speech.part);
    case "round":
      return [
        t.format("tutorial-other-data"),
        question(t, speech.step, speech.practice),
        stepTask(t, registry, speech.step),
      ].join(" ");
    case "askAgain":
      return questionAgain(t, speech.step, speech.practice);
    case "feedback":
      return feedback(t, speech.step, speech.practice);
    case "answerHint":
      return t.format("tutorial-answer-hint");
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
