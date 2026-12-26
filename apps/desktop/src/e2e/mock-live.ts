// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type {
  LiveSound,
  MockHandlers,
  StreamFieldInfo,
  StreamInfo,
  StreamOfferInfo,
  TransportState,
} from "@sonarithm/ipc";
import { IpcFailure } from "@sonarithm/ipc";

/** What the mock streams need of the rest of the mock host. */
export interface LiveSession {
  transport(): TransportState;
  /** Changes the transport and sends the clock, as the app core does without a command. */
  change(next: Partial<TransportState>): void;
  /** Drops the compiled Score: nothing of it plays or is explored any more. */
  unload(): void;
  spec(): string | null;
  /** Sets the spec as one undoable edit, its mode unsaid (`spec_live`). */
  setSpec(text: string): { text: string | null; undoToken: number | null };
  say(text: string, assertive?: boolean, kind?: "status" | "stream"): void;
  /** Sends `live_notice`. */
  notice(code: string, message: string): void;
}

type Row = Readonly<Record<string, unknown>>;

/** What the outside world does to the streams; tests drive only this. */
export interface LiveWorld {
  /** Rows come in, the last one `overS` seconds after the first the stream ever had. */
  readonly arrive: (id: string, rows: readonly Row[], overS: number) => void;
  /** No row has come for three times the usual gap, or rows come again. */
  readonly silence: (id: string, on: boolean) => void;
  /** The connection is lost and tried again, or is back. */
  readonly lose: (id: string, on: boolean) => void;
  /**
   * A window of the heard stream does not compile, for this reason, a sentence. The app core
   * sends that each time and says it once for each reason.
   */
  readonly breakWindow: (reason: string) => void;
  /** Many values of the heard stream are outside its range: the app core says and sends it. */
  readonly leaveRange: () => void;
  /** Rows of the heard stream left the window before they were played. */
  readonly fallBehind: () => void;
}

export interface MockLive extends LiveWorld {
  readonly handlers: MockHandlers;
  /** Makes every stream control fail, as a lost stream's would (B06-T06 review). */
  fail(on: boolean): void;
  /** Ends listening, if there is any, and says so; the connection stays open. */
  end(): void;
  /** Play was pressed: with a first window that came during a pause, the sound starts. */
  played(): void;
  /** The fields of the open stream that `text` plays; `null` before its first row. */
  fieldsOf(text: string): readonly string[] | null;
}

interface Feed {
  readonly rows: readonly Row[];
  readonly overS: number;
}

/** The window's length, as the app core's live specs have it. */
const WINDOW_S = 30;
/** How long the app core takes to compile the first window, here. */
const FIRST_WINDOW_MS = 40;
/** How long the sound waits for "Listening live…" to be said, here. */
const WORDS_MS = 40;

function refuse(code: string, message: string): never {
  throw new IpcFailure({ code, message, hint: null, pointer: null });
}

/** The source of a spec that plays a stream; `null` for any other text. */
export function streamSource(
  text: string | null,
): Readonly<Record<string, unknown>> | null {
  try {
    const spec = JSON.parse(text ?? "null") as {
      data?: { source?: Record<string, unknown> };
    } | null;
    const source = spec?.data?.source;
    return source?.kind === "stream" ? source : null;
  } catch {
    return null;
  }
}

/** Whether the spec's pace gives new rows a fixed place, which a live stream needs. */
function hasPace(text: string | null): boolean {
  const spec = JSON.parse(text ?? "{}") as {
    substrate?: { time?: { pace?: Record<string, unknown> } };
  };
  const pace = spec.substrate?.time?.pace ?? {};
  return "secondsPerUnit" in pace || "pointsPerSecond" in pace;
}

/** Which key of a stream source holds the target. */
const keyOf = (transport: string) =>
  ({ osc: "port", serial: "port", tail: "path" })[transport] ?? "url";

