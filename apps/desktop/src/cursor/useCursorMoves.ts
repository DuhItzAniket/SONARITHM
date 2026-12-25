// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Client, CursorOrigin, CursorState } from "@sonarithm/ipc";
import { useCallback, useRef } from "react";

import type { OwnMove } from "./moves.ts";
import { cursorRow } from "./moves.ts";

/** How a view of rows reads and moves the one cursor (B04-T06, F-246). */
export interface CursorMoves {
  /** The row the cursor is on now, counting this view's own move that is still on its way. */
  readonly row: () => number | null;
  /**
   * Sends `cursor_set`. Resolves with the `seq` the app core gave the move, or `null` when
   * it refused it.
   */
  readonly move: (row: number, origin: CursorOrigin) => Promise<number | null>;
}

/** Reads and moves the shared cursor for a view that shows rows of `dataset`. */
export function useCursorMoves(
  client: Client,
  dataset: string,
  cursor: CursorState | null,
): CursorMoves {
  const own = useRef<OwnMove | null>(null);
  const row = useCallback(
    () => cursorRow(cursor, dataset, own.current),
    [cursor, dataset],
  );
  const move = useCallback(
    (to: number, origin: CursorOrigin): Promise<number | null> => {
      const sent: OwnMove = { row: to, seq: null };
      own.current = sent;
      return client
        .call({ command: "cursor_set", args: { dataset, row: to, origin } })
        .then(
          (reply) => {
            if (own.current === sent) own.current = { row: to, seq: reply.seq };
            return reply.seq;
          },
          () => {
            // Refused: the cursor is where the app core last said.
            if (own.current === sent) own.current = null;
            return null;
          },
        );
    },
    [client, dataset],
  );
  return { row, move };
}
