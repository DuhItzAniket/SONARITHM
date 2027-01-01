// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type {
  Client,
  DatasetSummary,
  EffectiveSetting,
  IpcTransport,
} from "@sonarithm/ipc";
import { connect, IpcFailure } from "@sonarithm/ipc";
import { Tab, TabList, TabPanel, Tabs } from "@sonarithm/ui";
import type { Key } from "react-aria-components";
import {
  lazy,
  Suspense,
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { flushSync } from "react-dom";

import type { RoutedAnnouncer } from "../announcer/announcer.ts";
import { useAnnouncementFeed } from "../announcer/feed.ts";
import { AnnouncementLog } from "../announcer/AnnouncementLog.tsx";
import { CommandPalette } from "../commands/CommandPalette.tsx";
import { useCommand, useCommands, useKeymap } from "../commands/context.tsx";
import { useKeymapSettings } from "../commands/useKeymapSettings.ts";
import { KeyboardReference } from "../commands/KeyboardReference.tsx";
import type { Scope } from "../commands/scopes.ts";
import { activeScopes } from "../commands/scopes.ts";
import type { HelpRequest } from "../help/HelpDialog.tsx";
import { HelpDialog } from "../help/HelpDialog.tsx";
import { helpTopic } from "../help/topics.ts";
import { useLocalizer } from "../i18n.ts";
import { Preferences } from "../preferences/Preferences.tsx";
import { flipTarget } from "../profiles/polarity.ts";
import { ProfilesDialog } from "../profiles/ProfilesDialog.tsx";
import { useFlip } from "../profiles/useFlip.ts";
import { ChartImageDialog } from "../calibrate/ChartImageDialog.tsx";
import { LevelCommand, OutputLevel } from "../transport/OutputLevel.tsx";
import { OutputStatus } from "../outputs/OutputStatus.tsx";
import { SendDialog } from "../outputs/SendDialog.tsx";
import { useOutputs } from "../outputs/useOutputs.ts";
import { TransportBar } from "../transport/TransportBar.tsx";
import { CursorReadout } from "../cursor/CursorReadout.tsx";
import { BrailleField } from "../braille/BrailleField.tsx";
import { Explorer } from "../explorer/Explorer.tsx";
import {
  brailleOn,
  sonificationOn,
  speechOn,
  visualOn,
} from "../explorer/effective.ts";
import { ExplorerCommands } from "../explorer/ExplorerCommands.tsx";
import { FunctionCommands } from "../function/FunctionCommands.tsx";
import { FunctionInspector } from "../function/FunctionInspector.tsx";
import { explorerX } from "../plot/calendar.ts";
import { DatasetPlot } from "../plot/DatasetPlot.tsx";
import { useCursor } from "../cursor/useCursor.ts";
import { StreamConnectDialog } from "../streams/StreamConnectDialog.tsx";
import { ListenCommands } from "../streams/ListenCommands.tsx";
import { LiveNote } from "../streams/LiveNote.tsx";
import { newStream, streamRead } from "../streams/model.ts";
import { listenButtonId, StreamsPanel } from "../streams/StreamsPanel.tsx";
import { useListening } from "../streams/useListening.ts";
import { useLiveNotice } from "../streams/useLiveNotice.ts";
import { useStreams } from "../streams/useStreams.ts";
import { DatasetTable } from "../table/DatasetTable.tsx";
import type { FindWhat } from "../table/find.ts";
import { Inspector } from "../inspector/Inspector.tsx";
import { ExportDialog } from "../export/ExportDialog.tsx";
import { OpenFileDialog } from "../open/OpenFileDialog.tsx";
import { dropped, fileName, isImage, isProject } from "../open/model.ts";
import {
  EditorBridge,
  SpecContext,
  useScores,
  useSpecPatches,
  useSpecText,
  useInstruments,
} from "../spec/context.ts";
import { SpecCommands } from "../spec/SpecCommands.tsx";
import { ModeCommands, ModeStatus } from "../spec/mode.tsx";
import {
  datasetRead,
  readsDataset,
  recompileSpeech,
  specRecompiler,
} from "../spec/recompile.ts";
import { SpecStore } from "../spec/store.ts";
import {
  SettingsNoticeList,
  useSettingsNotices,
} from "../settings/SettingsNoticeList.tsx";
import { showTheme } from "./theme.ts";
import { DiscardDialog } from "../project/DiscardDialog.tsx";
import { FileMenu } from "../project/FileMenu.tsx";
import { nothingYet } from "../quick/model.ts";
import { QuickSpecDialog } from "../quick/QuickSpecDialog.tsx";
import { exploreReason, nextStep, playReason } from "../quick/speech.ts";
import {
  focusAfterDialog,
  focusIfLost,
  keepFocusOn,
} from "../project/focus.ts";
import { recentEntries, unavailable } from "../project/model.ts";
import { PickDialog } from "../project/PickDialog.tsx";
import { ProjectPanel } from "../project/ProjectPanel.tsx";
import {
  CloseDataDialog,
  OpenDataList,
  showButtonId,
} from "../project/OpenData.tsx";
import { ProjectPrompts } from "../project/ProjectPrompts.tsx";
import { RelinkDialog, useRelink } from "../project/Relink.tsx";
import { useOpenData } from "../project/useOpenData.ts";
import { useProject } from "../project/useProject.ts";
import { PointsView } from "../points/PointsView.tsx";
import { SUMMARY_CODE } from "../points/model.ts";
import { usePlayheadClock } from "../transport/playhead.ts";
import { useLevelClock } from "../transport/useLevelClock.ts";
import { useTransport } from "../transport/useTransport.ts";
import { VolumeCommands } from "../transport/VolumeCommands.tsx";
import {
  TutorialCommands,
  TutorialOffer,
  TutorialPanel,
} from "../tutorial/TutorialPanel.tsx";
import { useTutorial } from "../tutorial/useTutorial.ts";
import styles from "./App.module.css";
import { ChunkBoundary } from "./ChunkBoundary.tsx";
import { Frame } from "./frame/Frame.tsx";

// The spec editor and the diagnostics list load when their tabs first open, so CodeMirror
// and the JSON parser stay out of the start-up bundle (B05-T03, PB-07).
const SpecEditor = lazy(() => import("../spec/SpecEditor.tsx"));
const DiagnosticsPanel = lazy(() => import("../spec/DiagnosticsPanel.tsx"));
const ChecksPanel = lazy(() => import("../checks/ChecksPanel.tsx"));

/**
 * Start-up facts the host passes before the page loads (`src-tauri/src/gpu.rs`): whether
 * the GPU setting could not be applied this time (B04-T02, F-044).
 */
function startFacts(): { readonly gpuFallback: boolean } {
  const value: unknown = Reflect.get(window, "__SONARITHM_START__");
  const gpuFallback =
    typeof value === "object" &&
    value !== null &&
    Reflect.get(value, "gpuFallback") === true;
  return { gpuFallback };
}

/** The app core's refusal while no Score is compiled (`SNR-APP-090`). */
const NOTHING_TO_EXPLORE = "SNR-APP-090";

type Start =
  | { readonly state: "starting" }
  | { readonly state: "ready"; readonly client: Client }
  | { readonly state: "failed"; readonly detail: string };

/**
 * The app: connects to the app core, which checks the protocol version first (09 §2.2),
 * inside the application frame (B02-T06). The top bar holds the transport (B01-T05); the
 * other regions hold placeholders until their tasks: project tree (B03), plot and table
 * (B04) and inspector (B05). The Status region shows the announcement log (B03-T04).
 */
export function App({
  transport,
  announcer: route,
}: {
  readonly transport: IpcTransport;
  readonly announcer: RoutedAnnouncer;
}) {
  const t = useLocalizer();
  const [start, setStart] = useState<Start>({ state: "starting" });
  const client = start.state === "ready" ? start.client : null;
  // Every UI-side announcement goes through `announcer`, which also logs it (A11Y-24).
  const { log, announcer } = useAnnouncementFeed(client, route);
  // What happened to the settings, said and kept in view (ADR-0017 "Settings notices").
  const settingsNotices = useSettingsNotices(client, announcer);
  const [gpuFallback] = useState(() => startFacts().gpuFallback);
  // Said once the app is ready, and shown in the Status region: the GPU setting applies
  // after a full restart (B04-T02).
  useEffect(() => {
    if (client !== null && gpuFallback) {
      announcer.announce({
        text: t.format("ui-gpu-fallback"),
        assertive: false,
      });
    }
  }, [client, gpuFallback, announcer, t]);
  // Play waits for a compile of corrected data (F-246), unless all audio was stopped
  // meanwhile (A11Y-15).
  const recompiler = useRef<ReturnType<typeof specRecompiler> | null>(null);
  const stops = useRef(0);
  // The tutorial's step about stopping hears of it once it has been done (B07-T01).
  const silenced = useRef<() => void>(() => undefined);
  const beforePlay = useCallback(async () => {
    const before = stops.current;
    await recompiler.current?.settle();
    return stops.current === before;
  }, []);
  const transportView = useTransport(client, beforePlay);
  const playhead = usePlayheadClock(client, transportView.state);
  const registry = useCommands();
  useKeymap(registry);
  // The user's keys and the single-key switch (B03-T09; keyboard §13).
  const reloadKeys = useKeymapSettings(client, registry);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [referenceScopes, setReferenceScopes] = useState<
    readonly Scope[] | null
  >(null);
  useCommand("app.palette", () => {
    setPaletteOpen(true);
  });
  useCommand("help.keyboard", () => {
    setReferenceScopes(activeScopes(document.activeElement).scopes);
  });
  // F1 (keyboard §5.17). Pressed in the help itself it changes nothing.
  const [help, setHelp] = useState<HelpRequest | null>(null);
  useCommand("help.context", () => {
    const place = document.activeElement;
    const inDialog = activeScopes(place).modal === true;
    setHelp((open) => open ?? { topic: helpTopic(place), inDialog });
  });
  // H and F1 in the chart explorer (keyboard §5.4).
  useCommand("help.explorer", () => {
    setHelp((open) => open ?? { topic: "explorer", inDialog: false });
  });
  // Stop all audio from any scope, even in a dialog (A11Y-15, T-13): sonification,
  // earcons and self-voicing, through the app core's `stop_all` (B01-T08).
  useCommand("transport.stopAll", () => {
    stops.current += 1;
    void client
      ?.call({ command: "stop_all" })
      .then((state) => {
        transportView.take(state);
        silenced.current();
      })
      .catch(() => undefined);
  });
  // The dataset the workspace shows: the first open one at the start, then the one opened
  // last or chosen in the Project region (F-300). Rust owns the list (09 §3).
  const [dataset, setDataset] = useState<DatasetSummary | null>(null);
  // Counts the projects the session has held (B05-T09): what follows the project is read
  // again at a new one.
  const [session, setSession] = useState(0);
  useEffect(() => {
    if (client === null) {
      return;
    }
    let live = true;
    client.call({ command: "dataset_list" }).then(
      (reply) => {
        if (live) setDataset(reply.datasets[0] ?? null);
      },
      () => undefined,
    );
    return () => {
      live = false;
    };
  }, [client, session]);
  // A correction, its undo or an import changes a chart's rows: its new summary makes the
  // plot and the table read them again, so the cursor's row is the same point in each view
  // (F-246).
  useEffect(() => {
    if (client === null) return;
    return client.subscribe("app", (event) => {
      if (event.event !== "corrections_changed") return;
      client.call({ command: "dataset_list" }).then(
        (reply) => {
          setDataset(
            (shown) =>
              reply.datasets.find(
                (d) => d.id === shown?.id && d.id === event.dataset,
              ) ?? shown,
          );
        },
        () => undefined,
      );
    });
  }, [client]);
  // The fields the inspector offers for a channel (B05-T02).
  const dataFields = useMemo(
    () => dataset?.fields.map((field) => field.name) ?? [],
    [dataset],
  );
  // The one cursor, Rust's (B04-T06): the table and the readout show it.
  const cursor = useCursor(client);
  // The visual highlight (V, B03-T09): the plot shows the cursor only while it is on.
  const [visual, setVisual] = useState(true);
  // Braille output (B, B03-T10): the braille field says when it is off.
  const [braille, setBraille] = useState(false);
  // Speech (T): text that a screen reader reads by itself follows it too (F-238).
  const [speech, setSpeech] = useState(true);
  // Sonification (S): the level meter says when it is off.
  const [sonification, setSonification] = useState(true);
  // The settings in effect as last read: what a profile makes of them can have changed.
  const [inEffect, setInEffect] = useState<readonly EffectiveSetting[] | null>(
    null,
  );
  // The toggles as the app core has them, at the start and after each change. The UI's own
  // announcements follow speech (T) as the app core's do.
  const showEffective = useCallback(
    (settings: readonly EffectiveSetting[]) => {
      setVisual(visualOn(settings));
      setBraille(brailleOn(settings));
      setSonification(sonificationOn(settings));
      const speaks = speechOn(settings);
      setSpeech(speaks);
      announcer.setSpeech(speaks);
      setInEffect(settings);
    },
    [announcer],
  );
  useEffect(() => {
    if (client === null) {
      return;
    }
    let live = true;
    client.call({ command: "settings_effective" }).then(
      (reply) => {
        if (live) showEffective(reply.settings);
      },
      () => {
        if (live) announcer.setSpeech(null);
      },
    );
    return () => {
      live = false;
    };
    // A project's profile changes the settings in effect.
  }, [client, session, announcer, showEffective]);
  // The chart explorer (B03-T09): its commands are the app's, so the palette reaches them
  // from any tab; "Go to the chart explorer" selects the Plot tab, then focuses it.
  const explorer = useRef<HTMLDivElement>(null);
  const [workspaceTab, setWorkspaceTab] = useState<Key>("plot");
  // Once opened, the Spec tab stays mounted (hidden while another tab shows), so its
  // unapplied edits and their undo history survive a tab switch (B05-T03). Before that it
  // is not mounted, so CodeMirror stays out of the start-up bundle (PB-07).
  const [specOpened, setSpecOpened] = useState(false);
  if (workspaceTab === "spec" && !specOpened) {
    setSpecOpened(true);
  }
  const chunkFailed = (name: string) => (message: string) => (
    <p role="alert" className={styles.error}>
      {t.format("ui-chunk-failed", { name, cause: message })}
    </p>
  );
  useCommand("view.focusExplorer", () => {
    // Render the Plot tab now, so its explorer exists to take the focus.
    flushSync(() => {
      setWorkspaceTab("plot");
    });
    explorer.current?.focus();
  });
  // The query menu (Q; keyboard §7) belongs to the explorer, so asking for it from another
  // tab selects the Plot tab first.
  const [queryOpen, setQueryOpen] = useState(false);
  const openQueryMenu = () => {
    flushSync(() => {
      setWorkspaceTab("plot");
    });
    // The menu opens at its button, which can be below a small window's edge (F-248).
    explorer.current?.parentElement
      ?.querySelector("button[aria-haspopup]")
      ?.scrollIntoView({ block: "nearest" });
    setQueryOpen(true);
  };
  // The one spec store (B05-T03): the editor, the inspector and undo all go through it.
  const spec = useMemo(
    () =>
      client === null
        ? null
        : { store: new SpecStore(client), bridge: new EditorBridge() },
    [client],
  );
  useEffect(() => {
    void spec?.store.refresh().catch(() => undefined);
  }, [spec]);
  // A chart's corrections changed (an edit, an undo or redo, an import): the applied spec is
  // compiled again if it reads that dataset, so Play gives the corrected values; never the
  // editor's unapplied draft. Nothing is said when it succeeds (F-246).
  const playback = useRef(transportView.state);
  useLayoutEffect(() => {
    playback.current = transportView.state;
  });
  const leaving = useRef(false);
  useEffect(() => {
    if (client === null || spec === null) return;
    const { store } = spec;
    const own = specRecompiler(
      store,
      {
        playing: () => playback.current?.status === "playing",
        monitoring: () => playback.current?.live === true,
        leaving: () => leaving.current,
      },
      (news) => {
        const said = recompileSpeech(
          t,
          news,
          playback.current?.loaded === true,
        );
        if (said !== null) announcer.announce(said);
      },
    );
    recompiler.current = own;
    const unsubscribe = client.subscribe("app", (event) => {
      if (
        event.event === "corrections_changed" &&
        readsDataset(store.snapshot().text, event.dataset)
      ) {
        own.request();
      }
    });
    return () => {
      unsubscribe();
      own.cancel();
      recompiler.current = null;
    };
  }, [client, spec, announcer, t]);
  // A compile that waited for live monitoring to end goes on now.
  const monitoring = transportView.state?.live === true;
  useEffect(() => {
    if (!monitoring) recompiler.current?.resume();
  }, [monitoring]);
  // What stands between the data shown and its sound: Play and the explorer say it.
  const specText = useSpecText(spec?.store ?? null);
  // The polarity flip that the listener's profile keeps (SDR-15, B05-T10).
  const flip = useFlip({
    client,
    store: spec?.store ?? null,
    announcer,
    text: specText,
    stamp: inEffect,
    listening: monitoring,
    onEffective: showEffective,
  });
  const flipCurrent = () => {
    const target = flipTarget(specText, cursor);
    if ("field" in target) {
      flip.flip(target.field);
      return;
    }
    announcer.announce({
      text: t.format(`ui-flip-${target.none}`),
      assertive: false,
      error: true,
      passing: true,
    });
  };
  // What is heard, by name: when it changes, the plot's playhead asks again which x value
  // plays when (B04-T04).
  const scores = useScores(spec?.store ?? null);
  const heard = JSON.stringify([
    scores,
    transportView.state?.loaded ?? false,
    transportView.state?.live ?? false,
    transportView.state?.excludedTracks ?? [],
  ]);
  const nothing = nothingYet(
    dataset,
    specText,
    transportView.state?.loaded,
    monitoring,
  );
  // What the explorer's x values are, so that a date is typed as a date.
  const explored = useMemo(
    () => explorerX(specText, dataset?.fields ?? []),
    [specText, dataset],
  );
  // A key the explorer cannot act on yet says why, with speech off too; the next press
  // replaces it.
  const exploreRefused = (error: unknown) => {
    if (!(error instanceof IpcFailure) || error.code !== NOTHING_TO_EXPLORE) {
      return;
    }
    announcer.announce({
      text: exploreReason(t, nothing ?? "no-spec", dataset?.name ?? ""),
      assertive: false,
      error: true,
      passing: true,
    });
  };
  // "Choose what to hear": the first sound of a data file or a function.
  const [quickOpen, setQuickOpen] = useState(false);
  useCommand("data.quickSpec", () => {
    setQuickOpen(true);
  });
  const playButton = useRef<HTMLButtonElement>(null);
  /** The button that made a sound goes away with "No spec yet": Play is the next step. */
  const playNext = () => {
    keepFocusOn(playButton);
  };
  const showSpec = () => {
    flushSync(() => {
      setWorkspaceTab("spec");
    });
  };
  // Whether the spec editor's completion opens while typing (B05-T03): off unless set.
  const [autoComplete, setAutoComplete] = useState(false);
  useEffect(() => {
    if (client === null) return;
    let live = true;
    client.call({ command: "settings_get" }).then(
      (settings) => {
        if (!live) return;
        setAutoComplete(settings.editor.autoComplete);
        showTheme(settings.theme);
      },
      () => undefined,
    );
    return () => {
      live = false;
    };
  }, [client]);
  // Export audio (B05-T05): Ctrl+E, Cmd+E, and the palette.
  const [exportOpen, setExportOpen] = useState(false);
  useCommand("file.export", () => {
    setExportOpen(true);
  });
  const [profilesOpen, setProfilesOpen] = useState(false);
  useCommand("app.profiles", () => {
    setProfilesOpen(true);
  });
  const [preferencesOpen, setPreferencesOpen] = useState(false);
  useCommand("app.preferences", () => {
    setPreferencesOpen(true);
  });
  // A dataset just opened ("Open…", a drop, a calibrated chart image; C01-T13) becomes the
  // one the workspace shows. A chart's template spec is applied as one undoable step and
  // compiled, so the explorer has its tree; the app core has already said its summary,
  // which the announcement history keeps. A data file is said here. Without a template,
  // what to do next is said too: nothing can be heard until a value is chosen.
  const showOpened = useCallback(
    (next: DatasetSummary) => {
      setDataset(next);
      const chart = next.diagnostics.some((d) => d.code === SUMMARY_CODE);
      if (!chart) {
        announcer.announce({
          text: t.format("ui-open-opened", {
            name: next.name,
            rows: { number: next.rows },
          }),
          assertive: false,
        });
      }
      const template = next.chartSpec;
      if (template === null) {
        announcer.announce({ text: nextStep(t, next), assertive: false });
        return;
      }
      if (spec === null) return;
      setWorkspaceTab("plot");
      void spec.store.apply(template).then((outcome) => {
        if (outcome.kind !== "applied") {
          announcer.announce({
            text: t.format("ui-open-template-failed", { name: next.name }),
            assertive: true,
          });
        }
      });
    },
    [announcer, spec, t],
  );
  // The project (B05-T09): New, Open, Save, closing the window, recovery and relinking.
  const projectHeading = useRef<HTMLHeadingElement>(null);
  const keepFocus = useCallback(() => {
    keepFocusOn(projectHeading);
  }, []);
  const project = useProject({
    client,
    announcer,
    onOffersChanged: keepFocus,
    onMoved: () => {
      // A SoundFont's relative path is read from the project's folder when the spec
      // compiles (C04-T04): it plays from now on, or its warning is said now.
      if (spec?.store.snapshot().text?.includes('"soundfont"') === true) {
        recompiler.current?.request("change");
      }
    },
    onLeaving: (on) => {
      leaving.current = on;
      if (!on) recompiler.current?.resume();
    },
    hasDraft: () =>
      spec?.bridge.hasUnapplied(spec.store.snapshot().text) ?? false,
    onReplaced: (next) => {
      recompiler.current?.cancel();
      setSession((count) => count + 1);
      setDataset(null);
      setWorkspaceTab((tab) => (tab === "points" ? "plot" : tab));
      keepFocus();
      void spec?.store.reload().then(
        (report) => {
          // A spec whose data is unavailable cannot compile; opening it has said so.
          if (report === null || report.ok || unavailable(next).length > 0) {
            return;
          }
          const first = report.diagnostics.find((d) => d.severity === "error");
          announcer.announce({
            text: t.format("ui-project-not-compiled", {
              detail: first?.message ?? "",
            }),
            assertive: true,
          });
        },
        () => undefined,
      );
    },
  });
  const { flow, recent } = project;
  // Every open dataset (F-300): the Project region lists them, and a save names them.
  const openData = useOpenData({
    client,
    announcer,
    project: project.project,
    session,
    saved: project.saved,
    specText,
    shown: dataset,
    onClosed: (id, next) => {
      // A compile that waits for corrections would read data that is gone.
      if (readsDataset(specText, id)) recompiler.current?.cancel();
      setDataset((shown) => (shown?.id === id ? next : shown));
    },
  });
  // The tutorial (B07-T01; ADR-0017 "The tutorial"): its data takes the session's place, and
  // its steps are done in the app's own controls.
  const tutorial = useTutorial({
    client,
    announcer,
    projects: flow,
    project: project.project,
    status: transportView.status,
    onDataGone: () => {
      // The person's own data has taken the place of the tutorial's, and of its spec.
      void spec?.store.refresh().catch(() => undefined);
    },
  });
  const tutorialFlow = tutorial.flow;
  useEffect(() => {
    silenced.current = () => tutorialFlow?.silenced();
  }, [tutorialFlow]);
  const tutorialHeading = useRef<HTMLHeadingElement>(null);
  const startTutorial = (resume: boolean) => {
    const opening = resume ? tutorialFlow?.resume() : tutorialFlow?.start();
    void opening?.then((opened) => {
      // The button that started it may be gone; from the palette the focus stays.
      if (!opened) return;
      setStatusTab("tutorial");
      keepFocusOn(tutorialHeading);
    });
  };
  // A step's own buttons go with it: the focus then goes to the next one's title.
  const tutorialStep = useRef(tutorial.step);
  useEffect(() => {
    if (tutorialStep.current === tutorial.step) return;
    tutorialStep.current = tutorial.step;
    keepFocusOn(tutorialHeading);
  }, [tutorial.step]);
  // Nothing is loaded after listening has ended, nor after Undo has brought back the spec
  // that a live setup replaced. The spec is compiled once then, if its data is open, so
  // that Play works again.
  const compileIfSilent = () => {
    const text = spec?.store.snapshot().text ?? null;
    const state = playback.current;
    const read = datasetRead(text);
    if (
      text !== null &&
      streamRead(text) === null &&
      state?.loaded === false &&
      !state.live &&
      !leaving.current &&
      (read === null || openData.datasets.some(({ id }) => id === read))
    ) {
      recompiler.current?.request("change");
    }
  };
  const silent = useRef(compileIfSilent);
  useEffect(() => {
    silent.current = compileIfSilent;
  });
  // The live sound does not follow the spec: said once for each time of listening, at the
  // first change in the Inspector or of the mode. Undo and Apply say it themselves.
  const patches = useSpecPatches(spec?.store ?? null);
  const heardPatches = useRef<number | null>(null);
  useEffect(() => {
    if (!monitoring) {
      heardPatches.current = null;
    } else if (heardPatches.current === null) {
      heardPatches.current = patches;
    } else if (heardPatches.current >= 0 && patches > heardPatches.current) {
      heardPatches.current = -1;
      announcer.announce({ text: t.format("ui-live-edit"), assertive: false });
    }
  }, [monitoring, patches, announcer, t]);
  const wasMonitoring = useRef(false);
  useEffect(() => {
    if (wasMonitoring.current && !monitoring) silent.current();
    wasMonitoring.current = monitoring;
  }, [monitoring]);
  const [discarding, setDiscarding] = useState(false);
  useCommand("file.new", () => {
    void flow?.create();
  });
  useCommand("file.save", () => {
    void flow?.save();
  });
  useCommand("file.saveAs", () => {
    void flow?.saveAs();
  });
  const recentList = useMemo(() => recentEntries(t, recent ?? []), [t, recent]);
  const [recentOpen, setRecentOpen] = useState(false);
  useCommand("file.openRecent", () => {
    setRecentOpen(true);
  });
  const relinking = useRelink(client, announcer, (next, relinked) => {
    flow?.accept(next);
    setDataset((shown) => shown ?? relinked);
    keepFocus();
    recompiler.current?.request("change");
  });
  const missing = project.project === null ? [] : unavailable(project.project);
  const [relinkOpen, setRelinkOpen] = useState(false);
  useCommand("data.relink", () => {
    setRelinkOpen(true);
  });
  // Opens the file at `path`; rejects with the app core's error, which names the file alone
  // (rule 9). `false` when the user cancelled the question about unsaved changes.
  const openPath = useCallback(
    async (path: string): Promise<boolean> => {
      if (client === null) return false;
      if (isProject(path)) {
        return new Promise((resolve, reject) => {
          void flow
            ?.open(path, (cause) => {
              reject(new Error(cause));
            })
            .then(resolve);
        });
      }
      const next = await client.call({
        command: "dataset_open",
        args: { path },
      });
      showOpened(next);
      return true;
    },
    [client, flow, showOpened],
  );
  // "Open…" (C01-T13): Ctrl+O, Cmd+O, and the palette.
  const [openFileOpen, setOpenFileOpen] = useState(false);
  useCommand("file.open", () => {
    setOpenFileOpen(true);
  });
  // A file dropped on the window (`files_dropped`, from the host): the first opens; only
  // file names are said, never the paths (rule 9).
  useEffect(() => {
    if (client === null) return;
    const say = (text: string, assertive: boolean) => {
      announcer.announce({ text, assertive });
    };
    return client.subscribe("app", (event) => {
      if (event.event !== "files_dropped") return;
      const drop = dropped(event.paths);
      if (drop === null) return;
      const name = fileName(drop.path);
      // Assertive: the other files were left out.
      if (drop.more) {
        say(t.format("ui-open-one-at-a-time", { name }), true);
      }
      if (isImage(drop.path)) {
        say(t.format("ui-open-image-refused"), true);
        return;
      }
      openPath(drop.path).catch((error: unknown) => {
        say(error instanceof Error ? error.message : String(error), true);
      });
    });
  }, [client, announcer, openPath, t]);
  // "Open chart image…" (C02-T10): a PNG or JPEG chart, calibrated, then read; the chart
  // becomes the dataset the workspace shows.
  const [chartImageOpen, setChartImageOpen] = useState(false);
  useCommand("chart.openImage", () => {
    setChartImageOpen(true);
  });
  // The correction view (C02-T11): a Points tab for a dataset read from a chart, which
  // carries the extraction summary (10 §5).
  const isChart =
    dataset?.diagnostics.some((d) => d.code === SUMMARY_CODE) ?? false;
  // The Points tab goes when data that is not from a chart is shown.
  const shownTab =
    workspaceTab === "points" && !isChart ? "plot" : workspaceTab;
  const [lastFind, setLastFind] = useState<FindWhat | null>(null);
  // Ctrl+F, Cmd+F by where the focus is (keyboard §5.18); the editor, the explorer and
  // the table have their own commands for it. What it cannot search yet, or at all, is said, with speech
  // off too, and the focus stays.
  const findRefused = (place: string) => {
    announcer.announce({
      text: t.format("ui-find-refused", { place }),
      assertive: false,
      error: true,
      passing: true,
    });
  };
  useCommand("edit.find", () => {
    const region =
      document.activeElement?.closest<HTMLElement>("[data-region]")?.dataset
        .region ?? "workspace";
    const inTable = region === "workspace" && shownTab === "table";
    if (client === null) {
      findRefused("not-started");
    } else if (region === "workspace" && shownTab === "plot") {
      registry.run("nav.findValue");
    } else if (region === "workspace" && shownTab === "spec") {
      registry.run("spec.find");
    } else if (inTable && dataset !== null && dataset.rows > 0) {
      registry.run("table.find");
    } else if (inTable) {
      findRefused("no-rows");
    } else {
      findRefused(region === "workspace" ? String(shownTab) : "elsewhere");
    }
  });
  // Each moves the focus into the Points tab, so it never drops to the page (the
  // cross-lane review of C02-T11).
  const [pointsFocus, setPointsFocus] = useState(0);
  useCommand("view.points", () => {
    if (!isChart) return;
    flushSync(() => {
      setWorkspaceTab("points");
    });
    setPointsFocus((n) => n + 1);
  });
  // "Next point of lowest confidence": the Points tab, then its next stretch point.
  const [nextLowest, setNextLowest] = useState(0);
  useCommand("points.nextLowestConfidence", () => {
    if (!isChart) return;
    flushSync(() => {
      setWorkspaceTab("points");
    });
    setNextLowest((n) => n + 1);
  });
  // Live streams (B06-T06): the connect dialog asks before anything opens (ADR-0012).
  const streams = useStreams(client, specText);
  // The output level (F-239): what the Status region shows, and the answer when asked.
  const heardStream = transportView.state?.liveStream ?? null;
  const level = useLevelClock(client, {
    status: transportView.status,
    loaded: transportView.state?.loaded ?? false,
    liveStream: heardStream,
    liveWaiting: transportView.state?.liveWaiting ?? false,
    quiet: streams.streams.some(({ id, quiet }) => id === heardStream && quiet),
    sonification,
    sound: heard,
  });
  const [statusTab, setStatusTab] = useState<Key>("announcements");
  // The Checks tab (C05-T11) loads when it first opens; its heading then takes the focus.
  const checksHeading = useRef<HTMLHeadingElement>(null);
  useCommand("view.checks", () => {
    setStatusTab("checks");
    focusAfterDialog(() => checksHeading.current);
  });
  const liveNotices = useLiveNotice({ client, announcer, live: monitoring });
  const listening = useListening({
    client,
    announcer,
    transport: transportView,
    store: spec?.store ?? null,
    beforePlay,
    dropCompile: () => recompiler.current?.drop() ?? (() => undefined),
    onRestored: () => {
      silent.current();
    },
    starting: liveNotices.starting,
  });
  const listenButton = (id: string) => () =>
    document.getElementById(listenButtonId(id));
  const instruments = useInstruments(spec?.store ?? null);
  const outputs = useOutputs(client, announcer);
  const [sendOpen, setSendOpen] = useState(false);
  useCommand("output.send", () => {
    setSendOpen(true);
  });
  useCommand("output.stop", () => {
    outputs.stop(null);
  });
  const [connectOpen, setConnectOpen] = useState(false);
  useCommand("stream.connect", () => {
    setConnectOpen(true);
  });

  useEffect(() => {
    let live = true;
    connect(transport).then(
      (client) => {
        if (live) setStart({ state: "ready", client });
      },
      (error: unknown) => {
        if (live) {
          const detail = error instanceof Error ? error.message : "";
          setStart({ state: "failed", detail });
        }
      },
    );
    return () => {
      live = false;
    };
  }, [transport]);

  const startText =
    start.state === "failed" ? (
      <p role="alert" className={styles.error}>
        {t.format("ui-start-failed", { detail: start.detail })}
      </p>
    ) : (
      <p className={styles.status} data-state={start.state}>
        {start.state === "ready"
          ? t.format("ui-workspace-empty")
          : t.format("ui-starting")}
      </p>
    );

  return (
    <SpecContext value={spec}>
      <Frame
        // The offer of the tutorial is the region's first control, so it has to be there.
        startIn={start.state === "ready" && tutorial.ready ? "project" : null}
        top={
          <>
            <FileMenu
              recent={recentList}
              onOpenRecent={(index) => {
                void flow?.openRecent(index);
              }}
            />
            {/* The File menu comes first, but F6 lands on Play (keyboard §3). */}
            <div data-lands-first="" data-help="transport">
              <TransportBar
                transport={transportView}
                nothing={
                  nothing === null ||
                  nothing === "other-data" ||
                  nothing === "live"
                    ? null
                    : playReason(t, nothing)
                }
                announcer={announcer}
                playRef={playButton}
                onLiveStopped={(id) => {
                  setStatusTab("streams");
                  focusIfLost(() => listenButton(id)() ?? playButton.current);
                }}
              />
            </div>
          </>
        }
        project={
          <ProjectPanel
            project={project.project}
            offers={project.offers}
            headingRef={projectHeading}
            onRecover={(id) => {
              void flow?.recover(id);
            }}
            onDiscard={() => {
              setDiscarding(true);
            }}
            onRelink={relinking.start}
          >
            <TutorialOffer
              tutorial={tutorial}
              onStart={startTutorial}
              onRefuse={() => {
                tutorialFlow?.refuse();
                keepFocus();
              }}
            />
            <OpenDataList
              datasets={openData.datasets}
              labels={openData.labels}
              shown={dataset?.id ?? null}
              onShow={setDataset}
              onClose={(id) => {
                openData.close(id, (next) => {
                  focusIfLost(() =>
                    next === null
                      ? projectHeading.current
                      : document.getElementById(showButtonId(next.id)),
                  );
                });
              }}
            />
            {dataset === null && (
              <p className={styles.status}>{t.format("ui-workspace-empty")}</p>
            )}
          </ProjectPanel>
        }
        workspace={
          <Tabs
            selectedKey={shownTab}
            onSelectionChange={setWorkspaceTab}
            // The editor scrolls, not the workspace, so the tabs stay in view (F-236).
            fill={workspaceTab === "spec"}
          >
            <TabList label={t.format("ui-region-workspace")}>
              <Tab id="plot">{t.format("ui-tab-plot")}</Tab>
              <Tab id="table">{t.format("ui-tab-table")}</Tab>
              <Tab id="spec">{t.format("ui-tab-spec")}</Tab>
              {isChart && <Tab id="points">{t.format("ui-tab-points")}</Tab>}
            </TabList>
            <TabPanel id="plot">
              <LiveNote live={monitoring} name={dataset?.name ?? null} />
              {client !== null && dataset !== null ? (
                <>
                  <Explorer
                    client={client}
                    dataset={dataset}
                    cursor={cursor}
                    surface={explorer}
                    x={explored}
                    nothing={
                      nothing === null
                        ? null
                        : exploreReason(t, nothing, dataset.name)
                    }
                    onRefused={exploreRefused}
                    queryOpen={queryOpen}
                    onQueryOpenChange={setQueryOpen}
                  />
                  {/* The one cursor's braille line (B03-T10). It stays mounted when
                      braille is off, so the focus never falls to the page (#513 review). */}
                  <BrailleField
                    client={client}
                    braille={cursor?.braille ?? null}
                    on={braille}
                  />
                  <DatasetPlot
                    client={client}
                    dataset={dataset}
                    cursor={cursor}
                    highlight={visual}
                    announcer={announcer}
                    playhead={playhead}
                    heard={heard}
                  />
                </>
              ) : (
                startText
              )}
            </TabPanel>
            <TabPanel id="table" data-help="table">
              <LiveNote live={monitoring} name={dataset?.name ?? null} />
              {client !== null && dataset !== null ? (
                <DatasetTable
                  client={client}
                  dataset={dataset}
                  announcer={announcer}
                  cursor={cursor}
                  lastFind={lastFind}
                  onFind={setLastFind}
                />
              ) : (
                startText
              )}
            </TabPanel>
            <TabPanel id="spec" shouldForceMount={specOpened} data-help="spec">
              {client !== null ? (
                <ChunkBoundary
                  fallback={chunkFailed(t.format("ui-spec-editor"))}
                  onError={() => {
                    spec?.bridge.markUnavailable();
                  }}
                >
                  <Suspense
                    fallback={
                      <p className={styles.status}>
                        {t.format("ui-spec-loading")}
                      </p>
                    }
                  >
                    <SpecEditor
                      announcer={announcer}
                      speech={speech}
                      autoComplete={autoComplete}
                    />
                  </Suspense>
                </ChunkBoundary>
              ) : (
                startText
              )}
            </TabPanel>
            {isChart && client !== null && dataset !== null && (
              <TabPanel id="points" data-help="points">
                <LiveNote live={monitoring} name={dataset.name} />
                <PointsView
                  // A new dataset is a new view: nothing of the last one's points remains.
                  key={dataset.id}
                  client={client}
                  dataset={dataset}
                  announcer={announcer}
                  cursor={cursor}
                  nextLowestRequest={nextLowest}
                  tableFocusRequest={pointsFocus}
                />
              </TabPanel>
            )}
          </Tabs>
        }
        inspector={
          client === null ? (
            <p className={styles.status}>{t.format("ui-inspector-empty")}</p>
          ) : (
            <>
              {/* The spec's settings (B05-T02), then the shown dataset's sections: the
                  function and the audification calculator (C03-T08b). */}
              <Inspector
                announcer={announcer}
                dataFields={dataFields}
                flip={flip}
              />
              {dataset !== null && (
                <FunctionInspector
                  client={client}
                  dataset={dataset}
                  cursor={cursor}
                  announcer={announcer}
                  listening={monitoring}
                  onMade={playNext}
                />
              )}
            </>
          )
        }
        status={
          <>
            <div className={styles.statusLine}>
              {/* It keeps its place without a spec, so the meter never moves. */}
              <div className={styles.modeSlot}>
                <ModeStatus className={styles.status ?? ""} />
              </div>
              <OutputLevel clock={level} />
              <OutputStatus outputs={outputs} listening={monitoring} />
            </div>
            <CursorReadout cursor={cursor} />
            <SettingsNoticeList
              notices={settingsNotices.shown}
              onDismiss={settingsNotices.dismiss}
            />
            {gpuFallback && (
              <p className={styles.status}>{t.format("ui-gpu-fallback")}</p>
            )}
            <Tabs selectedKey={statusTab} onSelectionChange={setStatusTab}>
              <TabList label={t.format("ui-region-status")}>
                <Tab id="announcements">{t.format("ui-tab-announcements")}</Tab>
                <Tab id="diagnostics">{t.format("ui-tab-diagnostics")}</Tab>
                <Tab id="checks">{t.format("ui-tab-checks")}</Tab>
                <Tab id="streams">{t.format("ui-tab-streams")}</Tab>
                <Tab id="tutorial">{t.format("ui-tab-tutorial")}</Tab>
              </TabList>
              <TabPanel id="announcements" data-help="announcements">
                <AnnouncementLog entries={log} />
              </TabPanel>
              <TabPanel id="diagnostics" data-help="diagnostics">
                <ChunkBoundary
                  fallback={chunkFailed(t.format("ui-tab-diagnostics"))}
                >
                  <Suspense
                    fallback={
                      <p className={styles.status}>
                        {t.format("ui-no-diagnostics")}
                      </p>
                    }
                  >
                    <DiagnosticsPanel
                      announcer={announcer}
                      showSpec={showSpec}
                    />
                  </Suspense>
                </ChunkBoundary>
              </TabPanel>
              <TabPanel id="checks" data-help="checks">
                <ChunkBoundary
                  fallback={chunkFailed(t.format("ui-tab-checks"))}
                >
                  <Suspense
                    fallback={
                      <p className={styles.status}>
                        {t.format("ui-checks-none", { state: "loading" })}
                      </p>
                    }
                  >
                    {client !== null && (
                      <ChecksPanel
                        client={client}
                        announcer={announcer}
                        showSpec={showSpec}
                        headingRef={checksHeading}
                      />
                    )}
                  </Suspense>
                </ChunkBoundary>
              </TabPanel>
              <TabPanel id="streams" data-help="streams">
                <StreamsPanel
                  client={client}
                  streams={streams.streams}
                  transport={transportView.state}
                  notices={liveNotices.notices}
                  onListen={listening.toggle}
                  onChange={streams.set}
                  announcer={announcer}
                />
              </TabPanel>
              <TabPanel id="tutorial" data-help="tutorial">
                <TutorialPanel
                  tutorial={tutorial}
                  headingRef={tutorialHeading}
                  onStart={startTutorial}
                />
              </TabPanel>
            </Tabs>
          </>
        }
      />
      <TutorialCommands
        tutorial={tutorial}
        onStart={startTutorial}
        onShow={() => {
          setStatusTab("tutorial");
          focusAfterDialog(() => tutorialHeading.current);
        }}
      />
      <VolumeCommands
        client={client}
        announcer={announcer}
        onVolumeChange={() => {
          level.volumeChanged(performance.now() / 1000);
        }}
      />
      <ExplorerCommands
        client={client}
        announcer={announcer}
        onEffective={showEffective}
        onQueryMenu={openQueryMenu}
        onFlip={flipCurrent}
        onRefused={exploreRefused}
        onMoved={(result) => {
          tutorialFlow?.moved(result);
        }}
        onWhere={() => {
          tutorialFlow?.asked();
        }}
        refusal={
          client === null
            ? t.format("ui-find-refused", { place: "not-started" })
            : nothing === null || nothing === "other-data"
              ? null
              : exploreReason(t, nothing, dataset?.name ?? "")
        }
        searches={
          nothing === "other-data"
            ? (openData.datasets
                .filter(({ id }) => readsDataset(specText, id))
                .map(({ id, name }) => openData.labels.get(id) ?? name)[0] ??
              null)
            : null
        }
        x={explored}
      />
      <SpecCommands
        announcer={announcer}
        showSpec={showSpec}
        live={monitoring}
        onStepped={compileIfSilent}
      />
      <ModeCommands announcer={announcer} />
      <LevelCommand
        clock={level}
        client={client}
        device={transportView.state?.device ?? null}
        announcer={announcer}
      />
      <FunctionCommands
        client={client}
        announcer={announcer}
        speech={speech}
        // A function opened with "New function…" (C03-T08b) becomes the shown dataset;
        // the Inspector asks the app core for its critical points by the dataset's ID.
        onOpened={(next) => {
          setDataset(next.dataset);
          announcer.announce({
            text: nextStep(t, next.dataset),
            assertive: false,
          });
        }}
      />
      <QuickSpecDialog
        dataset={dataset}
        client={client}
        listening={monitoring}
        announcer={announcer}
        isOpen={quickOpen}
        onClose={() => {
          setQuickOpen(false);
        }}
        onMade={playNext}
      />
      <ExportDialog
        client={client}
        announcer={announcer}
        isOpen={exportOpen}
        onOpenChange={setExportOpen}
        suggestedName={dataset?.name ?? t.format("ui-export-default-name")}
      />
      <SendDialog
        client={client}
        announcer={announcer}
        outputs={outputs}
        silent={transportView.state?.loaded !== true}
        isOpen={sendOpen}
        onOpenChange={setSendOpen}
      />
      <StreamConnectDialog
        client={client}
        isOpen={connectOpen}
        onOpenChange={setConnectOpen}
        onConnected={(next) => {
          // What to do next with a new stream: its "Listen live" has the focus.
          const added = newStream(streams.streams, next);
          streams.set(next);
          if (added === null) return;
          setStatusTab("streams");
          focusAfterDialog(listenButton(added.id));
        }}
      />
      <ListenCommands
        client={client}
        announcer={announcer}
        streams={streams.streams}
        heard={transportView.state?.liveStream ?? null}
        listening={listening}
        connect={() => {
          setConnectOpen(true);
        }}
        showStreams={(id) => {
          setStatusTab("streams");
          focusAfterDialog(listenButton(id));
        }}
      />
      <OpenFileDialog
        isOpen={openFileOpen}
        onClose={() => {
          setOpenFileOpen(false);
        }}
        onOpen={openPath}
      />
      <PickDialog
        title={t.format("ui-file-recent-title")}
        empty={t.format("ui-file-recent-none")}
        items={recentList.map(({ index, label }) => ({
          id: index,
          text: label,
        }))}
        isOpen={recentOpen}
        onClose={() => {
          setRecentOpen(false);
        }}
        onPick={(id) => {
          void flow?.openRecent(Number(id));
        }}
      />
      <PickDialog
        title={t.format("ui-relink-choose")}
        empty={t.format("ui-relink-none")}
        items={missing.map(({ id, name }) => ({ id, text: name }))}
        isOpen={relinkOpen}
        onClose={() => {
          setRelinkOpen(false);
        }}
        onPick={(id) => {
          relinking.start(String(id));
        }}
      />
      <RelinkDialog relinking={relinking} />
      <DiscardDialog
        isOpen={discarding}
        sessions={project.offers.length}
        onAnswer={(discard) => {
          setDiscarding(false);
          if (discard) project.discardOffers();
          // The button that asked may be folded away by now.
          else keepFocus();
        }}
      />
      <ProjectPrompts
        flow={flow}
        project={project.project}
        prompt={project.prompt}
        saved={project.saved}
        data={openData}
      />
      {/* Over a save dialog, that one shows the question. */}
      <CloseDataDialog
        question={project.prompt === null ? openData.question : null}
        onAnswer={openData.answer}
      />
      <Preferences
        client={client}
        announcer={announcer}
        isOpen={preferencesOpen}
        onOpenChange={setPreferencesOpen}
        onKeysChange={reloadKeys}
        onVolumeChange={() => {
          level.volumeChanged(performance.now() / 1000);
        }}
        onSaved={(settings) => {
          setAutoComplete(settings.editor.autoComplete);
          showTheme(settings.theme);
        }}
        braille={braille}
        onEffective={showEffective}
        onProfiles={() => {
          setProfilesOpen(true);
        }}
        // The name beside the button follows a choice in the dialog over this one.
        profilesOpen={profilesOpen}
      />
      {/* After Preferences, so that it opens over it. */}
      <ProfilesDialog
        client={client}
        announcer={announcer}
        isOpen={profilesOpen}
        onOpenChange={setProfilesOpen}
        instruments={instruments
          .filter(({ kind }) => kind === "library")
          .map(({ name }) => name)}
        onEffective={showEffective}
        onKeysChange={reloadKeys}
        onSoundChange={() => {
          recompiler.current?.request("change");
        }}
      />
      {client !== null && (
        <ChartImageDialog
          client={client}
          announcer={announcer}
          isOpen={chartImageOpen}
          onClose={() => {
            setChartImageOpen(false);
          }}
          onOpened={showOpened}
        />
      )}
      <CommandPalette
        isOpen={paletteOpen}
        onOpenChange={setPaletteOpen}
        announcer={announcer}
      />
      <HelpDialog
        request={help}
        onClose={() => {
          setHelp(null);
        }}
      />
      <KeyboardReference
        scopes={referenceScopes}
        onClose={() => {
          setReferenceScopes(null);
        }}
      />
    </SpecContext>
  );
}