/** `target` as the app core lists it: no user name, password or query (AGENTS rule 9). */
function bare(target: string): string {
  return target.replace(/^(\w+:\/\/)[^/@]*@/, "$1").replace(/[?#].*$/, "");
}

const numbers = (rows: readonly Row[], name: string) =>
  rows
    .map((row) => row[name])
    .filter((value): value is number => typeof value === "number");

function describe({ rows, overS }: Feed): readonly StreamFieldInfo[] {
  return Object.keys(rows[0] ?? {}).map((name) => {
    const values = numbers(rows, name);
    const first = values[0];
    const last = values.at(-1);
    if (first === undefined || last === undefined) {
      const kind = typeof rows[0]?.[name] === "boolean" ? "boolean" : "text";
      return { name, kind, range: null, domain: null, time: false };
    }
    const range: [number, number] = [Math.min(...values), Math.max(...values)];
    // The app core leaves lone extremes out; here, a value ten times the median.
    const usual = [...values].sort((a, b) => a - b)[values.length >> 1] ?? 0;
    const near = values.filter((v) => usual <= 0 || v <= 10 * usual);
    const low = Math.floor(range[0]);
    const high = Math.ceil(Math.max(...near));
    const rises = values.every((v, i) => i === 0 || v > (values[i - 1] ?? v));
    const pace = overS > 0 ? (last - first) / overS : 0;
    return {
      name,
      kind: "number",
      range,
      domain: low < high ? [low, high] : [low - 1, high + 1],
      time: rises && pace >= 0.5 && pace <= 2,
    };
  });
}

/** The app core's suggestion, once rows have come for 2 seconds. */
function suggest(
  feed: Feed,
  fields: readonly StreamFieldInfo[],
): LiveSound | null {
  if (feed.overS < 2) return null;
  const heard = fields.filter((f) => f.kind === "number");
  const y = heard.find((f) => !f.time) ?? heard[0];
  if (y?.domain == null) return null;
  const time = fields.find((f) => f.time && f.name !== y.name)?.name ?? null;
  // The app core: single notes up to 8 rows a second.
  const mark = feed.rows.length / feed.overS > 8 ? "glide" : "tone";
  return { y: y.name, time, domain: y.domain, events: false, mark };
}

/**
 * Live streams as the app core keeps them (B06-T06) and listening to one ("Listen live";
 * ADR-0017): an offer is a one-time token for one description, and only `stream_connect`
 * with it opens a stream (ADR-0012). A file is named alone, never with its folders.
 *
 * What is loaded and what is heard follow only from the commands the UI sends and from
 * what the outside world does ({@link LiveWorld}), so a test cannot be in a state that no
 * user could reach.
 */
export function mockLive(session: LiveSession): MockLive {
  const offers = new Map<number, StreamOfferInfo>();
  const feeds = new Map<string, Feed>();
  let nextOffer = 1;
  let nextStream = 1;
  let streams: StreamInfo[] = [];
  let failing = false;

  const plays = (stream: StreamInfo, text: string | null) => {
    const source = streamSource(text);
    return (
      source !== null &&
      source.transport === stream.transport &&
      source[keyOf(stream.transport)] === stream.target &&
      (source.topic ?? null) === stream.topic
    );
  };
  /** A setup that is opened again starts with what the spec plays, in the data's range. */
  const again = (
    stream: StreamInfo,
    suggested: LiveSound | null,
    fields: readonly StreamFieldInfo[],
  ): LiveSound | null => {
    const text = session.spec();
    if (suggested === null || text === null || !plays(stream, text)) {
      return suggested;
    }
    const spec = JSON.parse(text) as {
      readonly substrate?: { readonly time?: { readonly field?: string } };
      readonly tracks: readonly {
        readonly mark: string;
        readonly channels: { readonly pitch?: { readonly field?: string } };
      }[];
      readonly analysis?: unknown;
    };
    const [track, second] = spec.tracks;
    const y = track?.channels.pitch?.field;
    const domain = fields.find(({ name }) => name === y)?.domain;
    const mark = track?.mark;
    if (second !== undefined || y === undefined || domain == null) {
      return suggested;
    }
    if (mark !== "tone" && mark !== "glide") return suggested;
    const time = spec.substrate?.time?.field ?? null;
    return { y, time, domain, events: spec.analysis !== undefined, mark };
  };
  const unknown = (id: string) =>
    refuse("SNR-APP-070", `No open stream has the ID ${id}.`);
  const find = (id: string) => streams.find((s) => s.id === id) ?? unknown(id);
  const list = () => ({
    reply: "streams" as const,
    streams: streams.map((stream) => ({
      ...stream,
      received: feeds.get(stream.id)?.rows.length ?? stream.received,
      playable: plays(stream, session.spec()) && hasPace(session.spec()),
    })),
  });
  const act = (id: string, next: (stream: StreamInfo) => StreamInfo | null) => {
    if (failing) unknown(id);
    find(id);
    streams = streams.flatMap((s) => (s.id === id ? (next(s) ?? []) : s));
  };

  const heard = () => {
    const { live, liveStream } = session.transport();
    return live ? streams.find((s) => s.id === liveStream) : undefined;
  };
  /** Whether "Listening live…" has been said for the stream that is heard. */
  let begun = false;
  /** Whether filters were on, which listening has turned off. */
  let lifted = false;
  /** Why windows could not be played, as said since listening began. */
  const problems = new Set<string>();
  /** The sound starts with the first window, once its words have been said. */
  const start = () => {
    const stream = heard();
    if (stream === undefined || begun || !session.transport().loaded) return;
    begun = true;
    session.say(
      `Listening live to ${stream.target}, about 2 seconds behind.${lifted ? " Filters are off." : ""}`,
    );
    setTimeout(() => {
      if (
        heard()?.id === stream.id &&
        session.transport().status === "playing"
      ) {
        session.change({ liveWaiting: false });
      }
    }, WORDS_MS);
  };
  /** The first window of the heard stream, if it has rows and none has come yet. */
  const window = () => {
    const stream = heard();
    const feed = feeds.get(stream?.id ?? "");
    if (stream === undefined || session.transport().loaded) return;
    if (feed === undefined || feed.rows.length === 0) return;
    session.change({
      loaded: true,
      durationS: WINDOW_S,
      positionS: WINDOW_S - 2,
      liveBand: { startS: 0, endS: WINDOW_S - 2 },
    });
    if (session.transport().status === "playing") start();
  };
  const ended = {
    live: false,
    liveStream: null,
    liveWaiting: false,
    liveBand: null,
    status: "stopped",
    loaded: false,
    durationS: 0,
    positionS: 0,
  } as const;
  /** Listening ends and the last window is unloaded; the connection stays open. */
  const stop = () => {
    const stream = heard();
    if (stream === undefined) return;
    session.unload();
    session.change(ended);
    session.say(`Stopped listening to ${stream.target}.`);
  };
  const reply = () => ({ reply: "transport" as const, ...session.transport() });

  const handlers: MockHandlers = {
    stream_offer: ({ args }) => {
      const { transport, url, port, topic, path } = args;
      const target =
        transport === "tail"
          ? ((path ?? "").split(/[\\/]/).pop() ?? "")
          : (url ?? port ?? "");
      // As the app core: the host of a network path, read from the text alone.
      const network =
        transport === "tail"
          ? /^[\\/]{2}([^\\/?.][^\\/]*)/.exec(path ?? "")
          : null;
      const offer: StreamOfferInfo = {
        token: nextOffer,
        transport,
        target,
        topic: topic ?? null,
        host: network?.[1] ?? null,
      };
      nextOffer += 1;
      offers.set(offer.token, offer);
      return { reply: "stream_offer" as const, ...offer };
    },
    stream_connect: ({ args }) => {
      const offer = offers.get(args.token);
      if (offer === undefined) {
        return refuse(
          "SNR-APP-072",
          "That stream offer was used or is unknown. Ask again.",
        );
      }
      offers.delete(offer.token);
      const stream: StreamInfo = {
        id: `s${String(nextStream)}`,
        transport: offer.transport,
        target: bare(offer.target),
        connection: "connected",
        notices: "active",
        received: 0,
        invalid: 0,
        repaired: 0,
        topic: offer.topic,
        playable: false,
        quiet: false,
      };
      nextStream += 1;
      // By ID, as the app core's map has them: `s10` comes before `s2`.
      streams = [...streams, stream].sort((a, b) => (a.id < b.id ? -1 : 1));
      session.say(`${stream.target} connected.`, false, "stream");
      return list();
    },
    stream_pause: ({ args }) => {
      act(args.id, (s) => ({
        ...s,
        connection: "paused",
        notices: "paused",
      }));
      return list();
    },
    stream_resume: ({ args }) => {
      act(args.id, (s) => ({
        ...s,
        connection: "connected",
        notices: "active",
      }));
      return list();
    },
    stream_hide: ({ args }) => {
      act(args.id, (s) => ({ ...s, notices: "hidden" }));
      return list();
    },
    stream_set: ({ args: { id, paused, hidden } }) => {
      act(id, (s) => ({
        ...s,
        connection: paused ? "paused" : "connected",
        notices: hidden ? "hidden" : paused ? "paused" : "active",
        quiet: false,
      }));
      return list();
    },
    stream_stop: ({ args }) => {
      if (!failing && heard()?.id === args.id) stop();
      act(args.id, () => null);
      feeds.delete(args.id);
      return list();
    },
    stream_list: list,
    stream_fields: ({ args }) => {
      find(args.id);
      const feed = feeds.get(args.id) ?? { rows: [], overS: 0 };
      const fields = describe(feed);
      return {
        reply: "stream_fields" as const,
        id: args.id,
        rows: feed.rows.length,
        rowsPerS: feed.overS >= 1 ? (feed.rows.length - 1) / feed.overS : null,
        fields: [...fields],
        suggested: again(find(args.id), suggest(feed, fields), fields),
      };
    },
    spec_live: ({ args }) => {
      const stream = find(args.stream);
      const source = {
        kind: "stream",
        transport: stream.transport,
        [keyOf(stream.transport)]: stream.target,
        ...(stream.topic === null ? {} : { topic: stream.topic }),
      };
      const window = { s: WINDOW_S };
      const { sound } = args;
      if (sound === null) {
        const old = session.spec();
        if (streamSource(old) === null) {
          return refuse(
            "SNR-APP-073",
            "The spec cannot play live: the project's spec does not play a stream.",
          );
        }
        const spec = JSON.parse(old ?? "{}") as object;
        return {
          reply: "spec" as const,
          ...session.setSpec(
            JSON.stringify(
              {
                ...spec,
                data: {
                  source: { ...source, window: streamSource(old)?.window },
                },
              },
              null,
              2,
            ),
          ),
        };
      }
      const [low, high] = sound.domain;
      if (!(low < high)) {
        return refuse(
          "SNR-APP-073",
          "The spec cannot play live: the lowest value must be below the highest.",
        );
      }
      const text = JSON.stringify(
        {
          specVersion: "0.1",
          name: "live",
          mode: "monitoring",
          data: { source: { ...source, window } },
          substrate: {
            time:
              sound.time === null
                ? { pace: { pointsPerSecond: 1 } }
                : { field: sound.time, pace: { secondsPerUnit: 1 } },
          },
          tracks: [
            {
              id: sound.y,
              mark: sound.mark ?? "tone",
              channels: {
                pitch: { field: sound.y, scale: { domain: sound.domain } },
              },
            },
          ],
          ...(sound.events
            ? { analysis: { detect: ["outliers"], cue: "earcon" } }
            : {}),
        },
        null,
        2,
      );
      return { reply: "spec" as const, ...session.setSpec(text) };
    },
    live_start: ({ args }) => {
      const stream = find(args.stream);
      if (!plays(stream, session.spec())) {
        return refuse(
          "SNR-APP-073",
          "The spec cannot play live: it does not play this stream.",
        );
      }
      if (!hasPace(session.spec())) {
        return refuse(
          "SNR-APP-073",
          "The spec cannot play live: its pace gives new rows no fixed place.",
        );
      }
      session.unload();
      begun = false;
      lifted = session.transport().excludedTracks.length > 0;
      problems.clear();
      session.change({
        ...ended,
        live: true,
        liveStream: stream.id,
        liveWaiting: args.play,
        speed: 1,
        loopRange: null,
        excludedTracks: [],
        status: args.play ? "playing" : "stopped",
      });
      // Sent before the reply, once for a listening, and not said by the app core.
      if (streamSource(session.spec())?.window === undefined) {
        session.notice(
          "SNR-SPEC-049",
          "This live spec has no window, so the newest 30 seconds of sound are used. Write `data.source.window` to choose.",
        );
      }
      if ((feeds.get(stream.id)?.rows.length ?? 0) === 0) {
        session.say(`Waiting for data from ${stream.target}.`);
      } else {
        setTimeout(window, FIRST_WINDOW_MS);
      }
      return reply();
    },
    live_stop: () => {
      stop();
      return reply();
    },
  };

  return {
    handlers,
    fail: (on) => {
      failing = on;
    },
    end: stop,
    played: start,
    fieldsOf: (text) => {
      const stream = streams.find((s) => plays(s, text));
      const row = feeds.get(stream?.id ?? "")?.rows[0];
      return row === undefined ? null : Object.keys(row);
    },
    arrive: (id, rows, overS) => {
      feeds.set(id, { rows: [...(feeds.get(id)?.rows ?? []), ...rows], overS });
      streams = streams.map((s) => (s.id === id ? { ...s, quiet: false } : s));
      window();
    },
    silence: (id, on) => {
      const { target } = find(id);
      streams = streams.map((s) => (s.id === id ? { ...s, quiet: on } : s));
      if (on) session.say(`No new data from ${target}.`, false, "stream");
    },
    lose: (id, on) => {
      const { target } = find(id);
      streams = streams.map((s) =>
        s.id === id
          ? {
              ...s,
              connection: on ? "reconnecting" : "connected",
              quiet: false,
            }
          : s,
      );
      session.say(
        on ? `${target} disconnected, reconnecting.` : `${target} connected.`,
        false,
        "stream",
      );
    },
    leaveRange: () => {
      if (heard() === undefined) return;
      const text =
        'Many values of load are below the range you hear, 12 to 72, and sound the same. To change the range, use "Set up live listening…" in the command palette.';
      session.notice("SNR-APP-103", text);
      session.say(text);
    },
    fallBehind: () => {
      const stream = heard();
      if (stream === undefined) return;
      const text = `Some values from ${stream.target} were not played, because the sound was too far behind.`;
      session.notice("SNR-APP-104", text);
      session.say(text);
    },
    breakWindow: (reason) => {
      if (heard() === undefined) return;
      session.notice("SNR-APP-074", `A live window did not compile: ${reason}`);
      if (problems.has(reason)) return;
      problems.add(reason);
      session.say(
        `Live sound: ${reason} Playing what came before.`,
        true,
        "stream",
      );
    },
  };
}
