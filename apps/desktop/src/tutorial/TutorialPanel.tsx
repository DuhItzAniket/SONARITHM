// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import { Button } from "@sonarithm/ui";
import type { Ref } from "react";
import { useId } from "react";

import { useCommand, useCommands } from "../commands/context.tsx";
import { useLocalizer } from "../i18n.ts";
import { placeOf, stepFrom, STEPS } from "./flow.ts";
import { PracticeForm } from "./PracticeForm.tsx";
import { isPractice } from "./practice.ts";
import { soundInWords, stepTask, stepText, stepTitle } from "./texts.ts";
import styles from "./tutorial.module.css";
import type { TutorialView } from "./useTutorial.ts";

/** Whether the person has begun and not finished, so there is a step to continue. */
function begun({ saved }: TutorialView): boolean {
  return (
    saved?.state === "running" ||
    (saved?.state === "ended" && saved.step !== null)
  );
}

function StartButtons({
  tutorial,
  onStart,
}: {
  readonly tutorial: TutorialView;
  readonly onStart: (resume: boolean) => void;
}) {
  const t = useLocalizer();
  const { saved } = tutorial;
  return (
    <>
      {begun(tutorial) && (
        <Button
          onPress={() => {
            onStart(true);
          }}
        >
          {t.format("tutorial-continue", {
            step: { number: placeOf(stepFrom(saved?.step ?? null)) },
            total: { number: STEPS.length },
          })}
        </Button>
      )}
      {!begun(tutorial) && (
        <Button
          onPress={() => {
            onStart(false);
          }}
        >
          {t.format("tutorial-start")}
        </Button>
      )}
    </>
  );
}

/**
 * The offer in the Project region (ADR-0017 "The tutorial"): there until the person ends or
 * refuses the tutorial, also after the window was closed in the middle of a step. It is a
 * part of the region, not a dialog, and is not announced.
 */
export function TutorialOffer({
  tutorial,
  onStart,
  onRefuse,
}: {
  readonly tutorial: TutorialView;
  readonly onStart: (resume: boolean) => void;
  readonly onRefuse: () => void;
}) {
  const t = useLocalizer();
  const heading = useId();
  const { saved, step } = tutorial;
  if (step !== null || (saved?.state !== "new" && saved?.state !== "running")) {
    return null;
  }
  return (
    <section aria-labelledby={heading} className={styles.panel}>
      <h4 id={heading} className={styles.heading}>
        {t.format("tutorial-title")}
      </h4>
      <p className={styles.text}>
        {t.format("tutorial-offer", { total: { number: STEPS.length } })}
      </p>
      <div className={styles.actions}>
        <StartButtons tutorial={tutorial} onStart={onStart} />
        <Button onPress={onRefuse}>{t.format("tutorial-no-offer")}</Button>
      </div>
    </section>
  );
}

/**
 * The Tutorial tab (B07-T01): the step, what to do, its full text and its buttons. The step
 * itself is done in the app's own controls, and nothing here moves the focus or starts a
 * sound. The tab is always there, so the tutorial can be found again.
 */
export function TutorialPanel({
  tutorial,
  headingRef,
  onStart,
}: {
  readonly tutorial: TutorialView;
  /** Takes the focus when the button that had it has gone. */
  readonly headingRef: Ref<HTMLHeadingElement>;
  readonly onStart: (resume: boolean) => void;
}) {
  const t = useLocalizer();
  const registry = useCommands();
  const { step, waiting, flow, practice } = tutorial;
  const place = step === null ? 0 : placeOf(step);
  return (
    <div className={styles.panel}>
      <h3 ref={headingRef} tabIndex={-1} className={styles.heading}>
        {step === null ? t.format("tutorial-title") : stepTitle(t, step)}
      </h3>
      {step === null ? (
        <>
          <p className={styles.text}>
            {t.format("tutorial-idle", { total: { number: STEPS.length } })}
          </p>
          <div className={styles.actions}>
            <StartButtons tutorial={tutorial} onStart={onStart} />
          </div>
        </>
      ) : (
        <>
          {waiting && (
            <p className={styles.text}>{t.format("tutorial-waiting")}</p>
          )}
          <p className={styles.text}>{stepTask(t, registry, step)}</p>
          {stepText(t, registry, step).map((text) => (
            <p key={text} className={styles.text}>
              {text}
            </p>
          ))}
          {!isPractice(step) && step !== "yourData" && (
            <p className={styles.text}>{soundInWords(t, step, null)}</p>
          )}
          {isPractice(step) && practice !== null && flow !== null && (
            <PracticeForm
              key={practice.seed}
              step={step}
              practice={practice}
              flow={flow}
            />
          )}
          <div className={styles.actions}>
            {waiting && (
              <Button
                onPress={() => {
                  onStart(true);
                }}
              >
                {t.format("tutorial-continue", {
                  step: { number: place },
                  total: { number: STEPS.length },
                })}
              </Button>
            )}
            {step === "level" && (
              <>
                <Button
                  onPress={() => {
                    registry.run("transport.softer");
                  }}
                >
                  {t.format("tutorial-softer")}
                </Button>
                <Button
                  onPress={() => {
                    registry.run("transport.louder");
                  }}
                >
                  {t.format("tutorial-louder")}
                </Button>
                <Button
                  onPress={() => {
                    flow?.done();
                  }}
                >
                  {t.format("tutorial-level-done")}
                </Button>
              </>
            )}
            {place > 1 && (
              <Button
                onPress={() => {
                  flow?.back();
                }}
              >
                {t.format("tutorial-back")}
              </Button>
            )}
            {/* After an answer, "Go on" is beside the feedback. */}
            {(practice === null || practice.said === null) && (
              <Button
                onPress={() => {
                  flow?.skip();
                }}
              >
                {t.format(
                  place === STEPS.length
                    ? "tutorial-finish"
                    : practice !== null && practice.round > 1
                      ? "tutorial-go-on"
                      : "tutorial-skip",
                )}
              </Button>
            )}
            <Button
              onPress={() => {
                flow?.end();
              }}
            >
              {t.format("tutorial-end")}
            </Button>
          </div>
        </>
      )}
    </div>
  );
}

function Command({
  id,
  run,
}: {
  readonly id: string;
  readonly run: () => void;
}) {
  useCommand(id, run);
  return null;
}

/** The tutorial's commands: "Continue" and "Say the step again" are there when they do something. */
export function TutorialCommands({
  tutorial,
  onStart,
  onShow,
}: {
  readonly tutorial: TutorialView;
  readonly onStart: (resume: boolean) => void;
  readonly onShow: () => void;
}) {
  const { flow, step, waiting } = tutorial;
  if (flow === null) return null;
  return (
    <>
      <Command
        id="tutorial.start"
        run={() => {
          onStart(false);
        }}
      />
      {(waiting || (step === null && begun(tutorial))) && (
        <Command
          id="tutorial.continue"
          run={() => {
            onStart(true);
          }}
        />
      )}
      <Command id="tutorial.show" run={onShow} />
      {step !== null && (
        <Command
          id="tutorial.sayStep"
          run={() => {
            flow.repeat();
          }}
        />
      )}
    </>
  );
}
