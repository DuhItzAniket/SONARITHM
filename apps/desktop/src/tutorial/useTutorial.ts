// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Client, ProjectSummary } from "@sonarithm/ipc";
import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";

import type { Announcer } from "../announcer/announcer.ts";
import { useCommands } from "../commands/context.tsx";
import { keyOf } from "../commands/keys.ts";
import { useLocalizer } from "../i18n.ts";
import { changeSettings } from "../preferences/settings.ts";
import type { ProjectFlow } from "../project/flow.ts";
import type { ShownStatus } from "../transport/machine.ts";
import type { TutorialPort, TutorialSnapshot } from "./flow.ts";
import { TutorialFlow } from "./flow.ts";
import { speechText } from "./texts.ts";

const NOTHING: TutorialSnapshot = { saved: null, step: null, waiting: false };
const noop = () => () => undefined;
/** Until the first effect connects the flow to the view. */
const SILENT: TutorialPort = {
  open: () => Promise.resolve(false),
  save: () => undefined,
  say: () => undefined,
};

/** The tutorial as the views see it, and the flow that moves it. */
export interface TutorialView extends TutorialSnapshot {
  readonly flow: TutorialFlow | null;
  /** The settings were read, or could not be, so the offer is there if there is one. */
  readonly ready: boolean;
}

/**
 * Connects the tutorial to the app (B07-T01): its place is in the settings, its data is a
 * project of the app core's, and it follows the playback. What it says waits until nothing
 * sounds. It says once, after the first sound of a new installation, that the volume starts
 * low (HS-03); in its own step about the level it says that in its own words.
 */
export function useTutorial({
  client,
  announcer,
  projects,
  project,
  status,
  onDataGone,
}: {
  readonly client: Client | null;
  readonly announcer: Announcer;
  readonly projects: ProjectFlow | null;
  readonly project: ProjectSummary | null;
  readonly status: ShownStatus;
  /** The tutorial's data and its spec have gone from the session. */
  readonly onDataGone: () => void;
}): TutorialView {
  const t = useLocalizer();
  const registry = useCommands();
  const [ready, setReady] = useState(false);
  /** A saved project was open when the tutorial took its place. */
  const hadProject = useRef(false);
  /** Whether the person has still to hear that the volume starts low. */
  const firstLevel = useRef(false);

  const latest = useRef(announcer);
  useEffect(() => {
    latest.current = announcer;
  });
  const say = useCallback((text: string) => {
    latest.current.announce({ text, assertive: false, afterSound: true });
  }, []);
  const flow = useMemo(
    () => (client === null ? null : new TutorialFlow(SILENT)),
    [client],
  );
  useEffect(() => {
    if (client === null) return;
    flow?.listen({
      open: async () => {
        if (projects === null) return false;
        const { project: before } = projects.snapshot();
        const opened = await projects.tutorial();
        if (opened && before?.tutorial !== true) {
          hadProject.current = (before?.fileName ?? null) !== null;
        }
        return opened;
      },
      save: (tutorial) => {
        // Settings that cannot be saved apply until the app closes, and the app core says so.
        changeSettings(client, (current) => ({ ...current, tutorial })).catch(
          () => undefined,
        );
      },
      say: (speech) => {
        say(speechText(t, registry, speech, hadProject.current));
      },
    });
  });

  useEffect(() => {
    if (client === null || flow === null) return;
    let live = true;
    client
      .call({ command: "settings_get" })
      .then(
        (settings) => {
          if (!live) return;
          firstLevel.current = settings.audio.firstLevel;
          flow.load(settings.tutorial);
        },
        () => undefined,
      )
      .finally(() => {
        if (live) setReady(true);
      });
    const stop = client.subscribe("app", (event) => {
      if (event.event === "playback_finished") flow.finished();
    });
    return () => {
      live = false;
      stop();
    };
  }, [client, flow]);

  // The data: whether it is still the tutorial's.
  const tutorial = project?.tutorial ?? false;
  const spec = (project?.activeSpec ?? null) !== null;
  const own = project?.unsavedWork === true && spec;
  const was = useRef(false);
  const gone = useRef(onDataGone);
  useEffect(() => {
    gone.current = onDataGone;
  });
  useEffect(() => {
    // An edited tutorial keeps its spec: there is nothing to read again.
    if (was.current && !tutorial && !spec) gone.current();
    was.current = tutorial;
    flow?.data(tutorial, own);
  }, [flow, tutorial, own, spec]);

  // The playback.
  const before = useRef(status);
  useEffect(() => {
    const ended = before.current === "playing" && status !== "playing";
    before.current = status;
    const step = flow?.snapshot().step ?? null;
    flow?.transport(status === "playing");
    if (!ended) return;
    if (status === "stopped") flow?.stopped();
    if (!firstLevel.current || client === null) return;
    firstLevel.current = false;
    // Someone who has changed the volume meanwhile knows it: the app core has noted that.
    let owed = false;
    changeSettings(client, (current) => {
      owed = current.audio.firstLevel;
      return { ...current, audio: { ...current.audio, firstLevel: false } };
    }).then(
      () => {
        if (!owed || step === "level") return;
        say(
          t.format("tutorial-first-level", {
            key: keyOf(registry, "app.palette") ?? "none",
          }),
        );
      },
      () => undefined,
    );
  }, [client, flow, registry, say, status, t]);

  const snapshot = useSyncExternalStore(
    flow?.subscribe ?? noop,
    flow?.snapshot ?? (() => NOTHING),
  );
  return { ...snapshot, flow, ready };
}
