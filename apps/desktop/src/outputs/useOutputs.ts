// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Client, LiveOutputInfo, LiveOutputKind } from "@sonarithm/ipc";
import { IpcFailure } from "@sonarithm/ipc";
import { useEffect, useState } from "react";

import type { Announcer } from "../announcer/announcer.ts";
import { useLocalizer } from "../i18n.ts";

/** The outputs to other programs that are open, and the way to end them. */
export interface Outputs {
  readonly open: readonly LiveOutputInfo[];
  /** Takes what a command answered. */
  readonly set: (open: readonly LiveOutputInfo[]) => void;
  /** Ends the output of one kind, or all with `null`, and says so. */
  readonly stop: (kind: LiveOutputKind | null) => void;
}

/**
 * The outputs to other programs (C04-T09; ADR-0017 "Live output"), as the app core has them.
 * One that closes by itself is told with `live_output_closed`; the app core says why.
 */
export function useOutputs(
  client: Client | null,
  announcer: Announcer,
): Outputs {
  const t = useLocalizer();
  const [open, setOpen] = useState<readonly LiveOutputInfo[]>([]);
  useEffect(() => {
    if (client === null) return;
    let current = true;
    // A page that loads again finds what was open before. No port is looked for.
    client.call({ command: "live_outputs", args: { ports: false } }).then(
      ({ outputs }) => {
        if (current) setOpen(outputs);
      },
      () => undefined,
    );
    const unsubscribe = client.subscribe("app", (event) => {
      if (event.event !== "live_output_closed") return;
      const { kind } = event;
      setOpen((outputs) => outputs.filter((o) => o.target.kind !== kind));
    });
    return () => {
      current = false;
      unsubscribe();
    };
  }, [client]);
  return {
    open,
    set: setOpen,
    stop: (kind) => {
      if (client === null) return;
      if (open.length === 0) {
        announcer.announce({
          text: t.format("ui-output-none"),
          assertive: false,
        });
        return;
      }
      client.call({ command: "live_output_close", args: { kind } }).then(
        ({ outputs }) => {
          setOpen(outputs);
          announcer.announce({
            text: t.format("ui-output-stopped", { what: kind ?? "all" }),
            assertive: false,
          });
        },
        (error: unknown) => {
          const cause =
            error instanceof IpcFailure ? error.message : String(error);
          announcer.announce({
            text: t.format("ui-output-stop-failed", { cause }),
            assertive: true,
          });
        },
      );
    },
  };
}
