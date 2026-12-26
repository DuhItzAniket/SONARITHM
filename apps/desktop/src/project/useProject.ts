// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Localizer } from "@sonarithm/i18n";
import type {
  AutosaveInfo,
  Client,
  ProjectSummary,
  RecentProject,
} from "@sonarithm/ipc";
import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";

import type { Announcer } from "../announcer/announcer.ts";
import { useLocalizer } from "../i18n.ts";
import { reopenedText, streamRead } from "../streams/model.ts";
import { closeWindow, projectPort } from "./client.ts";
import type { FlowEvents, FlowSnapshot } from "./flow.ts";
import { ProjectFlow } from "./flow.ts";
import { windowTitle } from "./model.ts";
import { outcomeSpeech } from "./speech.ts";

/**
 * How long after the start the recovery offer is shown and said. A polite announcement
 * made at the same moment as another replaces it, and the first one must be heard; and the
 * focus, which starts on the region's first control, must never land on "Recover".
 */
const OFFER_AFTER_MS = 1000;

const NOTHING: FlowSnapshot = {
  project: null,
  prompt: null,
  saved: new Set(),
};
const noop = () => () => undefined;
/** Until the first effect connects the flow to the view. */
const SILENT: FlowEvents = {
  report: () => undefined,
  replaced: () => undefined,
  moved: () => undefined,
  leaving: () => undefined,
};

/**
 * How to hear the live stream that the session's spec plays, in words; `null` for a spec
 * that plays none, or when the app core does not say.
 */
async function readStream(
  client: Client | null,
  t: Localizer,
): Promise<string | null> {
  if (client === null) return null;
  try {
    const { text } = await client.call({ command: "spec_get" });
    const saved = streamRead(text);
    if (saved === null) return null;
    const { streams } = await client.call({ command: "stream_list" });
    return reopenedText(
      t,
      saved,
      streams.some(({ playable }) => playable),
    );
  } catch {
    return null;
  }
}

/** The project as the views see it, and the flow that changes it. */
export interface ProjectView extends FlowSnapshot {
  readonly flow: ProjectFlow | null;
  /** The recent projects, most recent first; `null` until they are read. */
  readonly recent: readonly RecentProject[] | null;
  /** Work earlier sessions left, newest first. */
  readonly offers: readonly AutosaveInfo[];
  /** Deletes the work earlier sessions left. */
  readonly discardOffers: () => void;
}

/**
 * Connects the project flow to the app core and the window (B05-T09): the project follows
 * `project_changed`, each outcome is said once, `close_requested` is acknowledged at once
 * and answered when the user has decided, and the window's title names the project.
 */
export function useProject({
  client,
  announcer,
  hasDraft,
  onReplaced,
  onMoved,
  onLeaving,
  onOffersChanged,
}: {
  readonly client: Client | null;
  readonly announcer: Announcer;
  /** Whether the Spec tab has edits that are not applied. */
  readonly hasDraft: () => boolean;
  /** The session is another project now: every view reads it again. */
  readonly onReplaced: (project: ProjectSummary) => void;
  /** The project has another file, perhaps in another folder. */
  readonly onMoved: () => void;
  /** The session is about to be replaced or closed, or (`false`) that is over. */
  readonly onLeaving: (on: boolean) => void;
  /** Offers were used or deleted, so the button that had the focus may have gone. */
  readonly onOffersChanged: () => void;
}): ProjectView {
  const t = useLocalizer();
  const [recent, setRecent] = useState<readonly RecentProject[] | null>(null);
  const [offers, setOffers] = useState<readonly AutosaveInfo[]>([]);
  // The announcer changes with the client; an effect that runs once speaks with the latest.
  const speaker = useRef(announcer);
  const after = useRef(onOffersChanged);
  const leaving = useRef(onLeaving);
  useEffect(() => {
    speaker.current = announcer;
    after.current = onOffersChanged;
    leaving.current = onLeaving;
  });

  const readRecent = useCallback(() => {
    client?.call({ command: "project_recent" }).then(
      (reply) => {
        setRecent(reply.projects);
      },
      () => undefined,
    );
  }, [client]);
  const readOffers = useCallback(() => {
    client?.call({ command: "project_recovery" }).then(
      (reply) => {
        setOffers(reply.autosaves);
        after.current();
      },
      () => undefined,
    );
  }, [client]);

  const flow = useMemo(
    () =>
      client === null
        ? null
        : new ProjectFlow(projectPort(client), SILENT, () => false),
    [client],
  );
  useEffect(() => {
    flow?.listen(
      {
        report: (outcome) => {
          if (outcome.kind === "opened" || outcome.kind === "recovered") {
            // One message with the stream it plays, so none of it is lost.
            void readStream(client, t).then((stream) => {
              announcer.announce(outcomeSpeech(t, outcome, stream));
            });
          } else {
            announcer.announce(outcomeSpeech(t, outcome));
          }
          // An open that failed may have found that the file is gone.
          if (outcome.kind !== "answerFirst") readRecent();
          if (outcome.kind.startsWith("recover")) readOffers();
        },
        replaced: onReplaced,
        moved: onMoved,
        leaving: onLeaving,
      },
      hasDraft,
    );
  });
  const snapshot = useSyncExternalStore(
    flow?.subscribe ?? noop,
    flow?.snapshot ?? (() => NOTHING),
  );

  useEffect(() => {
    if (client === null || flow === null) return;
    const stop = client.subscribe("app", (event) => {
      if (event.event === "project_changed") flow.accept(event.project);
      if (event.event !== "close_requested") return;
      void flow
        .mayClose(() => {
          void closeWindow("asking").catch(() => undefined);
        })
        .then(async (may) => {
          if (!may) return;
          leaving.current(true);
          try {
            await closeWindow("close");
          } catch {
            // The window stays.
            leaving.current(false);
          }
        })
        .catch(() => undefined);
    });
    projectPort(client)
      .current()
      .then(
        (project) => {
          // An event that came first is newer.
          if (flow.snapshot().project === null) flow.accept(project);
        },
        () => undefined,
      );
    readRecent();
    return stop;
  }, [client, flow, readRecent]);

  // The offer, once at start: read, then said politely, and the focus stays where it is.
  useEffect(() => {
    if (client === null) return;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let live = true;
    client.call({ command: "project_recovery" }).then(
      ({ autosaves }) => {
        if (!live || autosaves.length === 0) return;
        timer = setTimeout(() => {
          setOffers(autosaves);
          speaker.current.announce({
            text: t.format("ui-recovery-announce", {
              count: { number: autosaves.length },
            }),
            assertive: false,
            // SONARITHM did not close properly, and work may be lost.
            error: true,
          });
        }, OFFER_AFTER_MS);
      },
      () => undefined,
    );
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [client, t]);

  const { project } = snapshot;
  useEffect(() => {
    document.title = windowTitle(t, project);
  }, [t, project]);

  const discardOffers = useCallback(() => {
    client?.call({ command: "project_discard_recovery" }).then(
      (reply) => {
        setOffers(reply.autosaves);
        after.current();
        speaker.current.announce({
          text: t.format("ui-recovery-discarded"),
          assertive: false,
        });
      },
      (error: unknown) => {
        speaker.current.announce({
          text: error instanceof Error ? error.message : String(error),
          assertive: true,
        });
      },
    );
  }, [client, t]);

  return { ...snapshot, flow, recent, offers, discardOffers };
}
