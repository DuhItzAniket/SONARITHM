// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import {
  Button,
  Disclosure,
  Radio,
  RadioGroup,
  TextField,
} from "@sonarithm/ui";
import { useEffect, useRef, useState } from "react";

import { useLocalizer } from "../i18n.ts";
import { focusIfLost } from "../project/focus.ts";
import type { TutorialFlow } from "./flow.ts";
import type { Part, Practice, PracticeStep } from "./practice.ts";
import { monthOf, PARTS, readDegrees, ROUNDS } from "./practice.ts";
import { feedback, question, questionAgain, soundInWords } from "./texts.ts";
import styles from "./tutorial.module.css";

const PART_NAMES: Readonly<Record<Part, string>> = {
  start: "tutorial-high-is-more-start",
  middle: "tutorial-high-is-more-middle",
  end: "tutorial-high-is-more-end",
};

/**
 * One round of a step of practice (B07-T01 part 4, SDR-37): the question, the answer and what
 * it was. Give it the round's seed as its `key`. There is no time limit. After an answer the
 * field stays with what was typed, so the focus stays in it after Enter; the focus moves only
 * when the button that had it has gone.
 */
export function PracticeForm({
  step,
  practice,
  flow,
}: {
  readonly step: PracticeStep;
  readonly practice: Practice;
  readonly flow: TutorialFlow;
}) {
  const t = useLocalizer();
  const [typed, setTyped] = useState("");
  const [part, setPart] = useState<Part | null>(null);
  const field = useRef<HTMLDivElement>(null);
  const goOn = useRef<HTMLButtonElement>(null);
  const another = useRef<HTMLButtonElement>(null);
  const { round, said } = practice;
  const rounds = ROUNDS[step];
  const answered = said !== null;
  const enough = round >= rounds;

  useEffect(() => {
    // "Next one" has gone with its round: the next thing to do is the answer.
    if (round > 1) {
      focusIfLost(() => field.current?.querySelector("input") ?? null);
    }
  }, [round]);
  useEffect(() => {
    // "Answer" has gone: what may come next takes its place.
    if (answered) focusIfLost(() => (enough ? goOn : another).current);
  }, [answered, enough]);

  const submit = () => {
    flow.answer(
      step === "highIsMore"
        ? part
        : readDegrees(typed, t.format("tutorial-read-value-words")),
    );
  };
  const goOnButton = (
    <Button
      key="goOn"
      ref={goOn}
      onPress={() => {
        flow.skip();
      }}
    >
      {t.format("tutorial-go-on")}
    </Button>
  );
  const anotherButton = (
    <Button
      key="another"
      ref={another}
      onPress={() => {
        void flow.another();
      }}
    >
      {t.format(enough ? "tutorial-one-more" : "tutorial-another")}
    </Button>
  );
  return (
    <>
      <form
        className={styles.panel}
        onSubmit={(event) => {
          event.preventDefault();
          submit();
        }}
      >
        {rounds > 1 && (
          <p className={styles.text}>
            {t.format("tutorial-round", {
              round: { number: round },
              of: round > rounds ? "none" : { number: rounds },
            })}
          </p>
        )}
        <div ref={field} className={styles.panel}>
          {step === "highIsMore" ? (
            <RadioGroup
              label={question(t, step, practice)}
              value={part}
              onChange={(value) => {
                setPart(PARTS.find((known) => known === value) ?? null);
              }}
              isReadOnly={answered}
            >
              {PARTS.map((name) => (
                <Radio key={name} value={name}>
                  {t.format(PART_NAMES[name])}
                </Radio>
              ))}
            </RadioGroup>
          ) : (
            <>
              <p className={styles.text}>{question(t, step, practice)}</p>
              <TextField
                label={t.format("tutorial-read-value-field", {
                  month: { number: monthOf(practice.seed) },
                })}
                value={typed}
                onChange={setTyped}
                isReadOnly={answered}
                autoComplete="off"
              />
            </>
          )}
        </div>
        {practice.again && (
          <p className={styles.text}>{questionAgain(t, step, practice)}</p>
        )}
        {answered ? (
          <>
            <p className={styles.text}>{feedback(t, step, practice)}</p>
            <div className={styles.actions}>
              {enough
                ? [goOnButton, anotherButton]
                : [anotherButton, goOnButton]}
            </div>
          </>
        ) : (
          <Button type="submit">{t.format("tutorial-answer")}</Button>
        )}
      </form>
      <Disclosure title={t.format("tutorial-sound-title")} level={4}>
        <p className={styles.text}>{soundInWords(t, step, practice)}</p>
      </Disclosure>
    </>
  );
}
