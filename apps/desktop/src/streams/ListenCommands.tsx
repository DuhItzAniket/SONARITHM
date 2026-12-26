// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Client, StreamInfo } from "@sonarithm/ipc";
import { useState } from "react";

import type { Announcer } from "../announcer/announcer.ts";
import { useCommand } from "../commands/context.tsx";
import { useLocalizer } from "../i18n.ts";
import { PickDialog } from "../project/PickDialog.tsx";
import { ListenDialog } from "./ListenDialog.tsx";
import { openStreams, streamName } from "./model.ts";
import type { Listening } from "./useListening.ts";

/**
 * "Listen live" and "Set up live listening…" in the palette (keyboard §5.3), and the setup
 * dialog. With one stream open a command acts on it, and with one being heard, on that one.
 * With several open and none heard, "Listen live" goes to the Streams tab, where each has its
 * button, and the setup asks which. With none, both connect one first.
 */
export function ListenCommands({
  client,
  announcer,
  streams,
  heard,
  listening,
  connect,
  showStreams,
}: {
  readonly client: Client | null;
  readonly announcer: Announcer;
  readonly streams: readonly StreamInfo[];
  /** The ID of the stream listened to. */
  readonly heard: string | null;
  readonly listening: Listening;
  /** Opens the connect dialog. */
  readonly connect: () => void;
  /** Shows the Streams tab with the focus on this stream's "Listen live". */
  readonly showStreams: (id: string) => void;
}) {
  const t = useLocalizer();
  const [picking, setPicking] = useState(false);
  const open = openStreams(streams);
  const one =
    open.find(({ id }) => id === heard) ??
    (open.length === 1 ? open[0] : undefined);
  useCommand("stream.listen", () => {
    if (one !== undefined) listening.toggle(one);
    else if (open[0] !== undefined) showStreams(open[0].id);
    else connect();
  });
  useCommand("stream.setUp", () => {
    if (one !== undefined) listening.setUp(one);
    else if (open.length > 0) setPicking(true);
    else connect();
  });
  return (
    <>
      <PickDialog
        title={t.format("ui-listen-which")}
        empty={t.format("ui-streams-empty")}
        items={open.map((stream) => ({
          id: stream.id,
          text: streamName(t, stream),
        }))}
        isOpen={picking}
        onClose={() => {
          setPicking(false);
        }}
        onPick={(id) => {
          const stream = open.find((s) => s.id === id);
          if (stream !== undefined) listening.setUp(stream);
        }}
      />
      <ListenDialog
        request={listening.request}
        client={client}
        announcer={announcer}
        begin={listening.begin}
        onClose={listening.closeSetup}
      />
    </>
  );
}
