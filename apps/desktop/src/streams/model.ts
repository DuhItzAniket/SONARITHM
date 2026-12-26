// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

/**
 * What the stream views work out from what the app core says ("Listen live"; ADR-0017).
 * Which field to hear, its range and the time field are the app core's suggestion; the UI
 * has no rule of its own for them.
 */
import type { Localizer } from "@sonarithm/i18n";
import type {
  StreamFieldInfo,
  StreamFieldsInfo,
  StreamInfo,
  TransportState,
} from "@sonarithm/ipc";

/** The streams that are open: a stopped one is gone. */
export function openStreams(
  streams: readonly StreamInfo[],
): readonly StreamInfo[] {
  return streams.filter((stream) => stream.connection !== "stopped");
}

/** A stream's name: its target, and its topic when it has one, as two can share a broker. */
export function streamName(
  t: Localizer,
  { target, topic }: Pick<StreamInfo, "target" | "topic">,
): string {
  return topic === null
    ? target
    : t.format("ui-stream-name", { target, topic });
}

/**
 * What to do to hear the stream that a project just opened plays. SONARITHM never connects
 * by itself (ADR-0012), but a connection stays open when the project changes.
 */
export function reopenedText(
  t: Localizer,
  saved: SavedStream,
  connected: boolean,
): string {
  return t.format("ui-project-plays-stream", {
    name: streamName(t, saved),
    // A file is saved by its name alone, so its folder has to be given again.
    state: connected
      ? "connected"
      : saved.transport === "tail"
        ? "file"
        : "closed",
  });
}

/**
 * The stream that a connection added: the one that was not there before. It need not be the
 * last, since the list is in the order of the IDs, where `s10` comes before `s2`.
 */
export function newStream(
  before: readonly StreamInfo[],
  after: readonly StreamInfo[],
): StreamInfo | null {
  const known = new Set(before.map(({ id }) => id));
  return after.find(({ id }) => !known.has(id)) ?? null;
}

/** A stream as a spec names it: where it connects, never with a folder or a password. */
export interface SavedStream {
  readonly transport: string;
  readonly target: string;
  readonly topic: string | null;
}

/** The stream a spec plays, as the project saves it; `null` when it plays none. */
export function streamRead(text: string | null): SavedStream | null {
  if (text === null) return null;
  try {
    const spec = JSON.parse(text) as {
      data?: { source?: Record<string, unknown> | null } | null;
    } | null;
    const source = spec?.data?.source;
    if (source?.kind !== "stream") return null;
    const target = source.url ?? source.path ?? source.port;
    return {
      transport: typeof source.transport === "string" ? source.transport : "",
      target:
        typeof target === "string" || typeof target === "number"
          ? String(target)
          : "",
      topic: typeof source.topic === "string" ? source.topic : null,
    };
  } catch {
    return null;
  }
}

/** Whether `stream` is the one listened to, and how; `null` when it is not. */
export function listeningTo(
  state: Pick<
    TransportState,
    "live" | "liveStream" | "liveWaiting" | "loaded" | "status"
  > | null,
  id: string,
): "playing" | "waiting" | "paused" | null {
  if (state?.live !== true || state.liveStream !== id) return null;
  if (state.status !== "playing") return "paused";
  // It also waits for "Listening live…" to be said; the data has come by then.
  return state.liveWaiting && !state.loaded ? "waiting" : "playing";
}

/** The fields that can be heard: those with numbers, of which at least one has come. */
export function heardFields(
  info: StreamFieldsInfo,
): readonly StreamFieldInfo[] {
  return info.fields.filter(
    ({ kind, domain }) => kind === "number" && domain !== null,
  );
}

/** The fields that can be the time. */
export function timeFields(info: StreamFieldsInfo): readonly StreamFieldInfo[] {
  return info.fields.filter(({ time }) => time);
}

/** Whether the rows have shown that nothing in them can be heard. */
export function nothingToHear(info: StreamFieldsInfo): boolean {
  return (
    info.fields.length > 0 && info.fields.every(({ kind }) => kind !== "number")
  );
}
